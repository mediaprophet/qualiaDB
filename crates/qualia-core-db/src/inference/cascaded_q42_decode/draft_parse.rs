// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Phase 1 unconstrained draft parser for compact `.q42` `NQuin` / VibeScript mutation specs.
//!
//! Parses valid sibling sub-graphs intact even when one sub-graph contains a grammar alias or
//! SHACL violation, isolating Phase 2 repair strictly to invalid sub-graphs. Also exposes a
//! strictly zero-heap Tier-1 scanner ([`scan_draft_nquins`]) for Sentinel arena hot paths.

use crate::foundation::frame_layout::{
    pack_float_object, INLINE_TAG_BOOLEAN, INLINE_TAG_INTEGER, INLINE_TAG_MASK, INLINE_VALUE_MASK,
    MSB_FLAG,
};
use crate::{q_hash, NQuin};

/// Hard raymarch step cap preventing GPU TDR timeouts (`<= 31`).
pub const HARD_MAX_RAYMARCH_STEPS: u32 = 31;
/// Default static loop ceiling emitted for bounded shader mutations.
pub const DEFAULT_LOOP_BOUND: u32 = 31;
/// Hard ceiling on static loop bounds accepted during repair.
pub const HARD_MAX_LOOP_BOUND: u32 = 256;

pub const P_Q42_FRAME: u64 = q_hash("urn:qualia:q42:mut:frame");
pub const P_Q42_UNIT: u64 = q_hash("urn:qualia:q42:mut:siUnit");
pub const P_Q42_STEPS: u64 = q_hash("urn:qualia:q42:mut:raymarchSteps");
pub const P_Q42_LOOP_MAX: u64 = q_hash("urn:qualia:q42:mut:loopBound");
pub const P_Q42_DEPTH_READ: u64 = q_hash("urn:qualia:q42:mut:depthRead");
pub const P_Q42_CONSERVE: u64 = q_hash("urn:qualia:q42:mut:conserve");
pub const P_Q42_ENERGY_RATIO: u64 = q_hash("urn:qualia:q42:mut:energyRatio");
pub const P_Q42_PARAM_PREFIX: &str = "urn:qualia:q42:mut:param:";
pub const C_Q42_MUTATION_PLANE: u64 = q_hash("urn:qualia:q42:plane:mutation");

/// Canonical 9-basis SI exponent vector `[m, kg, s, A, K, mol, cd, sr, nm]`.
/// Mirrors `wgsl_forge::ontological_verify::SiUnitVector` on all targets incl. `wasm32`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SiUnits9(pub [i8; 9]);

impl SiUnits9 {
    pub const DIMENSIONLESS: Self = Self([0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const LENGTH: Self = Self([1, 0, 0, 0, 0, 0, 0, 0, 0]); pub const AREA: Self = Self([2, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub const VOLUME: Self = Self([3, 0, 0, 0, 0, 0, 0, 0, 0]); pub const MASS: Self = Self([0, 1, 0, 0, 0, 0, 0, 0, 0]);
    pub const TIME: Self = Self([0, 0, 1, 0, 0, 0, 0, 0, 0]); pub const FREQUENCY: Self = Self([0, 0, -1, 0, 0, 0, 0, 0, 0]);
    pub const TEMPERATURE: Self = Self([0, 0, 0, 0, 1, 0, 0, 0, 0]); pub const VELOCITY: Self = Self([1, 0, -1, 0, 0, 0, 0, 0, 0]);
    pub const FORCE: Self = Self([1, 1, -2, 0, 0, 0, 0, 0, 0]); pub const PRESSURE: Self = Self([-1, 1, -2, 0, 0, 0, 0, 0, 0]);
    pub const ENERGY: Self = Self([2, 1, -2, 0, 0, 0, 0, 0, 0]); pub const POWER: Self = Self([2, 1, -3, 0, 0, 0, 0, 0, 0]);
    pub const RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, 0]);
    pub const SPECTRAL_RADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, -1, -1]);
    pub const IRRADIANCE: Self = Self([0, 1, -3, 0, 0, 0, 0, 0, 0]); pub const HEAT_FLUX: Self = Self([0, 1, -3, 0, 0, 0, 0, 0, 0]);
    pub const ACOUSTIC_IMPEDANCE: Self = Self([-2, 1, -1, 0, 0, 0, 0, 0, 0]);

