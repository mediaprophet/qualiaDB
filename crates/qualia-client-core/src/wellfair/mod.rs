pub mod accessibility_prefs;
pub mod anatomy_assets;
pub mod anatomy_body;
pub mod anatomy_dyad;
/// Producer for a curated `.hmc` anatomy asset pack (ships in the release /
/// web demo). Native-only (blocking network I/O against the HRA endpoints).
pub mod anatomy_pack;
pub mod anatomy_render;
pub mod anatomy_view;
pub mod api;
pub mod backup;
pub mod blob_store;
pub mod body_constitution;
/// The BodyParts3D anatomy ONTOLOGY emitter → `.q42` (OBO FMA IRIs + house aliases, is-a + part-of +
/// system + geometry). The addressable semantic backbone the `.10d` mesh library is cited by.
pub mod bodyparts3d_ontology;
/// Ingest BodyParts3D (FMA-keyed, CC-BY-SA) — the muscles/bones/glands/nerves that complete the body
/// CCF/HRA (viscera-only) cannot. Pure part-of→system mapping + a native fetch/pack producer.
pub mod bodyparts3d_resolver;
pub mod bookmarks;
pub mod ccf_resolver;
pub mod checkpoint_store;
pub mod cml_context;
pub mod companion_tests;
pub mod consent_store;
pub mod export_package;
pub mod fetal_stages;
pub mod graph_query;
pub mod graph_store;
pub mod host_state;
pub mod hypermedia_store;
pub mod import_samsung;
pub mod ingest_guardian;
pub mod journal;
pub mod legislation_ingest;
pub mod live_share;
pub mod med_reminders;
#[cfg(test)]
mod medication_flow;
pub mod perception_catalog;
pub mod personal_profile;
pub mod physiology_prefs;
pub mod policy;
pub mod qapp_catalog;
#[cfg(not(target_arch = "wasm32"))]
pub mod qapp_publish;
pub mod receipt;
pub mod sanctuary;
#[cfg(not(target_arch = "wasm32"))]
pub mod sanctuary_vault;
pub mod scorecard_prefs;
#[cfg(not(target_arch = "wasm32"))]
pub mod workshop_ingest;
// The v2 vault container is a native-only on-disk format (the desktop owns keys + the vault) and it
// persists the native-only audit DAG; gate it to non-wasm like `sanctuary_vault`.
pub mod snapshot;
pub mod sync_outbox;
pub mod sync_protocol;
pub mod sync_transport;
#[cfg(not(target_arch = "wasm32"))]
pub mod vault_container;
// The HTTP relay server is native-only (tiny_http).
#[cfg(not(target_arch = "wasm32"))]
pub mod sync_relay_server;
pub mod vault;

#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod journey_tests;

#[cfg(test)]
mod wellbeing_sanctuary_projection_tests;

#[cfg(test)]
mod live_share_consent_fail_closed_tests;

pub use host_state::{demo_host_snapshot, fixture_host_snapshot, WellfairHostSnapshot};
pub use import_samsung::{
    ingest_companion_health_bundle, parse_csv_named_content, SamsungFileReport, SamsungImportReport,
};
pub use snapshot::build_host_snapshot;
