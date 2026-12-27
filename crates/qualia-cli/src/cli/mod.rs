// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

mod app;
mod containers_q42_hmc;
mod evaluate;
mod governance_and_shacl;
mod inference_policy;
mod llm;
mod qpu;
mod science;
mod solid;
mod solve;
mod system_and_extensions;
mod webizen;

pub use app::AppAction;
pub use containers_q42_hmc::*;
pub use evaluate::EvaluateModality;
pub use governance_and_shacl::*;
pub use inference_policy::InferencePolicyAction;
pub use llm::LlmAction;
pub use qpu::QpuAction;
pub use science::{
    BioAction, ChemAction, ClinicalAction, EconomicsAction, GeoAction, GeometricAction,
    ScienceAction, ThermoAction,
};
pub use solid::SolidAction;
pub use solve::{
    LinalgAction, OdeAction, OptimizeAction, QuantumSolveAction, SolveAction, SymbolicSolveAction,
};
pub use system_and_extensions::*;
pub use webizen::WebizenAction;

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::{daemon, mcp, mesh, service, shader};

/// Qualia-DB Command Line Interface
///
/// Edge-native, zero-allocation semantic graph and neuro-symbolic engine.
#[derive(Parser, Debug)]
#[command(name = "qualia-cli", version = env!("CARGO_PKG_VERSION"), author = "Qualia-DB")]
#[command(about = "Manage, query, and evaluate Qualia-DB vaults and models", long_about = None)]
pub struct Cli {
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    #[arg(long, global = true)]
    pub enable_qpu: bool,

    #[command(subcommand)]
    pub command: Commands,
}