    const TABLE: &'static [(&'static str, Self)] = &[
        ("1", Self::DIMENSIONLESS), ("m", Self::LENGTH), ("m2", Self::AREA),
        ("m3", Self::VOLUME), ("kg", Self::MASS), ("s", Self::TIME),
        ("s-1", Self::FREQUENCY), ("K", Self::TEMPERATURE), ("m.s-1", Self::VELOCITY),
        ("N", Self::FORCE), ("Pa", Self::PRESSURE), ("J", Self::ENERGY), ("W", Self::POWER),
        ("W.sr-1.m-2", Self::RADIANCE), ("W.sr-1.m-2.nm-1", Self::SPECTRAL_RADIANCE),
        ("W.m-2", Self::IRRADIANCE), ("kg.m-2.s-1", Self::ACOUSTIC_IMPEDANCE),
    ];

    /// Parse a canonical SI unit token or flag whether it required alias normalization.
    #[inline]
    pub fn parse_token(raw: &str) -> Option<(Self, bool)> {
        let t = raw.trim();
        if let Some((_, u)) = Self::TABLE.iter().find(|(sym, _)| *sym == t) {
            return Some((*u, false));
        }
        let u = match t.to_ascii_lowercase().as_str() {
            "dimensionless" | "scalar" | "unitless" | "none" => Self::DIMENSIONLESS,
            "meter" | "meters" | "length" => Self::LENGTH,
            "m^2" => Self::AREA,
            "m^3" => Self::VOLUME,
            "hz" => Self::FREQUENCY,
            "kelvin" | "temp" | "temperature" => Self::TEMPERATURE,
            "velocity" | "m/s" => Self::VELOCITY,
            "kg.m.s-2" => Self::FORCE,
            "pressure" | "pa" | "kg.m-1.s-2" => Self::PRESSURE,
            "energy" | "joule" | "j" | "kg.m2.s-2" => Self::ENERGY,
            "power" | "watt" | "w" | "kg.m2.s-3" => Self::POWER,
            "radiance" => Self::RADIANCE,
            "spectral_radiance" | "spectral-radiance" => Self::SPECTRAL_RADIANCE,
            "irradiance" | "heat_flux" | "heat-flux" | "w/m2" => Self::IRRADIANCE,
            "acoustic_impedance" | "pa.s.m-1" => Self::ACOUSTIC_IMPEDANCE,
            _ => return None,
        };
        Some((u, true))
    }

    #[inline]
    pub fn canonical_symbol(self) -> Option<&'static str> {
        Self::TABLE.iter().find(|(_, u)| *u == self).map(|(sym, _)| *sym)
    }

    #[inline]
    pub const fn pack_u64(self) -> Option<u64> {
        let (mut payload, mut i) = (0u64, 0usize);
        while i < 9 {
            let e = self.0[i];
            if e < -32 || e > 31 { return None; }
            payload |= ((e as u8 & 0x3F) as u64) << (i * 6);
            i += 1;
        }
        Some(INLINE_TAG_INTEGER | payload)
    }

    #[inline]
    pub const fn unpack_u64(raw: u64) -> Option<Self> {
        const USED: u64 = (1u64 << 54) - 1;
        if (raw & MSB_FLAG) != 0 || (raw & INLINE_TAG_MASK) != INLINE_TAG_INTEGER { return None; }
        let payload = raw & !INLINE_TAG_MASK;
        if (payload & !USED) != 0 { return None; }
        let (mut out, mut i) = ([0i8; 9], 0usize);
        while i < 9 {
            let r = ((payload >> (i * 6)) & 0x3F) as u8 as i8;
            out[i] = (r << 2) >> 2;
            i += 1;
        }
        Some(Self(out))
    }
}

