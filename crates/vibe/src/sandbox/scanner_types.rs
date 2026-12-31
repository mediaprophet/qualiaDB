// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Type-table, alias-expansion (bounded against exponential DAG DoS), struct
//! layout (`@size`/`@align` with nested alignment propagation), and resource
//! declaration helpers for the `.hmc` static scanner.

use crate::sandbox::hmc_limits::{
    is_forbidden_buffer_name, HmcBufferAccess, HmcBufferAccessMode, SCENE_EXTERNAL_OWNER,
};
use crate::sandbox::scanner::{find_matching, inv_src, parse_int_suffixed, Tok};
use crate::sandbox::HmcSandboxError;
use std::collections::{BTreeMap, BTreeSet};

const MAX_ALIAS_DEPTH: usize = 32;
pub(crate) const MAX_EXPANDED_TOKENS: usize = 4_096;

#[derive(Clone, Copy)]
pub(crate) enum StructInfo {
    Sized { size: u32, align: u32 },
    Unsized,
}

pub(crate) type TypeTables<'a> = (
    BTreeMap<&'a str, &'a [Tok<'a>]>,
    BTreeMap<&'a str, StructInfo>,
);

pub(crate) fn split_angle_aware<'a>(tokens: &'a [Tok<'a>]) -> Vec<&'a [Tok<'a>]> {
    let (mut parts, mut start, mut ang, mut par) = (Vec::new(), 0usize, 0usize, 0usize);
    for (i, t) in tokens.iter().enumerate() {
        match t.0 {
            "<" => ang += 1,
            ">" => ang = ang.saturating_sub(1),
            "(" => par += 1,
            ")" => par = par.saturating_sub(1),
            "," if ang == 0 && par == 0 => {
                if start < i {
                    parts.push(&tokens[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

pub(crate) fn collect_aliases_and_structs<'a>(
    tokens: &'a [Tok<'a>],
) -> Result<TypeTables<'a>, HmcSandboxError> {
    let (mut aliases, mut structs, mut i) = (BTreeMap::new(), BTreeMap::new(), 0usize);
    while i < tokens.len() {
        let name_opt = tokens.get(i + 1).filter(|t| t.is_ident()).map(|t| t.0);
        if tokens[i].0 == "alias" && tokens.get(i + 2).is_some_and(|t| t.0 == "=") {
            let name = name_opt.ok_or_else(|| inv_src("expected alias name".into()))?;
            if aliases.contains_key(name) || structs.contains_key(name) {
                return Err(inv_src(format!("duplicate type `{name}`")));
            }
            let semi = tokens[i + 3..]
                .iter()
                .position(|t| t.0 == ";")
                .map(|p| i + 3 + p)
                .ok_or_else(|| inv_src(format!("missing `;` after alias `{name}`")))?;
            aliases.insert(name, &tokens[i + 3..semi]);
            i = semi + 1;
        } else if tokens[i].0 == "struct" && tokens.get(i + 2).is_some_and(|t| t.0 == "{") {
            let name = name_opt.ok_or_else(|| inv_src("expected struct name".into()))?;
            if structs.contains_key(name) || aliases.contains_key(name) {
                return Err(inv_src(format!("duplicate struct `{name}`")));
            }
            let close = find_matching(tokens, i + 2, "{", "}")?;
            let info = compute_struct_info(&tokens[i + 3..close], name, &aliases, &structs)?;
            structs.insert(name, info);
            i = close + 1;
        } else {
            i += 1;
        }
    }
    Ok((aliases, structs))
}

fn compute_struct_info<'a>(
    fields_tok: &[Tok<'a>],
    name: &str,
    aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>,
    structs: &BTreeMap<&'a str, StructInfo>,
) -> Result<StructInfo, HmcSandboxError> {
    let (mut off, mut max_align, mut unsized_flag) = (0u32, 1u32, false);
    for field in split_angle_aware(fields_tok) {
        let (mut pos, mut size_attr, mut align_attr) = (0usize, None, None);
        while field.get(pos).is_some_and(|t| t.0 == "@") {
            let attr = field.get(pos + 1).map(|t| t.0).unwrap_or("");
            if attr == "invariant" && field.get(pos + 2).is_none_or(|t| t.0 != "(") {
                unsized_flag = true;
                pos += 2;
                continue;
            }
            if field.get(pos + 2).is_none_or(|t| t.0 != "(") {
                return Err(inv_src(format!("malformed `@{attr}` on struct `{name}`")));
            }
            let close = find_matching(field, pos + 2, "(", ")")?;
            match attr {
                "size" | "align" => {
                    if close != pos + 4 {
                        return Err(inv_src(format!("non-literal `@{attr}` on struct `{name}`")));
                    }
                    let n = parse_int_suffixed(field[pos + 3].0)
                        .and_then(|(v, _)| u32::try_from(v).ok())
                        .filter(|&v| v > 0)
                        .ok_or_else(|| inv_src(format!("invalid `@{attr}` value on struct `{name}`")))?;
                    if attr == "size" {
                        if size_attr.replace(n).is_some() {
                            return Err(inv_src(format!("duplicate `@size` attribute on struct `{name}`")));
                        }
                    } else {
                        if !n.is_power_of_two() {
                            return Err(inv_src(format!("non-power-of-two `@align({n})` on struct `{name}`")));
                        }
                        if align_attr.replace(n).is_some() {
                            return Err(inv_src(format!("duplicate `@align` attribute on struct `{name}`")));
                        }
                    }
                }
                "builtin" | "location" | "interpolate" | "invariant" => {
                    unsized_flag = true;
                }
                other => return Err(inv_src(format!("unsupported attribute `@{other}` on struct `{name}`"))),
            }
            pos = close + 1;
        }
        if unsized_flag {
            continue;
        }
        let Some(col) = field[pos..].iter().position(|t| t.0 == ":").map(|p| pos + p) else {
            unsized_flag = true;
            continue;
        };
        let mut steps = 0usize;
        let Ok((elem_sz, elem_align)) =
            eval_type_bytes(&field[col + 1..], aliases, structs, name, 0, &mut steps)
        else {
            unsized_flag = true;
            continue;
        };
        let field_align = match align_attr {
            Some(m) if m < elem_align => {
                return Err(inv_src(format!(
                    "`@align({m})` smaller than natural alignment {elem_align} on `{name}`"
                )));
            }
            Some(m) => m,
            None => elem_align,
        };
        let field_sz = match size_attr {
            Some(s) if s < elem_sz => {
                return Err(inv_src(format!(
                    "`@size({s})` smaller than field size {elem_sz} on `{name}`"
                )));
            }
            Some(s) => s,
            None => elem_sz,
        };
        off = align_up(off, field_align, name)?;
        off = off
            .checked_add(field_sz)
            .ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: name.into() })?;
        max_align = max_align.max(field_align);
    }
    if unsized_flag {
        Ok(StructInfo::Unsized)
    } else {
        Ok(StructInfo::Sized {
            size: align_up(off, max_align, name)?,
            align: max_align,
        })
    }
}

fn align_up(val: u32, align: u32, label: &str) -> Result<u32, HmcSandboxError> {
    let rem = val % align;
    if rem == 0 {
        Ok(val)
    } else {
        val.checked_add(align - rem)
            .ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: label.into() })
    }
}

/// Return `(size_bytes, align_bytes)` for a WGSL type expression with strict literal checks.
pub(crate) fn eval_type_bytes<'a>(
    tokens: &[Tok<'a>],
    aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>,
    structs: &BTreeMap<&'a str, StructInfo>,
    label: &str,
    depth: usize,
    steps: &mut usize,
) -> Result<(u32, u32), HmcSandboxError> {
    *steps = steps.saturating_add(1);
    if depth > MAX_ALIAS_DEPTH || *steps > MAX_EXPANDED_TOKENS {
        return Err(inv_src(format!("type expansion budget exceeded for `{label}`")));
    }
    let first = tokens.first().ok_or_else(|| inv_src(format!("missing type for `{label}`")))?;
    if first.0 == "array" {
        if tokens.get(1).is_none_or(|t| t.0 != "<") {
            return Err(inv_src(format!("unsized array in `{label}`")));
        }
        let close = find_matching(tokens, 1, "<", ">")?;
        if close + 1 != tokens.len() {
            return Err(inv_src(format!("trailing tokens after array type in `{label}`")));
        }
        let parts = split_angle_aware(&tokens[2..close]);
        if parts.len() != 2 || parts[1].len() != 1 || !parts[1][0].is_num() {
            return Err(inv_src(format!("non-literal or malformed array length in `{label}`")));
        }
        let (elem_sz, elem_align) = eval_type_bytes(parts[0], aliases, structs, label, depth + 1, steps)?;
        let count = parse_int_suffixed(parts[1][0].0)
            .and_then(|(n, _)| u32::try_from(n).ok())
            .filter(|&n| n > 0)
            .ok_or_else(|| inv_src(format!("invalid array length in `{label}`")))?;
        let stride = align_up(elem_sz, elem_align, label)?;
        let total = stride
            .checked_mul(count)
            .ok_or_else(|| HmcSandboxError::WorkgroupOverflow { buffer: label.into() })?;
        return Ok((total, elem_align));
    }
    let is_param_ok = tokens.len() == 4
        && tokens[1].0 == "<"
        && tokens[3].0 == ">"
        && matches!(tokens[2].0, "f32" | "i32" | "u32" | "f16" | "bool");
    if !is_param_ok && tokens.len() != 1 {
        return Err(inv_src(format!("unexpected trailing tokens in type for `{label}`")));
    }
    if !is_param_ok {
        if let Some(aliased) = aliases.get(first.0) {
            return eval_type_bytes(aliased, aliases, structs, label, depth + 1, steps);
        }
    }
    match first.0 {
        "f32" | "i32" | "u32" if !is_param_ok => Ok((4, 4)),
        "f16" if !is_param_ok => Ok((2, 2)),
        "atomic" => Ok((4, 4)),
        "vec2" => Ok((8, 8)),
        "vec3" | "vec4" | "mat2x2" => Ok((16, 16)),
        "mat3x3" => Ok((48, 16)),
        "mat4x4" => Ok((64, 16)),
        other if !is_param_ok => match structs.get(other) {
            Some(StructInfo::Sized { size, align }) => Ok((*size, *align)),
            _ => Err(inv_src(format!("unknown or unsized workgroup type `{other}` on `{label}`"))),
        },
        other => Err(inv_src(format!("unexpected type params on `{other}` for `{label}`"))),
    }
}

fn expand_type_scan<'a>(
    ty: &[Tok<'a>],
    aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>,
    vis: &mut BTreeSet<&'a str>,
    out: &mut Vec<&'a str>,
    steps: &mut usize,
) -> Result<(), HmcSandboxError> {
    if vis.len() > MAX_ALIAS_DEPTH {
        return Err(inv_src("alias expansion depth exceeded".into()));
    }
    for t in ty {
        *steps = steps.saturating_add(1);
        if *steps > MAX_EXPANDED_TOKENS || out.len() >= MAX_EXPANDED_TOKENS {
            return Err(inv_src("type alias expansion budget exceeded".into()));
        }
        if let Some(rhs) = aliases.get(t.0) {
            if !vis.insert(t.0) {
                return Err(inv_src(format!("cyclic type alias `{}`", t.0)));
            }
            expand_type_scan(rhs, aliases, vis, out, steps)?;
            vis.remove(t.0);
        } else {
            out.push(t.0);
        }
    }
    Ok(())
}

pub(crate) fn parse_var_decl<'a>(
    tokens: &[Tok<'a>],
    start: usize,
    container_id: &str,
    has_binding: bool,
    aliases: &BTreeMap<&'a str, &'a [Tok<'a>]>,
    structs: &BTreeMap<&'a str, StructInfo>,
) -> Result<(usize, Option<u32>, Option<HmcBufferAccess>), HmcSandboxError> {
    let (mut pos, mut addr, mut mode) = (start + 1, None, HmcBufferAccessMode::Read);
    if tokens.get(pos).is_some_and(|t| t.0 == "<") {
        let close = find_matching(tokens, pos, "<", ">")?;
        let spec: Vec<&str> = tokens[pos + 1..close].iter().map(|t| t.0).collect();
        addr = spec.first().copied();
        mode = if spec.contains(&"read_write") {
            HmcBufferAccessMode::ReadWrite
        } else if spec.contains(&"write") {
            HmcBufferAccessMode::Write
        } else {
            HmcBufferAccessMode::Read
        };
        pos = close + 1;
    }
    let name = tokens
        .get(pos)
        .filter(|t| t.is_ident())
        .map(|t| t.0)
        .ok_or_else(|| inv_src(format!("expected variable name after `var` at line {}", tokens[start].1)))?;
    let mut end = pos + 1;
    while end < tokens.len() && tokens[end].0 != ";" && tokens[end].0 != "=" {
        end += 1;
    }
    let ty = if pos + 1 < end && tokens[pos + 1].0 == ":" {
        &tokens[pos + 2..end]
    } else {
        &[]
    };
    if addr == Some("workgroup") {
        let mut steps = 0usize;
        let (bytes, _) = eval_type_bytes(ty, aliases, structs, name, 0, &mut steps)?;
        return Ok((end, Some(bytes), None));
    }
    let (mut flat, mut steps) = (Vec::new(), 0usize);
    expand_type_scan(ty, aliases, &mut BTreeSet::new(), &mut flat, &mut steps)?;
    let depth_ext = flat
        .iter()
        .any(|t| t.starts_with("texture_depth") || *t == "texture_external");
    let has_binding_arr = flat.contains(&"binding_array");
    let storage_tex_idx = flat.iter().position(|t| t.starts_with("texture_storage"));
    if let Some(st_i) = storage_tex_idx {
        mode = match &flat[st_i + 1..] {
            ["<", _, ",", "write", ">", ..] => HmcBufferAccessMode::Write,
            ["<", _, ",", "read_write", ">", ..] => HmcBufferAccessMode::ReadWrite,
            ["<", _, ",", "read", ">", ..] => HmcBufferAccessMode::Read,
            _ => return Err(inv_src(format!("missing or invalid access mode on storage texture `{name}`"))),
        };
    }
    let is_resource = matches!(addr, Some("storage" | "uniform" | "push_constant" | "immediate"))
        || has_binding
        || depth_ext
        || has_binding_arr
        || storage_tex_idx.is_some();
    if !is_resource {
        return Ok((end, None, None));
    }
    if matches!(addr, Some("uniform" | "push_constant" | "immediate"))
        && mode != HmcBufferAccessMode::Read
    {
        return Err(inv_src(format!(
            "mutable access rejected on `{}` buffer `{name}`",
            addr.unwrap_or("")
        )));
    }
    let owner = if depth_ext || is_forbidden_buffer_name(name) {
        SCENE_EXTERNAL_OWNER
    } else {
        container_id
    };
    Ok((
        end,
        None,
        Some(HmcBufferAccess {
            buffer_name: name.into(),
            owner_container_id: owner.into(),
            mode,
        }),
    ))
}
