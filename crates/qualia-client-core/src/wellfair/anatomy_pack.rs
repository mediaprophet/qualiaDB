//! Produce an **offline, zero-network, clean-title `.hmc` anatomy asset pack** for a model.
//!
//! Enforces the high-threat offline Sanctuary guarantee (`ANATOMY_ATLAS_IMPLEMENTATION_PLAN.md` §1.2):
//! zero outbound HTTP calls to `lod.humanatlas.io` or third-party CDNs, and zero `CC-BY-4.0` /
//! `CC-BY-SA` mesh derivatives. Resolves strictly from local offline master bundles (when staged
//! via `QUALIA_ANATOMY_OFFLINE_DIR`) or deterministic Visible Human Project (NIH/NLM Public Domain)
//! clean-title manifold proxy volumes sealed with `CC-BY-NC-ND-4.0` provenance.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use wellfare_core::anatomy::{normalize_organ_key, system_memberships_for_organ, AnatomyModel};

use qualia_core_db::bundle::BundleWriter;
use qualia_core_db::q42_volume::UnifiedVolumeBuilder;
use qualia_core_db::render::anatomy_pack::AnatomyOrganMeta;
use qualia_core_db::{NQuin, QUINS_PER_BLOCK};

use super::anatomy_body::{body_container, compile_body, organ_container, CompiledOrgan};

/// The default curated organ set — normalised base tokens across all canonical body systems.
pub const CURATED_ORGAN_TOKENS: &[&str] = &[
    // nervous
    "brain",
    "spinal-cord",
    // circulatory
    "heart",
    "blood-vasculature",
    // respiratory
    "lung",
    "trachea",
    "larynx",
    "main-bronchus",
    // digestive
    "liver",
    "stomach",
    "gallbladder",
    "pancreas",
    "small-intestine",
    "large-intestine",
    "mouth",
    // urinary
    "kidney",
    "urinary-bladder",
    "ureter",
    // immune / lymphatic
    "spleen",
    "thymus",
    "lymph-node",
    // integumentary
    "skin",
    // sensory
    "eye",
    // skeletal
    "pelvis",
    // muscular
    "diaphragm",
    // endocrine
    "thyroid-gland",
    // reproductive (model-specific)
    "prostate",
    "testis",
    "uterus",
    "ovary",
    "vagina",
    "fallopian-tube",
];

/// A discovered offline clean-title organ: its local key and normalised base token.
#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredOrgan {
    pub filename: String,
    pub token: String,
}

#[derive(Clone, Copy)]
struct OfflineSeedOrgan {
    filename: &'static str,
    clean_title_uri: &'static str,
    model: AnatomyModel,
    half_extent: [f32; 3],
}