/// Canonical spatial coordinate reference frame.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefFrame {
    WorldSpace = 1,
    ViewSpace = 2,
    TangentSpace = 3,
    GeocentricECEF = 4,
}

impl RefFrame {
    #[inline]
    pub fn parse_token(raw: &str) -> Option<(Self, bool)> {
        match raw.trim() {
            "WorldSpace" => return Some((Self::WorldSpace, false)),
            "ViewSpace" => return Some((Self::ViewSpace, false)),
            "TangentSpace" => return Some((Self::TangentSpace, false)),
            "GeocentricECEF" => return Some((Self::GeocentricECEF, false)),
            _ => {}
        }
        let f = match raw.trim().to_ascii_lowercase().as_str() {
            "world" | "world_space" | "worldspace" => Self::WorldSpace,
            "view" | "view_space" | "viewspace" | "camera" => Self::ViewSpace,
            "tangent" | "tangent_space" | "tangentspace" => Self::TangentSpace,
            "ecef" | "geocentric" | "geocentric_ecef" | "geocentricecef" => Self::GeocentricECEF,
            _ => return None,
        };
        Some((f, true))
    }

    #[inline]
    pub const fn encode_object(self) -> u64 { INLINE_TAG_INTEGER | (self as u64) }

    #[inline]
    pub const fn decode_object(raw: u64) -> Option<Self> {
        match raw {
            v if v == INLINE_TAG_INTEGER | 1 => Some(Self::WorldSpace),
            v if v == INLINE_TAG_INTEGER | 2 => Some(Self::ViewSpace),
            v if v == INLINE_TAG_INTEGER | 3 => Some(Self::TangentSpace),
            v if v == INLINE_TAG_INTEGER | 4 => Some(Self::GeocentricECEF),
            _ => None,
        }
    }

    #[inline]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::WorldSpace => "WorldSpace",
            Self::ViewSpace => "ViewSpace",
            Self::TangentSpace => "TangentSpace",
            Self::GeocentricECEF => "GeocentricECEF",
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
mod ns_wp3_conv {
    use super::{RefFrame, SiUnits9};
    use crate::wgsl_forge::ontological_verify::{CoordFrame, SiUnitVector};
    impl From<SiUnits9> for SiUnitVector { fn from(u: SiUnits9) -> Self { Self(u.0) } }
    impl From<SiUnitVector> for SiUnits9 { fn from(u: SiUnitVector) -> Self { Self(u.0) } }
    impl From<RefFrame> for CoordFrame {
        fn from(f: RefFrame) -> Self {
            match f {
                RefFrame::WorldSpace => Self::WorldSpace,
                RefFrame::ViewSpace => Self::ViewSpace,
                RefFrame::TangentSpace => Self::TangentSpace,
                RefFrame::GeocentricECEF => Self::GeocentricECEF,
            }
        }
    }
    impl From<CoordFrame> for RefFrame {
        fn from(f: CoordFrame) -> Self {
            match f {
                CoordFrame::WorldSpace => Self::WorldSpace,
                CoordFrame::ViewSpace => Self::ViewSpace,
                CoordFrame::TangentSpace => Self::TangentSpace,
                CoordFrame::GeocentricECEF => Self::GeocentricECEF,
            }
        }
    }
}

/// Binary operator recorded on `@bind` edges for SI-unit and frame compatibility checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindOp { Pass, Add, Sub, Mul, Div }

impl BindOp {
    pub fn parse_token(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pass" | "copy" => Some(Self::Pass),
            "add" | "+" => Some(Self::Add),
            "sub" | "-" => Some(Self::Sub),
            "mul" | "*" => Some(Self::Mul),
            "div" | "/" => Some(Self::Div),
            _ => None,
        }
    }
}

