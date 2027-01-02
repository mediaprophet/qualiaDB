// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Execution-host guard for Studio / Hypermedia production morphisms invoked against generic `PoetSnapshot`.
//!
//! Directs callers attempting `hypermedia.*`, `synth.*`, or Studio `qualia.<domain>.*` capabilities
//! on `vibe_invoke` / `vibe_eval` to `synth_produce_present`.
//! Follows `AGENTS.md` §0-B (<500 lines).

use serde_json::json;
use std::collections::HashMap;

/// Studio / Hypermedia production `qualia.<domain>.` prefixes owned by Synth `ProductionSession`
/// (`asset-production-vibe::ontology`) and not bound in generic `PoetSnapshot`.
const STUDIO_QUALIA_PREFIXES: &[&str] = &[
    "qualia.accessibility.",
    "qualia.acoustics.",
    "qualia.agronomy.",
    "qualia.ai.",
    "qualia.anatomy.",
    "qualia.anvil.",
    "qualia.bio.",
    "qualia.biology.",
    "qualia.biosphere.",
    "qualia.botany.",
    "qualia.category.",
    "qualia.chemistry.",
    "qualia.chemosensory.",
    "qualia.chronicle.",
    "qualia.compute.",
    "qualia.container.",
    "qualia.cooperative.",
    "qualia.cosmos.",
    "qualia.crypto.",
    "qualia.discourse.",
    "qualia.ecology.",
    "qualia.economics.",
    "qualia.ecopunk.",
    "qualia.electromagnetics.",
    "qualia.emf.",
    "qualia.environment.",
    "qualia.epistemics.",
    "qualia.ergonomics.",
    "qualia.evolution.",
    "qualia.fabrication.",
    "qualia.genomics.",
    "qualia.geodesy.",
    "qualia.geology.",
    "qualia.geometry.",
    "qualia.geospatial.",
    "qualia.glyph.",
    "qualia.governance.",
    "qualia.graph.",
    "qualia.hmc.",
    "qualia.inference.",
    "qualia.infrastructure.",
    "qualia.interchange.",
    "qualia.kinetics.",
    "qualia.knowledge.",
    "qualia.linguistics.",
    "qualia.logic.",
    "qualia.manifold.",
    "qualia.materials.",
    "qualia.math.",
    "qualia.matter.",
    "qualia.medical.",
    "qualia.meteorology.",
    "qualia.microbiology.",
    "qualia.narrative.",
    "qualia.network.",
    "qualia.neuro.",
    "qualia.oceanography.",
    "qualia.openworld.",
    "qualia.physics.",
    "qualia.poet.",
    "qualia.privacy.",
    "qualia.provenance.",
    "qualia.q42.",
    "qualia.quantum.",
    "qualia.radiance.",
    "qualia.relativity.",
    "qualia.rights.",
    "qualia.science.",
    "qualia.sensing.",
    "qualia.solvers.",
    "qualia.species.",
    "qualia.species_corpus.",
    "qualia.statistics.",
    "qualia.storage.",
    "qualia.surface.",
    "qualia.surrogate.",
    "qualia.svt.",
    "qualia.synthetic.",
    "qualia.topology.",
    "qualia.twin.",
    "qualia.urbanism.",
    "qualia.vibe.",
    "qualia.vision.",
    "qualia.welfare.",
    "qualia.wellfair.",
    "qualia.wellfare.",
    "qualia.zoology.",
];

/// Returns `true` when `id` belongs to the Synth / Hypermedia Studio production catalog
/// and is not bound on the generic `PoetSnapshot` host.
pub fn is_studio_only_capability(id: &str) -> bool {
    if qualia_poet_host::invoke::ids::ALL_BOUND.contains(&id) {
        return false;
    }
    id.starts_with("hypermedia.")
        || id.starts_with("synth.")
        || STUDIO_QUALIA_PREFIXES.iter().any(|p| id.starts_with(p))
}