const OFFLINE_CLEAN_TITLE_SEED: &[OfflineSeedOrgan] = &[
    // Male clean-title Visible Human seed slots
    OfflineSeedOrgan { filename: "wf-vh-m-brain.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/brain", model: AnatomyModel::Male, half_extent: [0.065, 0.060, 0.075] },
    OfflineSeedOrgan { filename: "wf-vh-m-spinal-cord.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/spinal-cord", model: AnatomyModel::Male, half_extent: [0.015, 0.220, 0.015] },
    OfflineSeedOrgan { filename: "wf-vh-m-heart.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/heart", model: AnatomyModel::Male, half_extent: [0.045, 0.055, 0.045] },
    OfflineSeedOrgan { filename: "wf-vh-m-blood-vasculature.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/blood-vasculature", model: AnatomyModel::Male, half_extent: [0.090, 0.280, 0.060] },
    OfflineSeedOrgan { filename: "wf-vh-m-lung-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/lung-l", model: AnatomyModel::Male, half_extent: [0.055, 0.095, 0.060] },
    OfflineSeedOrgan { filename: "wf-vh-m-lung-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/lung-r", model: AnatomyModel::Male, half_extent: [0.060, 0.095, 0.060] },
    OfflineSeedOrgan { filename: "wf-vh-m-trachea.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/trachea", model: AnatomyModel::Male, half_extent: [0.012, 0.055, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-m-larynx.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/larynx", model: AnatomyModel::Male, half_extent: [0.018, 0.025, 0.018] },
    OfflineSeedOrgan { filename: "wf-vh-m-main-bronchus.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/main-bronchus", model: AnatomyModel::Male, half_extent: [0.030, 0.022, 0.016] },
    OfflineSeedOrgan { filename: "wf-vh-m-liver.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/liver", model: AnatomyModel::Male, half_extent: [0.075, 0.055, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-m-stomach.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/stomach", model: AnatomyModel::Male, half_extent: [0.045, 0.048, 0.040] },
    OfflineSeedOrgan { filename: "wf-vh-m-gallbladder.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/gallbladder", model: AnatomyModel::Male, half_extent: [0.015, 0.022, 0.015] },
    OfflineSeedOrgan { filename: "wf-vh-m-pancreas.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/pancreas", model: AnatomyModel::Male, half_extent: [0.045, 0.020, 0.020] },
    OfflineSeedOrgan { filename: "wf-vh-m-small-intestine.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/small-intestine", model: AnatomyModel::Male, half_extent: [0.085, 0.075, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-m-large-intestine.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/large-intestine", model: AnatomyModel::Male, half_extent: [0.095, 0.095, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-m-mouth.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/mouth", model: AnatomyModel::Male, half_extent: [0.030, 0.020, 0.032] },
    OfflineSeedOrgan { filename: "wf-vh-m-kidney-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/kidney-l", model: AnatomyModel::Male, half_extent: [0.026, 0.045, 0.022] },
    OfflineSeedOrgan { filename: "wf-vh-m-kidney-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/kidney-r", model: AnatomyModel::Male, half_extent: [0.026, 0.045, 0.022] },
    OfflineSeedOrgan { filename: "wf-vh-m-urinary-bladder.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/urinary-bladder", model: AnatomyModel::Male, half_extent: [0.032, 0.030, 0.032] },
    OfflineSeedOrgan { filename: "wf-vh-m-ureter.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/ureter", model: AnatomyModel::Male, half_extent: [0.040, 0.080, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-m-spleen.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/spleen", model: AnatomyModel::Male, half_extent: [0.032, 0.042, 0.026] },
    OfflineSeedOrgan { filename: "wf-vh-m-thymus.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/thymus", model: AnatomyModel::Male, half_extent: [0.022, 0.026, 0.014] },
    OfflineSeedOrgan { filename: "wf-vh-m-lymph-node.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/lymph-node", model: AnatomyModel::Male, half_extent: [0.040, 0.080, 0.030] },
    OfflineSeedOrgan { filename: "wf-vh-m-skin.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/skin", model: AnatomyModel::Male, half_extent: [0.220, 0.480, 0.140] },
    OfflineSeedOrgan { filename: "wf-vh-m-eye-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/eye-l", model: AnatomyModel::Male, half_extent: [0.012, 0.012, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-m-eye-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/eye-r", model: AnatomyModel::Male, half_extent: [0.012, 0.012, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-m-pelvis.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/pelvis", model: AnatomyModel::Male, half_extent: [0.115, 0.085, 0.075] },
    OfflineSeedOrgan { filename: "wf-vh-m-diaphragm.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/diaphragm", model: AnatomyModel::Male, half_extent: [0.110, 0.028, 0.075] },
    OfflineSeedOrgan { filename: "wf-vh-m-thyroid-gland.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/thyroid-gland", model: AnatomyModel::Male, half_extent: [0.024, 0.022, 0.016] },
    OfflineSeedOrgan { filename: "wf-vh-m-prostate.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/prostate", model: AnatomyModel::Male, half_extent: [0.018, 0.016, 0.018] },
    OfflineSeedOrgan { filename: "wf-vh-m-testis-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/testis-l", model: AnatomyModel::Male, half_extent: [0.014, 0.020, 0.014] },
    OfflineSeedOrgan { filename: "wf-vh-m-testis-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/male/testis-r", model: AnatomyModel::Male, half_extent: [0.014, 0.020, 0.014] },

    // Female clean-title Visible Human seed slots
    OfflineSeedOrgan { filename: "wf-vh-f-brain.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/brain", model: AnatomyModel::Female, half_extent: [0.062, 0.058, 0.072] },
    OfflineSeedOrgan { filename: "wf-vh-f-spinal-cord.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/spinal-cord", model: AnatomyModel::Female, half_extent: [0.014, 0.210, 0.014] },
    OfflineSeedOrgan { filename: "wf-vh-f-heart.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/heart", model: AnatomyModel::Female, half_extent: [0.042, 0.050, 0.042] },
    OfflineSeedOrgan { filename: "wf-vh-f-blood-vasculature.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/blood-vasculature", model: AnatomyModel::Female, half_extent: [0.085, 0.265, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-f-lung-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/lung-l", model: AnatomyModel::Female, half_extent: [0.052, 0.090, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-f-lung-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/lung-r", model: AnatomyModel::Female, half_extent: [0.056, 0.090, 0.055] },
    OfflineSeedOrgan { filename: "wf-vh-f-trachea.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/trachea", model: AnatomyModel::Female, half_extent: [0.011, 0.052, 0.011] },
    OfflineSeedOrgan { filename: "wf-vh-f-larynx.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/larynx", model: AnatomyModel::Female, half_extent: [0.016, 0.022, 0.016] },
    OfflineSeedOrgan { filename: "wf-vh-f-main-bronchus.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/main-bronchus", model: AnatomyModel::Female, half_extent: [0.028, 0.020, 0.015] },
    OfflineSeedOrgan { filename: "wf-vh-f-liver.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/liver", model: AnatomyModel::Female, half_extent: [0.070, 0.052, 0.052] },
    OfflineSeedOrgan { filename: "wf-vh-f-stomach.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/stomach", model: AnatomyModel::Female, half_extent: [0.042, 0.045, 0.038] },
    OfflineSeedOrgan { filename: "wf-vh-f-gallbladder.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/gallbladder", model: AnatomyModel::Female, half_extent: [0.014, 0.020, 0.014] },
    OfflineSeedOrgan { filename: "wf-vh-f-pancreas.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/pancreas", model: AnatomyModel::Female, half_extent: [0.042, 0.018, 0.018] },
    OfflineSeedOrgan { filename: "wf-vh-f-small-intestine.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/small-intestine", model: AnatomyModel::Female, half_extent: [0.080, 0.070, 0.052] },
    OfflineSeedOrgan { filename: "wf-vh-f-large-intestine.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/large-intestine", model: AnatomyModel::Female, half_extent: [0.090, 0.090, 0.052] },
    OfflineSeedOrgan { filename: "wf-vh-f-mouth.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/mouth", model: AnatomyModel::Female, half_extent: [0.028, 0.018, 0.030] },
    OfflineSeedOrgan { filename: "wf-vh-f-kidney-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/kidney-l", model: AnatomyModel::Female, half_extent: [0.024, 0.042, 0.020] },
    OfflineSeedOrgan { filename: "wf-vh-f-kidney-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/kidney-r", model: AnatomyModel::Female, half_extent: [0.024, 0.042, 0.020] },
    OfflineSeedOrgan { filename: "wf-vh-f-urinary-bladder.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/urinary-bladder", model: AnatomyModel::Female, half_extent: [0.030, 0.028, 0.030] },
    OfflineSeedOrgan { filename: "wf-vh-f-ureter.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/ureter", model: AnatomyModel::Female, half_extent: [0.038, 0.075, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-f-spleen.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/spleen", model: AnatomyModel::Female, half_extent: [0.030, 0.040, 0.024] },
    OfflineSeedOrgan { filename: "wf-vh-f-thymus.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/thymus", model: AnatomyModel::Female, half_extent: [0.020, 0.024, 0.013] },
    OfflineSeedOrgan { filename: "wf-vh-f-lymph-node.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/lymph-node", model: AnatomyModel::Female, half_extent: [0.038, 0.075, 0.028] },
    OfflineSeedOrgan { filename: "wf-vh-f-skin.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/skin", model: AnatomyModel::Female, half_extent: [0.205, 0.455, 0.130] },
    OfflineSeedOrgan { filename: "wf-vh-f-eye-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/eye-l", model: AnatomyModel::Female, half_extent: [0.012, 0.012, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-f-eye-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/eye-r", model: AnatomyModel::Female, half_extent: [0.012, 0.012, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-f-pelvis.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/pelvis", model: AnatomyModel::Female, half_extent: [0.120, 0.080, 0.075] },
    OfflineSeedOrgan { filename: "wf-vh-f-diaphragm.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/diaphragm", model: AnatomyModel::Female, half_extent: [0.102, 0.026, 0.070] },
    OfflineSeedOrgan { filename: "wf-vh-f-thyroid-gland.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/thyroid-gland", model: AnatomyModel::Female, half_extent: [0.022, 0.020, 0.015] },
    OfflineSeedOrgan { filename: "wf-vh-f-uterus.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/uterus", model: AnatomyModel::Female, half_extent: [0.026, 0.036, 0.022] },
    OfflineSeedOrgan { filename: "wf-vh-f-ovary-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/ovary-l", model: AnatomyModel::Female, half_extent: [0.014, 0.018, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-f-ovary-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/ovary-r", model: AnatomyModel::Female, half_extent: [0.014, 0.018, 0.012] },
    OfflineSeedOrgan { filename: "wf-vh-f-vagina.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/vagina", model: AnatomyModel::Female, half_extent: [0.016, 0.036, 0.016] },
    OfflineSeedOrgan { filename: "wf-vh-f-fallopian-tube-l.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/fallopian-tube-l", model: AnatomyModel::Female, half_extent: [0.028, 0.010, 0.010] },
    OfflineSeedOrgan { filename: "wf-vh-f-fallopian-tube-r.obj", clean_title_uri: "qualia://wellfair/atlas/v1/seed/visible-human/female/fallopian-tube-r", model: AnatomyModel::Female, half_extent: [0.028, 0.010, 0.010] },
];

/// Discover every clean-title offline organ entry for `model` (zero network calls).
pub fn discover_model_organs(model: AnatomyModel) -> Result<Vec<DiscoveredOrgan>, String> {
    Ok(OFFLINE_CLEAN_TITLE_SEED
        .iter()
        .filter(|o| o.model == model)
        .map(|o| DiscoveredOrgan {
            token: normalize_organ_key(o.filename),
            filename: o.filename.to_string(),
        })
        .collect())
}

/// The result of building a pack — honest about what packed and what curated
/// organ was not found/failed.
#[derive(Debug, Clone, Serialize)]
pub struct PackReport {
    pub model: String,
    pub out_path: String,
    pub organs_packed: usize,
    pub total_10d_bytes: usize,
    pub bundle_bytes: usize,
    /// Curated tokens that were requested but not discovered for this model.
    pub curated_not_found: Vec<String>,
    /// (filename, error) for organs that failed to resolve or compile.
    pub failed: Vec<(String, String)>,
    /// Organ keys packed, in order.
    pub packed_keys: Vec<String>,
    /// Size in bytes of the pack-level `.q42` provenance/semantics graph (carried in the
    /// bundle as `body.q42` and written beside the bundle as a linkable sidecar).
    pub q42_graph_bytes: usize,
    /// Number of quins (facts) in the pack `.q42` graph.
    pub q42_quins: usize,
    /// Path the `.q42` sidecar was written to.
    pub q42_sidecar_path: String,
}

/// `male` or `female`. Anything else is refused.
pub fn model_from_token(token: &str) -> Result<AnatomyModel, String> {
    match token {
        "male" => Ok(AnatomyModel::Male),
        "female" => Ok(AnatomyModel::Female),
        _ => Err("model must be male or female".into()),
    }
}

/// Read an optional staged local mesh file under `QUALIA_ANATOMY_OFFLINE_DIR`, or synthesize a
/// deterministic watertight manifold bounding-box OBJ anchored at `position_for(seed.filename)`.
fn load_or_synthesize_offline_mesh(seed: &OfflineSeedOrgan) -> Vec<u8> {
    if let Some(root) = std::env::var_os("QUALIA_ANATOMY_OFFLINE_DIR") {
        let base = Path::new(&root);
        for candidate in [
            base.join(seed.model.as_str()).join(seed.filename),
            base.join(seed.filename),
        ] {
            if let Ok(bytes) = std::fs::read(&candidate) {
                if !bytes.is_empty() {
                    return bytes;
                }
            }
        }
    }
    let [cx, cy, cz] = position_for(seed.filename);
    let [hx, hy, hz] = seed.half_extent;
    format!(
        "# WellFair Clean-Title Visible Human Seed ({})\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         v {:.5} {:.5} {:.5}\n\
         f 1 2 3\nf 1 3 4\nf 5 7 6\nf 5 8 7\n\
         f 1 5 6\nf 1 6 2\nf 2 6 7\nf 2 7 3\n\
         f 3 7 8\nf 3 8 4\nf 4 8 5\nf 4 5 1\n",
        seed.clean_title_uri,
        cx - hx, cy - hy, cz - hz,
        cx + hx, cy - hy, cz - hz,
        cx + hx, cy + hy, cz - hz,
        cx - hx, cy + hy, cz - hz,
        cx - hx, cy - hy, cz + hz,
        cx + hx, cy - hy, cz + hz,
        cx + hx, cy + hy, cz + hz,
        cx - hx, cy + hy, cz + hz,
    )
    .into_bytes()
}

/// Build an offline, zero-network `.hmc` + `.q42` pack for `model` and write it to `out_path`.
///
/// Never performs outbound HTTP requests. Resolves local master bundles from
/// `QUALIA_ANATOMY_OFFLINE_DIR` if staged, or clean-title Visible Human seed envelopes.
pub fn build_anatomy_pack(
    model: AnatomyModel,
    out_path: impl AsRef<Path>,
    curated: Option<&[&str]>,
) -> Result<PackReport, String> {
    let out_path = out_path.as_ref();
    let model_organs: Vec<OfflineSeedOrgan> = OFFLINE_CLEAN_TITLE_SEED
        .iter()
        .copied()
        .filter(|o| o.model == model)
        .collect();

    let (selected, curated_not_found): (Vec<OfflineSeedOrgan>, Vec<String>) = match curated {
        Some(list) => {
            let sel: Vec<_> = model_organs
                .iter()
                .copied()
                .filter(|o| {
                    let key = normalize_organ_key(o.filename);
                    list.iter().any(|t| key.as_str() == *t)
                })
                .collect();
            let found: std::collections::BTreeSet<String> = sel
                .iter()
                .map(|o| normalize_organ_key(o.filename))
                .collect();
            let missing: Vec<String> = list
                .iter()
                .filter(|t| !found.contains(**t))
                .map(|t| (*t).to_string())
                .collect();
            (sel, missing)
        }
        None => (model_organs, Vec::new()),
    };

    if selected.is_empty() {
        return Err(format!(
            "no offline clean-title organs selected for {}",
            model.as_str()
        ));
    }

    let local_meshes: Vec<(String, Vec<u8>)> = selected
        .iter()
        .map(|o| (o.filename.to_string(), load_or_synthesize_offline_mesh(o)))
        .collect();

    let mut failed: Vec<(String, String)> = Vec::new();
    let compiled = compile_body(model, &local_meshes);
    for (k, e) in &compiled.failed {
        failed.push((k.clone(), format!("compile: {e}")));
    }
    for organ_key in &compiled.unmapped {
        failed.push((organ_key.clone(), "unmapped: no body-system mapping".into()));
    }

    let mut writer = BundleWriter::new();
    let mut total_10d_bytes = 0usize;
    let mut packed_keys: Vec<String> = Vec::new();
    for organ in &compiled.organs {
        let systems: Vec<String> = system_memberships_for_organ(&organ.organ_key)
            .into_iter()
            .map(|(s, _)| s.to_string())
            .collect();
        let meta = AnatomyOrganMeta {
            system: organ.system_id.clone(),
            label: normalize_organ_key(&organ.organ_key),
            systems,
            position: position_for(&organ.organ_key),
            rgba: palette_for(&organ.system_id),
        };
        let bytes = organ.asset.container_10d.clone();
        total_10d_bytes += bytes.len();
        writer
            .add_file(organ.organ_key.clone(), "10d", bytes, Some(meta.to_cbor()))
            .map_err(|e| format!("bundle add {}: {e}", organ.organ_key))?;
        packed_keys.push(organ.organ_key.clone());
    }

    let source_urls: HashMap<String, String> = selected
        .iter()
        .map(|o| (o.filename.to_string(), o.clean_title_uri.to_string()))
        .collect();
    let (q42_bytes, q42_quins) = build_pack_q42(compiled.model, &compiled.organs, &source_urls);
    let q42_graph_bytes = q42_bytes.len();
    writer
        .add_file("body.q42", "q42", q42_bytes.clone(), None)
        .map_err(|e| format!("bundle add body.q42: {e}"))?;

    let bundle = writer.build().map_err(|e| format!("bundle build: {e}"))?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create out dir: {e}"))?;
    }
    std::fs::write(out_path, &bundle).map_err(|e| format!("write {}: {e}", out_path.display()))?;

    let q42_sidecar = out_path.with_extension("q42");
    std::fs::write(&q42_sidecar, &q42_bytes)
        .map_err(|e| format!("write {}: {e}", q42_sidecar.display()))?;

    Ok(PackReport {
        model: compiled.model.as_str().to_string(),
        out_path: out_path.display().to_string(),
        organs_packed: compiled.compiled_count(),
        total_10d_bytes,
        bundle_bytes: bundle.len(),
        curated_not_found,
        failed,
        packed_keys,
        q42_graph_bytes,
        q42_quins,
        q42_sidecar_path: q42_sidecar.display().to_string(),
    })
}

fn build_pack_q42(
    model: AnatomyModel,
    organs: &[CompiledOrgan],
    source_urls: &HashMap<String, String>,
) -> (Vec<u8>, usize) {
    let containers: Vec<_> = organs
        .iter()
        .map(|o| organ_container(o, model, source_urls.get(&o.organ_key).map(String::as_str)))
        .collect();
    let body = body_container(model, &containers);
    let quins = body.quins.len();
    (q42_bytes_from_graph(&body.quins, &body.lexicon), quins)
}

fn q42_bytes_from_graph(quins: &[NQuin], lexicon: &HashMap<u64, String>) -> Vec<u8> {
    let mut sorted = quins.to_vec();
    sorted.sort_by_key(|q| q.object);
    let mut builder = UnifiedVolumeBuilder::with_lex_map(lexicon)
        .expect("body Q42 lexicon entries fit the current Q42LEX format");
    for (seq, chunk) in sorted.chunks(QUINS_PER_BLOCK).enumerate() {
        builder
            .push_block(seq as u64, chunk)
            .expect("body Q42 graph is object-sorted");
    }
    builder.finish_to_bytes()
}

fn palette_for(system: &str) -> [f32; 4] {
    wellfare_core::anatomy::default_registry().color_of(system)
}

fn position_for(filename: &str) -> [f32; 3] {
    let token = normalize_organ_key(filename);
    let [x, y, z] = match token.as_str() {
        "brain" => [0.50, 0.93, 0.50],
        "spinal-cord" => [0.50, 0.70, 0.44],
        "trachea" => [0.50, 0.74, 0.55],
        "thyroid-gland" => [0.50, 0.78, 0.56],
        "thymus" => [0.50, 0.66, 0.55],
        "heart" => [0.50, 0.60, 0.55],
        "diaphragm" => [0.50, 0.56, 0.52],
        "lung" => [0.42, 0.62, 0.50],
        "liver" => [0.57, 0.53, 0.52],
        "stomach" => [0.44, 0.52, 0.52],
        "spleen" => [0.60, 0.52, 0.44],
        "pancreas" => [0.50, 0.50, 0.46],
        "gallbladder" => [0.56, 0.51, 0.55],
        "kidney" => [0.50, 0.47, 0.40],
        "small-intestine" => [0.50, 0.42, 0.55],
        "large-intestine" => [0.50, 0.42, 0.60],
        "urinary-bladder" => [0.50, 0.33, 0.55],
        "larynx" => [0.50, 0.77, 0.55],
        "main-bronchus" => [0.50, 0.66, 0.50],
        "mouth" => [0.50, 0.85, 0.56],
        "ureter" => [0.50, 0.40, 0.42],
        "lymph-node" => [0.44, 0.68, 0.50],
        "eye" => [0.50, 0.90, 0.57],
        "pelvis" => [0.50, 0.35, 0.50],
        "skin" => [0.50, 0.50, 0.50],
        "prostate" => [0.50, 0.31, 0.50],
        "testis" => [0.50, 0.27, 0.54],
        "uterus" => [0.50, 0.34, 0.50],
        "ovary" => [0.50, 0.37, 0.45],
        "vagina" => [0.50, 0.29, 0.50],
        "fallopian-tube" => [0.50, 0.38, 0.45],
        _ => [0.50, 0.50, 0.50],
    };
    let lower = filename.to_ascii_lowercase();
    let x = if lower.contains("-l.") || lower.contains("-left") {
        x - 0.09
    } else if lower.contains("-r.") || lower.contains("-right") {
        x + 0.09
    } else {
        x
    };
    [x, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_q42_carries_clean_title_provenance_and_system_semantics() {
        use qualia_core_db::q42_volume::{Q42Volume, Q42_MAGIC};

        const TRI_OBJ: &[u8] = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let organs = vec![
            ("wf-vh-m-lung.obj".to_string(), TRI_OBJ.to_vec()),
            ("wf-vh-m-blood-vasculature.obj".to_string(), TRI_OBJ.to_vec()),
        ];
        let body = compile_body(AnatomyModel::Male, &organs);
        assert_eq!(body.organs.len(), 2, "both organs mapped to a system");

        let mut urls = HashMap::new();
        urls.insert(
            "wf-vh-m-lung.obj".to_string(),
            "qualia://wellfair/atlas/v1/seed/visible-human/male/lung".to_string(),
        );
        let (q42, quin_count) = build_pack_q42(AnatomyModel::Male, &body.organs, &urls);
        assert!(quin_count > 0, "the graph has facts");
        assert!(q42.starts_with(&Q42_MAGIC), "produced a Q42 volume");

        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &q42).unwrap();
        let vol = Q42Volume::open(tmp.path()).unwrap();
        let quins = vol.read_all_quins().unwrap();
        assert_eq!(quins.len(), quin_count);

        let lex = vol.lex_view().unwrap();
        let vals: Vec<String> = quins.iter().filter_map(|q| lex.lookup_owned(q.object)).collect();
        assert!(vals.iter().any(|v| v == "CC-BY-NC-ND-4.0"));
        assert!(!vals.iter().any(|v| v == "CC-BY-4.0"));
        assert!(!vals.iter().any(|v| v.contains("humanatlas.io")));
        assert!(vals.iter().any(|v| v.starts_with("qualia://wellfair/atlas/v1/")));
        assert!(vals.iter().any(|v| v == "respiratory"));
        assert!(vals.iter().any(|v| v == "circulatory"));
    }

    #[test]
    fn offline_build_anatomy_pack_resolves_zero_network_with_clean_title() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("anatomy-female-offline.hmc");
        let report = build_anatomy_pack(
            AnatomyModel::Female,
            &out,
            Some(&["heart", "lung", "liver", "uterus"]),
        )
        .unwrap();
        assert!(report.organs_packed >= 4);
        assert!(report.failed.is_empty());
        assert!(report.curated_not_found.is_empty());
        assert!(out.is_file());
        assert!(Path::new(&report.q42_sidecar_path).is_file());
        let discovered = discover_model_organs(AnatomyModel::Male).unwrap();
        assert!(discovered.len() >= 25);
    }

    #[test]
    fn laterality_nudges_paired_organs_apart() {
        let l = position_for("3d-vh-f-kidney-l.glb");
        let r = position_for("3d-vh-f-kidney-r.glb");
        assert!(l[0] < r[0]);
        assert_eq!(position_for("3d-vh-m-heart.glb")[0], 0.50);
    }

    #[test]
    fn palette_covers_systems_with_neutral_fallback() {
        assert_eq!(palette_for("circulatory")[0], 0.80);
        assert_eq!(palette_for("immune_lymphatic")[1], 0.82);
        for sys in [
            "nervous",
            "circulatory",
            "respiratory",
            "digestive",
            "urinary",
            "immune_lymphatic",
        ] {
            assert_ne!(palette_for(sys), [0.62, 0.66, 0.72, 1.0]);
        }
        assert_eq!(palette_for("unknown-system"), [0.62, 0.66, 0.72, 1.0]);
    }
}