/// Parsed mutation statement inside a sub-graph.
#[derive(Debug, Clone, PartialEq)]
pub enum MutationStmt {
    Node {
        id: String, target: Option<String>,
        frame: Option<RefFrame>, frame_raw: Option<String>, frame_aliased: bool,
        unit: Option<SiUnits9>, unit_raw: Option<String>, unit_aliased: bool,
        steps: Option<u32>, loop_max: Option<u32>,
        depth_read: Option<bool>, conserve: Option<bool>, energy_ratio: Option<f32>,
        params: Vec<(String, f32)>,
    },
    Bind {
        id: String, src: String, dst: String, op: BindOp,
        src_frame: Option<RefFrame>, src_frame_raw: Option<String>, src_frame_aliased: bool,
        dst_frame: Option<RefFrame>, dst_frame_raw: Option<String>, dst_frame_aliased: bool,
        transform: Option<String>,
        src_unit: Option<SiUnits9>, src_unit_raw: Option<String>, src_unit_aliased: bool,
        dst_unit: Option<SiUnits9>, dst_unit_raw: Option<String>, dst_unit_aliased: bool,
    },
    SetParam { id: String, params: Vec<(String, f32)> },
    RawNQuin {
        id: String, subject: u64, predicate: u64, object: u64,
        context: u64, metadata: u64, declared_parity: Option<u64>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DraftSubGraph {
    pub id: String,
    pub line: usize,
    pub stmts: Vec<MutationStmt>,
    pub raw_syntax_errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DraftMutationBatch {
    pub subgraphs: Vec<DraftSubGraph>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftScanError {
    BufferFull { written: usize },
    InvalidDirective { line: usize },
    ParityMismatch { line: usize },
    InvalidNumber { line: usize },
}

#[inline(always)]
pub const fn seal_nquin(s: u64, p: u64, o: u64, c: u64, m: u64) -> NQuin {
    NQuin { subject: s, predicate: p, object: o, context: c, metadata: m, parity: NQuin::calculate_parity(s, p, o, c, m) }
}

fn parse_u64_token_bytes(b: &[u8]) -> Option<u64> {
    if b.starts_with(b"0x") || b.starts_with(b"0X") { return parse_u64_bytes(b); }
    if !b.is_empty() && b.iter().all(|c| c.is_ascii_digit()) { return parse_u64_bytes(b); }
    Some(fnv1a_60_bytes(b))
}

fn parse_object_token_bytes(b: &[u8]) -> Option<u64> {
    if b.starts_with(b"0x") || b.starts_with(b"0X") { return parse_u64_bytes(b); }
    if b == b"true" { return Some(INLINE_TAG_BOOLEAN | 1); }
    if b == b"false" { return Some(INLINE_TAG_BOOLEAN); }
    if !b.is_empty() && b.iter().all(|c| c.is_ascii_digit()) {
        return parse_u64_bytes(b).and_then(|v| (v <= INLINE_VALUE_MASK).then_some(INLINE_TAG_INTEGER | v));
    }
    if let Ok(s) = core::str::from_utf8(b) {
        if let Ok(f) = s.parse::<f32>() {
            return f.is_finite().then(|| pack_float_object(f));
        }
    }
    Some(fnv1a_60_bytes(b))
}

fn subgraph_mut<'a>(batch: &'a mut DraftMutationBatch, id: &str, line: usize) -> &'a mut DraftSubGraph {
    if let Some(pos) = batch.subgraphs.iter().position(|g| g.id == id) {
        &mut batch.subgraphs[pos]
    } else {
        batch.subgraphs.push(DraftSubGraph { id: id.to_string(), line, stmts: Vec::new(), raw_syntax_errors: Vec::new() });
        batch.subgraphs.last_mut().expect("just pushed")
    }
}

fn push_stmt(batch: &mut DraftMutationBatch, id: &str, line: usize, stmt: MutationStmt) {
    subgraph_mut(batch, id, line).stmts.push(stmt);
}

fn push_err(batch: &mut DraftMutationBatch, id: &str, line: usize, msg: String) {
    subgraph_mut(batch, id, line).raw_syntax_errors.push(msg);
}

/// Phase 1: parse a compact `.q42` mutation draft into isolated sub-graphs without aborting
/// valid sibling sub-graphs when another sub-graph contains errors or non-canonical aliases.
pub fn parse_draft_mutations(draft: &str) -> DraftMutationBatch {
    let mut batch = DraftMutationBatch { subgraphs: Vec::new() };
    for (idx, raw_line) in draft.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") { continue; }
        let mut parts = line.split_whitespace();
        let Some(directive) = parts.next() else { continue; };
        let Some(id) = parts.next() else {
            push_err(&mut batch, &format!("line_{line_no}"), line_no, format!("missing id for {directive}"));
            continue;
        };
        match directive {
            "@node" => parse_node_line(&mut batch, id, line_no, parts),
            "@bind" => parse_bind_line(&mut batch, id, line_no, parts),
            "@set" => parse_set_line(&mut batch, id, line_no, parts),
            "@nquin" => parse_nquin_line(&mut batch, id, line_no, parts),
            other => push_err(&mut batch, id, line_no, format!("unknown directive '{other}'")),
        }
    }
    batch
}

fn parse_bool(v: &str) -> Option<bool> {
    match v { "true" => Some(true), "false" => Some(false), _ => None }
}

fn parse_node_line<'a>(batch: &mut DraftMutationBatch, id: &str, ln: usize, parts: impl Iterator<Item = &'a str>) {
    let (mut target, mut frame, mut frame_raw, mut frame_aliased) = (None, None, None, false);
    let (mut unit, mut unit_raw, mut unit_aliased, mut seen) = (None, None, false, 0u8);
    let (mut steps, mut loop_max, mut depth_read, mut conserve, mut energy_ratio) = (None, None, None, None, None);
    let mut params = Vec::new();
    for kv in parts {
        let Some((k, v)) = kv.split_once('=') else { push_err(batch, id, ln, format!("malformed '{kv}'")); continue; };
        let bit = match k { "target" => 1, "frame" => 2, "unit" => 4, "steps" => 8, "loop_max" => 16, "depth_read" => 32, "conserve" => 64, "energy_ratio" => 128, _ => 0 };
        if bit != 0 && (seen & bit) != 0 { push_err(batch, id, ln, format!("duplicate @node field '{k}'")); continue; }
        seen |= bit;
        match k {
            "target" => target = Some(v.to_string()),
            "frame" => { frame_raw = Some(v.to_string()); match RefFrame::parse_token(v) { Some((f, a)) => { frame = Some(f); frame_aliased = a; } None => { frame = None; frame_aliased = false; } } }
            "unit" => { unit_raw = Some(v.to_string()); match SiUnits9::parse_token(v) { Some((u, a)) => { unit = Some(u); unit_aliased = a; } None => { unit = None; unit_aliased = false; } } }
            "steps" => match v.parse::<u32>() { Ok(n) => steps = Some(n), Err(_) => push_err(batch, id, ln, format!("bad steps '{v}'")) },
            "loop_max" => match v.parse::<u32>() { Ok(n) => loop_max = Some(n), Err(_) => push_err(batch, id, ln, format!("bad loop_max '{v}'")) },
            "depth_read" => match parse_bool(v) { Some(b) => depth_read = Some(b), None => push_err(batch, id, ln, format!("bad depth_read '{v}'")) },
            "conserve" => match parse_bool(v) { Some(b) => conserve = Some(b), None => push_err(batch, id, ln, format!("bad conserve '{v}'")) },
            "energy_ratio" => match v.parse::<f32>() { Ok(f) => energy_ratio = Some(f), Err(_) => push_err(batch, id, ln, format!("bad energy_ratio '{v}'")) },
            other => match v.parse::<f32>() { Ok(f) => params.push((other.to_string(), f)), Err(_) => push_err(batch, id, ln, format!("bad param '{kv}'")) },
        }
    }
    push_stmt(batch, id, ln, MutationStmt::Node { id: id.to_string(), target, frame, frame_raw, frame_aliased, unit, unit_raw, unit_aliased, steps, loop_max, depth_read, conserve, energy_ratio, params });
}