pub(super) fn wrong_execution_host_json(id: &str) -> String {
    json!({
        "status": "error",
        "id": id,
        "host": "qualia.poet.snapshot",
        "error": {
            "code": "wrong_execution_host",
            "message": "Asset and Studio production operations execute in Synth ProductionSession. Use synth_find / synth_operation_contracts to discover them and synth_produce_present with capability.invoke inside source. They are not bound in the generic Poet snapshot."
        },
        "production_tool": "synth_produce_present",
        "handle_lifetime": "one production source evaluation; export encoded resources before the session ends"
    })
    .to_string()
}

pub(super) fn extract_studio_invoke_from_diag(msg: &str) -> Option<&str> {
    let rest = msg.split("capability.invoke(").nth(1)?;
    let id = rest.split(')').next()?.trim().trim_matches('"');
    if is_studio_only_capability(id) {
        Some(id)
    } else {
        None
    }
}

pub(super) fn find_studio_invoke_in_program(program: &vibe::Program) -> Option<String> {
    for req in &program.requires {
        if is_studio_only_capability(&req.id) {
            return Some(req.id.clone());
        }
    }
    let mut cap_aliases = vec!["capability".to_string()];
    for imp in &program.imports {
        let ns = imp
            .path
            .strip_prefix("vibe:0.1/")
            .or_else(|| imp.path.strip_prefix("vibe:0.3/"))
            .unwrap_or(&imp.path);
        if ns == "capability" {
            if let Some(alias) = &imp.alias {
                cap_aliases.push(alias.clone());
            }
        }
    }
    let aliases_map: HashMap<&str, bool> = cap_aliases.iter().map(|s| (s.as_str(), true)).collect();
    for item in &program.items {
        if let Some(hit) = scan_item(item, &aliases_map) {
            return Some(hit);
        }
    }
    None
}

fn scan_item(item: &vibe::Item, cap_aliases: &HashMap<&str, bool>) -> Option<String> {
    match item {
        vibe::Item::Function(f) => scan_block(&f.body, cap_aliases),
        vibe::Item::Hook(h) => scan_block(&h.body, cap_aliases),
        vibe::Item::Const(c) => scan_expr(&c.value, cap_aliases),
        vibe::Item::Cell(c) => scan_expr(&c.expr, cap_aliases)
            .or_else(|| c.when.as_ref().and_then(|w| scan_expr(w, cap_aliases))),
        vibe::Item::Statement(s) => scan_stmt(s, cap_aliases),
        vibe::Item::Material(m) => m
            .properties
            .iter()
            .find_map(|na| scan_expr(&na.value, cap_aliases)),
        vibe::Item::Present(p) => p
            .properties
            .iter()
            .find_map(|na| scan_expr(&na.value, cap_aliases)),
        vibe::Item::Law(l) => {
            scan_expr(&l.condition, cap_aliases).or_else(|| scan_expr(&l.consequence, cap_aliases))
        }
        _ => None,
    }
}

fn scan_block(block: &vibe::Block, cap_aliases: &HashMap<&str, bool>) -> Option<String> {
    block.stmts.iter().find_map(|s| scan_stmt(s, cap_aliases))
}

