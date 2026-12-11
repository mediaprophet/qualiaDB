//! `query` category (reorg).

pub mod cbor_compiler;
pub mod geometry_asset_shacl;
pub mod graph_accel;
pub mod graph_index;
#[cfg(not(target_arch = "wasm32"))]
pub mod graph_proof;
#[cfg(test)]
mod graph_proof_tests;
pub mod indexing;
#[cfg(not(target_arch = "wasm32"))]
pub mod ingest;
#[cfg(not(target_arch = "wasm32"))]
pub mod ingest_formats;
#[cfg(not(target_arch = "wasm32"))]
pub mod ingest_job;
#[cfg(not(target_arch = "wasm32"))]
pub mod ingest_report;
#[cfg(not(target_arch = "wasm32"))]
pub mod ingest_resume;
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "wasm-webcivics",
    feature = "wasm-logic",
    feature = "wasm-scientific",
    feature = "wasm-full"
))]
pub mod ingestion;
#[cfg(not(target_arch = "wasm32"))]
pub mod integrity_omit;
pub mod lexicon;
pub mod mini_parser;
#[cfg(not(target_arch = "wasm32"))]
pub mod ontology_loader;
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "wasm-webcivics",
    feature = "wasm-logic",
    feature = "wasm-scientific",
    feature = "wasm-full"
))]
pub mod query_compiler;
pub mod query_engine;
pub mod rdf_star;
pub mod resolve;
pub mod resolver;
pub mod sdmx_cube;
#[cfg(any(
    not(target_arch = "wasm32"),
    feature = "wasm-ontology",
    feature = "wasm-webcivics",
    feature = "wasm-logic",
    feature = "wasm-scientific",
    feature = "wasm-full"
))]
pub mod shacl_compiler;
#[cfg(not(target_arch = "wasm32"))]
pub mod source_audit;
pub mod spawn_decay;
pub mod temporal_graph;
pub mod temporal_scrub;
pub mod visual_model_bridge;

pub use geometry_asset_shacl::{
    validate_holistic_twin_quins_zero_heap, GeometryShaclVerdict, GeometryShaclViolation,
};
pub use sdmx_cube::{
    civil_to_unix_secs, compile_observation_to_quins, compile_observation_v2_to_quins,
    filter_by_observer_standpoint, hash_edition_scoped_region, ingest_sdmx_csv_to_quins,
    parse_conf_status, parse_iso8601_time_period, parse_sdmx_csv_into, parse_sdmx_csv_v2_into,
    split_rfc4180_csv_line, ConfidentialityMark, ObserverStandpoint, ObserverViewMode,
    SdmxObservation, SdmxObservationV2, TemporalMatchQuality, OBS_KNOWLEDGE_HORIZON,
    PROV_GENERATED_AT_TIME, QB_CONF_STATUS, QB_DATASET, QB_OBSERVATION, QB_OBS_VALUE, QB_REF_AREA,
    QB_TIME_PERIOD, STAT_SPATIAL_EDITION, STAT_UNIT_MEASURE, STAT_VALID_FROM, STAT_VALID_TO,
};