fn parse_bind_line<'a>(batch: &mut DraftMutationBatch, id: &str, ln: usize, parts: impl Iterator<Item = &'a str>) {
    let (mut src, mut dst, mut transform, mut op, mut seen) = (String::new(), String::new(), None, BindOp::Pass, 0u16);
    let (mut sf, mut sfr, mut sfa, mut df, mut dfr, mut dfa) = (None, None, false, None, None, false);
    let (mut su, mut sur, mut sua, mut du, mut dur, mut dua) = (None, None, false, None, None, false);
    for kv in parts {
        let Some((k, v)) = kv.split_once('=') else { push_err(batch, id, ln, format!("malformed '{kv}'")); continue; };
        let mask = match k { "src" => 1, "dst" => 2, "transform" => 4, "op" => 8, "src_frame" => 16, "dst_frame" => 32, "frame" => 48, "src_unit" => 64, "dst_unit" => 128, "unit" => 192, _ => 0 };
        if mask != 0 && (seen & mask) != 0 { push_err(batch, id, ln, format!("duplicate @bind field '{k}'")); continue; }
        seen |= mask;
        match k {
            "src" => src = v.to_string(), "dst" => dst = v.to_string(), "transform" => transform = Some(v.to_string()),
            "op" => match BindOp::parse_token(v) { Some(p) => op = p, None => push_err(batch, id, ln, format!("unknown op '{v}'")) },
            "frame" => match RefFrame::parse_token(v) { Some((f, a)) => { sf = Some(f); df = Some(f); sfr = Some(v.to_string()); dfr = Some(v.to_string()); sfa = a; dfa = a; } None => push_err(batch, id, ln, format!("unknown frame '{v}'")) },
            "src_frame" => match RefFrame::parse_token(v) { Some((f, a)) => { sf = Some(f); sfr = Some(v.to_string()); sfa = a; } None => push_err(batch, id, ln, format!("unknown src_frame '{v}'")) },
            "dst_frame" => match RefFrame::parse_token(v) { Some((f, a)) => { df = Some(f); dfr = Some(v.to_string()); dfa = a; } None => push_err(batch, id, ln, format!("unknown dst_frame '{v}'")) },
            "unit" => match SiUnits9::parse_token(v) { Some((u, a)) => { su = Some(u); du = Some(u); sur = Some(v.to_string()); dur = Some(v.to_string()); sua = a; dua = a; } None => push_err(batch, id, ln, format!("unknown unit '{v}'")) },
            "src_unit" => match SiUnits9::parse_token(v) { Some((u, a)) => { su = Some(u); sur = Some(v.to_string()); sua = a; } None => push_err(batch, id, ln, format!("unknown src_unit '{v}'")) },
            "dst_unit" => match SiUnits9::parse_token(v) { Some((u, a)) => { du = Some(u); dur = Some(v.to_string()); dua = a; } None => push_err(batch, id, ln, format!("unknown dst_unit '{v}'")) },
            other => push_err(batch, id, ln, format!("unknown @bind field '{other}'")),
        }
    }
    if src.is_empty() || dst.is_empty() { push_err(batch, id, ln, "@bind requires src and dst".to_string()); return; }
    push_stmt(batch, id, ln, MutationStmt::Bind {
        id: id.to_string(), src, dst, op, src_frame: sf, src_frame_raw: sfr, src_frame_aliased: sfa,
        dst_frame: df, dst_frame_raw: dfr, dst_frame_aliased: dfa, transform,
        src_unit: su, src_unit_raw: sur, src_unit_aliased: sua, dst_unit: du, dst_unit_raw: dur, dst_unit_aliased: dua,
    });
}