fn scan_stmt(stmt: &vibe::Stmt, cap_aliases: &HashMap<&str, bool>) -> Option<String> {
    match stmt {
        vibe::Stmt::Let { value, .. }
        | vibe::Stmt::Return { value, .. }
        | vibe::Stmt::Yield { value, .. } => value.as_ref().and_then(|e| scan_expr(e, cap_aliases)),
        vibe::Stmt::LetPat { value, .. } => scan_expr(value, cap_aliases),
        vibe::Stmt::Assign { target, value, .. } => {
            scan_expr(target, cap_aliases).or_else(|| scan_expr(value, cap_aliases))
        }
        vibe::Stmt::If {
            cond,
            then_block,
            else_block,
            ..
        } => scan_expr(cond, cap_aliases)
            .or_else(|| scan_block(then_block, cap_aliases))
            .or_else(|| else_block.as_deref().and_then(|e| scan_stmt(e, cap_aliases))),
        vibe::Stmt::For { iter, body, .. } => {
            scan_expr(iter, cap_aliases).or_else(|| scan_block(body, cap_aliases))
        }
        vibe::Stmt::While { cond, body, .. } => {
            scan_expr(cond, cap_aliases).or_else(|| scan_block(body, cap_aliases))
        }
        vibe::Stmt::Match {
            scrutinee, arms, ..
        } => scan_expr(scrutinee, cap_aliases).or_else(|| {
            arms.iter().find_map(|a| match &a.body {
                vibe::ArmBody::Block(b) => scan_block(b, cap_aliases),
                vibe::ArmBody::Expr(e) => scan_expr(e, cap_aliases),
            })
        }),
        vibe::Stmt::Transaction { body, .. } | vibe::Stmt::Block(body) => {
            scan_block(body, cap_aliases)
        }
        vibe::Stmt::Effect { expr, .. } | vibe::Stmt::Expr { expr, .. } => {
            scan_expr(expr, cap_aliases)
        }
    }
}

fn scan_expr(expr: &vibe::Expr, cap_aliases: &HashMap<&str, bool>) -> Option<String> {
    match &expr.kind {
        vibe::ExprKind::Call { callee, args } => {
            let is_cap_invoke = matches!(
                &callee.kind,
                vibe::ExprKind::Member { recv, name }
                    if name == "invoke"
                        && recv.ident_name().is_some_and(|ns| cap_aliases.contains_key(ns))
            );
            if is_cap_invoke {
                let target_id = args.iter().find_map(|a| match a {
                    vibe::Arg::Pos(vibe::Expr {
                        kind: vibe::ExprKind::Literal(vibe::Literal::String(s)),
                        ..
                    }) => Some(s.as_str()),
                    vibe::Arg::Named(vibe::NamedArg {
                        name,
                        value:
                            vibe::Expr {
                                kind: vibe::ExprKind::Literal(vibe::Literal::String(s)),
                                ..
                            },
                        ..
                    }) if name == "id" || name == "capability" => Some(s.as_str()),
                    _ => None,
                });
                if let Some(id) = target_id {
                    if is_studio_only_capability(id) {
                        return Some(id.to_string());
                    }
                }
            }
            scan_expr(callee, cap_aliases).or_else(|| {
                args.iter().find_map(|a| match a {
                    vibe::Arg::Pos(e) | vibe::Arg::Named(vibe::NamedArg { value: e, .. }) => {
                        scan_expr(e, cap_aliases)
                    }
                })
            })
        }
        vibe::ExprKind::Binary { left, right, .. } | vibe::ExprKind::Pipe { left, right } => {
            scan_expr(left, cap_aliases).or_else(|| scan_expr(right, cap_aliases))
        }
        vibe::ExprKind::Unary { expr: inner, .. }
        | vibe::ExprKind::Await(inner)
        | vibe::ExprKind::Try(inner)
        | vibe::ExprKind::Member { recv: inner, .. }
        | vibe::ExprKind::Lambda { body: inner, .. } => scan_expr(inner, cap_aliases),
        vibe::ExprKind::Index { recv, index } => {
            scan_expr(recv, cap_aliases).or_else(|| scan_expr(index, cap_aliases))
        }
        vibe::ExprKind::List(xs) | vibe::ExprKind::Interpolate(xs) => {
            xs.iter().find_map(|x| scan_expr(x, cap_aliases))
        }
        vibe::ExprKind::Record(fs) => fs.iter().find_map(|na| scan_expr(&na.value, cap_aliases)),
        vibe::ExprKind::IfElse {
            cond,
            then_value,
            else_value,
        } => scan_expr(cond, cap_aliases)
            .or_else(|| scan_expr(then_value, cap_aliases))
            .or_else(|| scan_expr(else_value, cap_aliases)),
        _ => None,
    }
}