/// How `import` reports work-in-progress (CLI humans vs UI parsers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum ImportProgressFormat {
    #[default]
    Text,
    Json,
    None,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Explicit native Sentinel policy and actor setup for an operator-selected profile.
    InferencePolicy {
        #[arg(long)]
        profile: PathBuf,
        #[command(subcommand)]
        action: InferencePolicyAction,
    },
    /// Manage, install, inspect, and uninstall QApp application packages (.qpkg)
    App {
        #[command(subcommand)]
        action: AppAction,
    },
    Extension {
        #[command(subcommand)]
        action: ExtensionAction,
    },
    Evaluate {
        #[command(subcommand)]
        modality: EvaluateModality,
    },
    Governance {
        #[command(subcommand)]
        action: GovernanceAction,
    },
    Compile {
        #[command(subcommand)]
        action: CompileAction,
    },
    /// Compile and seal an ontological entity bundle (.hmc) in Reverse-LOD order with CBOR-LD manifest
    EntityCompile(EntityCompileArgs),
    /// Legacy alias for EntityCompile
    TwinCompile(TwinCompileArgs),
    /// Verify and validate an ontological entity (.10d or .hmc bundle)
    EntityVerify(EntityVerifyArgs),
    /// Legacy alias for EntityVerify
    TwinVerify(TwinVerifyArgs),
    Llm {
        #[command(subcommand)]
        action: LlmAction,
    },
    Shader {
        #[command(subcommand)]
        action: shader::ShaderAction,
    },
    MeshProbe {
        #[command(subcommand)]
        action: mesh::MeshAction,
    },
    Capabilities {
        #[arg(long, help = "List all registered capabilities")]
        list: bool,
    },
    Shacl {
        #[command(subcommand)]
        action: ShaclAction,
    },
    Vault {
        #[arg(long, help = "Initialize the memory-mapped storage vault")]
        init: bool,
    },
    Migrate {
        #[command(subcommand)]
        action: MigrateAction,
    },
    Mem {
        #[arg(long, help = "Triggers the Block Inspector to read hex layouts")]
        inspect: bool,
    },
    Inspect {
        file_path: PathBuf,
    },
    Q42 {
        #[command(subcommand)]
        action: Q42Action,
    },
    /// Transparent hyper-media container (`.hmc` / QBDL) inspect and verify.
    Hmc {
        #[command(subcommand)]
        action: HmcAction,
    },
    /// [Disabled stub] Legacy mocked SuperBlock dump — fails closed instead of writing fabricated quins.
    Dump {
        out_path: PathBuf,
    },
    Daemon {
        #[command(subcommand)]
        action: Option<daemon::DaemonAction>,
        #[command(flatten)]
        opts: daemon::DaemonOpts,
    },
    Mcp {
        #[command(subcommand)]
        action: mcp::McpAction,
    },
    Service {
        #[command(subcommand)]
        action: service::ServiceAction,
    },
    Webizen {
        #[command(subcommand)]
        action: WebizenAction,
    },
    ExportSolid {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    Solid {
        #[command(subcommand)]
        action: SolidAction,
    },
    #[command(name = "benchmark-action")]
    Benchmark {
        #[command(subcommand)]
        action: BenchmarkAction,
    },
    #[command(name = "benchmark", alias = "bench")]
    Bench {
        #[arg(long, default_value = "full")]
        suite: String,
    },
    VerifyIntegrity {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        dataset: PathBuf,
    },
    /// Prove exact encoded RDF/Q42 set equivalence using bounded external sorting.
    VerifyGraph {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        dataset: PathBuf,
        /// Maximum RAM for each fixed-width sort buffer.
        #[arg(long, default_value_t = 32)]
        memory_mib: u64,
        /// Maximum live temporary-run space. The check fails closed at this limit.
        #[arg(long, default_value_t = 24)]
        temp_gib: u64,
        /// `import` (default) = Rio + q_hash matching `qualia-cli import`.
        /// `legacy-semantic` = whitespace/`hash_token` path (old ingest semantic).
        #[arg(long, default_value = "import")]
        encoder: String,
        /// Comma-separated predicate IRIs to omit (identical filter for twin ingest).
        #[arg(long)]
        omit_predicates: Option<String>,
        /// Preset omit list: `comment-gloss`.
        #[arg(long)]
        omit_preset: Option<String>,
        /// Fail if blank nodes are present (require GroundGraphProven / future RDFC).
        /// Default: encoded-set match is enough for exit 0; blanks emit a warning.
        #[arg(long, alias = "strict-rdfc")]
        require_isomorphism: bool,
    },
    Import {
        /// RDF source path (omit with `--url` + `--job-dir`).
        input: Option<PathBuf>,
        /// Destination `.q42` path.
        output: Option<PathBuf>,
        #[arg(long)]
        strip_literals: bool,
        /// Publish an embedded-manifest root plus child Q42 segments capped at this size.
        #[arg(long)]
        segment_mib: Option<u64>,
        /// Progress stream: human text (default), JSON lines for UIs, or silent.
        #[arg(long, value_enum, default_value_t = ImportProgressFormat::Text)]
        progress: ImportProgressFormat,
        /// Stream RDF from this URL (gzip/zstd decoded in-flight). No second copy of the source.
        #[arg(long)]
        url: Option<String>,
        /// Durable job directory (checkpoint + runs). Survives a crash; use `ingest-job continue`.
        #[arg(long)]
        job_dir: Option<PathBuf>,
        /// Resume `--job-dir` instead of starting over.
        #[arg(long)]
        resume: bool,
        /// Comma-separated predicate IRIs to drop before hashing.
        #[arg(long)]
        omit_predicates: Option<String>,
        /// Preset omit list: `comment-gloss`.
        #[arg(long)]
        omit_preset: Option<String>,
    },
    /// Review, compare, continue, or append ingest jobs (including incomplete ones).
    IngestJob {
        #[command(subcommand)]
        action: IngestJobAction,
    },
    Ingest {
        #[command(subcommand)]
        format: IngestFormat,
    },
    Query {
        #[command(subcommand)]
        dialect: QueryDialect,
    },
    Compress {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    Resources {
        subcommand: String,
        arg: Option<String>,
    },
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    Qpu {
        #[command(subcommand)]
        action: QpuAction,
    },
    Solve {
        #[command(subcommand)]
        action: SolveAction,
    },
    Science {
        #[command(subcommand)]
        action: ScienceAction,
    },
    /// Verify an offline RFC 8949 §4.2 CBOR-LD AuditorAssurancePackage (`ML-DSA-65`) against pinned keys.
    VerifyAssurance {
        /// Path to the CBOR-LD assurance bundle file.
        bundle: PathBuf,
        /// Path to trusted steward ML-DSA-65 public key file (1,952 raw bytes or 3,904 hex chars).
        #[arg(long, required_unless_present = "trusted_steward_pk_hex", conflicts_with = "trusted_steward_pk_hex")]
        trusted_steward_pk: Option<PathBuf>,
        /// Hex-encoded trusted steward ML-DSA-65 public key (3,904 hex chars, optional 0x prefix).
        #[arg(long, required_unless_present = "trusted_steward_pk", conflicts_with = "trusted_steward_pk")]
        trusted_steward_pk_hex: Option<String>,
        /// Path to trusted fiduciary ML-DSA-65 public key file (1,952 raw bytes or 3,904 hex chars).
        #[arg(long, required_unless_present = "trusted_fiduciary_pk_hex", conflicts_with = "trusted_fiduciary_pk_hex")]
        trusted_fiduciary_pk: Option<PathBuf>,
        /// Hex-encoded trusted fiduciary ML-DSA-65 public key (3,904 hex chars, optional 0x prefix).
        #[arg(long, required_unless_present = "trusted_fiduciary_pk", conflicts_with = "trusted_fiduciary_pk")]
        trusted_fiduciary_pk_hex: Option<String>,
        /// Optional path to the `.hmc` v1.1 evidence bundle verified against `hmc_assurance_bundle_root`.
        #[arg(long)]
        hmc_bundle: Option<PathBuf>,
    },
    /// Compile and ML-DSA-65 sign a Turtle fiscal instrument into a 4 KiB-aligned `.q42` cartridge.
    CompileInstrument {
        /// Input Turtle (`.ttl`) fiscal instrument file.
        #[arg(long)]
        input: PathBuf,
        /// Output signed `.q42` instrument cartridge path.
        #[arg(long)]
        output: PathBuf,
        /// Path to real `.10d` v2 or `.hmc` v1.1 fiscal seal container bound into `fiscal_crest_digest`.
        #[arg(long)]
        fiscal_seal: PathBuf,
        /// Effective start epoch in Unix seconds.
        #[arg(long)]
        effective_from: u64,
        /// Effective end epoch in Unix seconds.
        #[arg(long)]
        effective_to: u64,
        /// Environment variable name holding a 32-byte hex-encoded ML-DSA-65 fiduciary seed (repeatable, 1..=4 total).
        #[arg(long = "seed-hex-env")]
        seed_hex_env: Vec<String>,
        /// Path to a file holding a 32-byte raw or 64-hex-char ML-DSA-65 fiduciary seed (repeatable, 1..=4 total).
        #[arg(long = "seed-file")]
        seed_file: Vec<PathBuf>,
    },
    /// Score a VibeScript/Turtle rollout deterministically in basis points (0..=10,000).
    ScoreRollout {
        /// Read a JSON request envelope (`synth-p64-forge` or explicit rule envelope) from stdin.
        #[arg(long, conflicts_with_all = ["trunk_rules", "domain_rules", "input"])]
        stdin_json: bool,
        /// Path to trunk rule set file (`.n3`, `.ttl`, `.q42`, JSON, or key=value text).
        #[arg(long, required_unless_present = "stdin_json")]
        trunk_rules: Option<PathBuf>,
        /// Path to domain rule set file (`.n3`, `.ttl`, `.q42`, JSON, or key=value text).
        #[arg(long, required_unless_present = "stdin_json")]
        domain_rules: Option<PathBuf>,
        /// Path to rollout input file (JSON envelope or raw `.vibe`/Turtle text).
        #[arg(long, required_unless_present = "stdin_json")]
        input: Option<PathBuf>,
    },
    /// Pack raw weights into a signed v5 `.p64` cartridge (`224B` header + `3,309B` ML-DSA-65 sig + weights).
    PackP64 {
        /// Input raw model weights file.
        #[arg(long)]
        input: PathBuf,
        /// Output signed `.p64` cartridge path.
        #[arg(long)]
        output: PathBuf,
        /// Explicit canonical cartridge URI (`qualia://`, `q42://`, or `hmc://`).
        #[arg(long)]
        cartridge_uri: String,
        /// Explicit active parameter tier (`1..=4`).
        #[arg(long)]
        param_tier: u8,
        /// Comma-separated monotonic Matryoshka LoD byte offsets: `L3,L2,L1,L0`.
        #[arg(long)]
        matryoshka_lods: String,
        /// Target host architecture (`qwen4`, `gemma4`, `qwen3.5`, `qualia-micro-p64`, or id `1..=4`).
        #[arg(long)]
        host_arch: String,
        /// Execution modality (`host-lora-stack`, `standalone-ontology`, `behavioural-micro-model`, or id `1..=3`).
        #[arg(long)]
        modality: String,
        /// Optional 32-byte hex host backbone SHA-256 digest (required for `host-lora-stack`).
        #[arg(long)]
        host_sha256_hex: Option<String>,
        /// Required 32-byte hex knowledge `.q42` SHA-256 digest.
        #[arg(long)]
        knowledge_q42_sha256_hex: String,
        /// Required 32-byte hex rules `.q42` SHA-256 digest.
        #[arg(long)]
        rules_q42_sha256_hex: String,
        /// Required positive forge energy expenditure in milliwatt-hours (`> 0`).
        #[arg(long)]
        forge_energy_mwh: u64,
        /// Env var name holding a 32-byte hex-encoded ML-DSA-65 seed; uses OS entropy if omitted with `--seed-file`.
        #[arg(long = "seed-hex-env", conflicts_with = "seed_file")]
        seed_hex_env: Option<String>,
        /// Path to file holding a 32-byte raw or 64-hex-char ML-DSA-65 seed.
        #[arg(long = "seed-file", conflicts_with = "seed_hex_env")]
        seed_file: Option<PathBuf>,
    },
}