fn parse_set_line<'a>(batch: &mut DraftMutationBatch, id: &str, ln: usize, parts: impl Iterator<Item = &'a str>) {
    let (mut params, mut seen) = (Vec::new(), Vec::new());
    for kv in parts {
        let Some((k, v)) = kv.split_once('=') else { push_err(batch, id, ln, format!("bad @set token '{kv}'")); continue; };
        if k.is_empty() { push_err(batch, id, ln, format!("empty @set key '{kv}'")); continue; }
        if seen.contains(&k) { push_err(batch, id, ln, format!("duplicate @set param '{k}'")); continue; }
        seen.push(k);
        match v.parse::<f32>() { Ok(f) => params.push((k.to_string(), f)), Err(_) => push_err(batch, id, ln, format!("bad @set token '{kv}'")) }
    }
    if params.is_empty() { push_err(batch, id, ln, "@set requires key=value".to_string()); return; }
    push_stmt(batch, id, ln, MutationStmt::SetParam { id: id.to_string(), params });
}

fn parse_nquin_line<'a>(batch: &mut DraftMutationBatch, id: &str, ln: usize, mut parts: impl Iterator<Item = &'a str>) {
    let (Some(s), Some(p), Some(o)) = (parts.next(), parts.next(), parts.next()) else { push_err(batch, id, ln, "@nquin requires <s> <p> <o>".to_string()); return; };
    let (Some(subject), Some(predicate), Some(object)) = (parse_u64_token_bytes(s.as_bytes()), parse_u64_token_bytes(p.as_bytes()), parse_object_token_bytes(o.as_bytes())) else {
        push_err(batch, id, ln, "invalid @nquin token".to_string()); return;
    };
    let (mut context, mut metadata, mut declared_parity, mut seen) = (C_Q42_MUTATION_PLANE, 0u64, None, 0u8);
    for kv in parts {
        let Some((k, v)) = kv.split_once('=') else { push_err(batch, id, ln, format!("bad modifier '{kv}'")); continue; };
        let bit = match k { "ctx" => 1, "clock" | "meta" => 2, "parity" => 4, _ => 0 };
        if bit != 0 && (seen & bit) != 0 { push_err(batch, id, ln, format!("duplicate @nquin modifier '{k}'")); continue; }
        seen |= bit;
        match k {
            "ctx" => match parse_u64_token_bytes(v.as_bytes()) { Some(c) => context = c, None => push_err(batch, id, ln, format!("bad ctx '{v}'")) },
            "clock" | "meta" => match parse_u64_token_bytes(v.as_bytes()) { Some(m) => metadata = m, None => push_err(batch, id, ln, format!("bad meta '{v}'")) },
            "parity" => match parse_u64_bytes(v.as_bytes()) { Some(dp) => declared_parity = Some(dp), None => push_err(batch, id, ln, format!("bad parity '{v}'")) },
            other => push_err(batch, id, ln, format!("unknown @nquin modifier '{other}'")),
        }
    }
    push_stmt(batch, id, ln, MutationStmt::RawNQuin { id: id.to_string(), subject, predicate, object, context, metadata, declared_parity });
}

