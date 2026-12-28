// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Future seam: `qualia-graph` (`query/`, `sparql_library/`, `daemon_graph`).

mod lexicon;
mod n3;
mod personhood;
mod shacl;
mod sparql;
mod stats;
mod volume;

#[cfg(all(
    feature = "vibe-host-full",
    any(not(target_arch = "wasm32"), feature = "wasm-scientific")
))]
mod activation;
#[cfg(feature = "vibe-host-full")]
mod authoring;
#[cfg(all(
    feature = "vibe-host-full",
    any(not(target_arch = "wasm32"), feature = "wasm-scientific")
))]
mod path;

pub use lexicon::lexicon_manifest;
pub use n3::evaluate as n3_evaluate;
pub use shacl::{extensions as shacl_extensions, validate as shacl_validate};
pub use sparql::query as sparql;
pub use stats::stats;
pub use volume::{admit_pack_slice, commit as volume_commit, open as volume_open};

#[cfg(all(
    feature = "vibe-host-full",
    any(not(target_arch = "wasm32"), feature = "wasm-scientific")
))]
pub use activation::spreading_activation;
#[cfg(feature = "vibe-host-full")]
pub use authoring::author as graph_authoring;
#[cfg(all(
    feature = "vibe-host-full",
    any(not(target_arch = "wasm32"), feature = "wasm-scientific")
))]
pub use path::shortest_path;

#[cfg(all(
    feature = "vibe-host-full",
    not(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))
))]
fn missing(span: vibe::Span, family: &str) -> Result<vibe::Value, vibe::Diagnostic> {
    Err(super::args::need_scientific(span, family))
}

#[cfg(all(
    feature = "vibe-host-full",
    not(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))
))]
/// `?::shortest_path`.
pub fn shortest_path(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    missing(span, "GraphReasoning")
}

#[cfg(all(
    feature = "vibe-host-full",
    not(any(not(target_arch = "wasm32"), feature = "wasm-scientific"))
))]
/// `?::spreading_activation`.
pub fn spreading_activation(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    missing(span, "GraphReasoning")
}