/// Strictly zero-heap Tier-1 scanner converting compact `@nquin` lines directly into caller-owned
/// 48-byte [`NQuin`] slots using the exact same byte-slice token parsers as [`parse_draft_mutations`].
pub fn scan_draft_nquins(draft: &str, out: &mut [NQuin]) -> Result<usize, DraftScanError> {
    let mut written = 0usize;
    for (idx, raw_line) in draft.as_bytes().split(|&b| b == b'\n').enumerate() {
        let line_no = idx + 1;
        let line = trim_ascii_bytes(raw_line);
        if line.is_empty() || line[0] == b'#' || line.starts_with(b"//") { continue; }
        let mut toks = line.split(|&b| b == b' ' || b == b'\t').filter(|t| !t.is_empty());
        if toks.next() != Some(b"@nquin") || toks.next().is_none() { return Err(DraftScanError::InvalidDirective { line: line_no }); }
        let (Some(s), Some(p), Some(o)) = (toks.next(), toks.next(), toks.next()) else { return Err(DraftScanError::InvalidDirective { line: line_no }); };
        let subject = parse_u64_token_bytes(s).ok_or(DraftScanError::InvalidNumber { line: line_no })?;
        let predicate = parse_u64_token_bytes(p).ok_or(DraftScanError::InvalidNumber { line: line_no })?;
        let object = parse_object_token_bytes(o).ok_or(DraftScanError::InvalidNumber { line: line_no })?;
        let (mut context, mut metadata, mut declared, mut seen) = (C_Q42_MUTATION_PLANE, 0u64, None, 0u8);
        for kv in toks {
            let eq = kv.iter().position(|&b| b == b'=').ok_or(DraftScanError::InvalidDirective { line: line_no })?;
            let (k, v) = (&kv[..eq], &kv[eq + 1..]);
            let bit = match k { b"ctx" => 1, b"meta" | b"clock" => 2, b"parity" => 4, _ => 0 };
            if bit != 0 && (seen & bit) != 0 { return Err(DraftScanError::InvalidDirective { line: line_no }); }
            seen |= bit;
            match k {
                b"ctx" => context = parse_u64_token_bytes(v).ok_or(DraftScanError::InvalidNumber { line: line_no })?,
                b"meta" | b"clock" => metadata = parse_u64_token_bytes(v).ok_or(DraftScanError::InvalidNumber { line: line_no })?,
                b"parity" => declared = Some(parse_u64_bytes(v).ok_or(DraftScanError::InvalidNumber { line: line_no })?),
                _ => return Err(DraftScanError::InvalidDirective { line: line_no }),
            }
        }
        let quin = seal_nquin(subject, predicate, object, context, metadata);
        if declared.is_some_and(|exp| exp != quin.parity) { return Err(DraftScanError::ParityMismatch { line: line_no }); }
        if written >= out.len() { return Err(DraftScanError::BufferFull { written }); }
        out[written] = quin;
        written += 1;
    }
    Ok(written)
}

#[inline]
fn trim_ascii_bytes(mut b: &[u8]) -> &[u8] {
    while let Some(&first) = b.first() { if first.is_ascii_whitespace() { b = &b[1..]; } else { break; } }
    while let Some(&last) = b.last() { if last.is_ascii_whitespace() || last == b';' { b = &b[..b.len() - 1]; } else { break; } }
    b
}

#[inline]
fn parse_u64_bytes(b: &[u8]) -> Option<u64> {
    if b.is_empty() { return None; }
    let (digits, radix) = if let Some(rest) = b.strip_prefix(b"0x").or_else(|| b.strip_prefix(b"0X")) {
        if rest.is_empty() { return None; } (rest, 16u64)
    } else { (b, 10u64) };
    let mut acc = 0u64;
    for &d in digits {
        let v = match (d, radix) {
            (b'0'..=b'9', _) => (d - b'0') as u64,
            (b'a'..=b'f', 16) => (d - b'a' + 10) as u64,
            (b'A'..=b'F', 16) => (d - b'A' + 10) as u64,
            _ => return None,
        };
        acc = acc.checked_mul(radix)?.checked_add(v)?;
    }
    Some(acc)
}

#[inline]
fn fnv1a_60_bytes(b: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in b { hash ^= byte as u64; hash = hash.wrapping_mul(0x100000001b3); }
    hash & INLINE_VALUE_MASK
}
