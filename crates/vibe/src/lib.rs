//! VibeScript (`vibe-0.1`) — a language for humans and machines.
//!
//! Vibe is the scripting language (the JS replacement). Poet is the human
//! creative environment and CLI that *hosts* Vibe; other hosts may too.
//!
//! Copyright © 2026 Timothy Charles Holborn. All rights reserved.
//! No JIT. No raw Quin overlay literals.

pub const LANGUAGE_VERSION: &str = "vibe-0.1";

/// Current host ABI stamp (`Host::host_version`). `vibe-host-0.1` is the incorporation outcome, not an `ALL_BOUND` freeze.
pub const HOST_VERSION: &str = "vibe-host-0.1";

mod accel;
mod ast;
mod ast_query;
mod bind;
mod budget;
pub mod bytecode;
pub mod capability_schema;
pub mod catalog;
mod cbor_ast;
#[path = "check.rs"]
mod check;
mod degrade;
mod diagnose;
mod effects;
mod error;
mod eval;
mod grammar;
mod lex;
mod lexicon_pin;
mod parse;
mod span;
pub mod session;
mod types;
mod unicode_ident;
mod value;

pub mod animation;
pub mod ast_merge;
pub mod conditioning;
pub mod cosmic;
pub mod crypto;
pub mod dag;
pub mod decompiler;
pub mod deontic_interrupt;
pub mod extension_registry;
pub mod frame_morphism;
pub mod hid;
pub mod law_package;
pub mod locale;
pub mod metamodel;
pub mod module_system;
pub mod observer;
pub mod physics;
pub mod presentation;
pub mod pretty;
pub mod projectional;
pub mod puppeteer;
pub mod quantity;
pub mod reactive_cell;
pub mod reflection;
pub mod replay_clock;
pub mod sandbox;
pub mod sheaf;
pub mod spatial_styling;
pub mod stdlib_v2;
pub mod task_scheduler;
pub mod tick_policy;
pub mod topology_decl;
pub mod translate;
pub mod trivia;
pub mod vocab;
pub mod web_runtime;

pub use accel::{
    add_f64_slices, cell_batch_cap, detect_available_tier, CELL_BATCH_NATIVE, CELL_BATCH_WASM,
};
pub use ast::{
    Arg, ArmBody, BinOp, BindDecl, BindResolve, Block, CapSpec, CellDecl, CohortDecl, ColorLit,
    ConstDecl, DirectionDecl, DirectionModeAst, EffectClass, EnumDecl, EnumVariant, Expr,
    ExprKind, FieldDecl, FieldRepresentation, FieldSupport, FunctionDecl, HookDecl, ImportDecl,
    Item, LawDecl, Literal, LocaleDecl, MatchArm, MaterialDecl, ModalKind, ModuleDecl, NamedArg,
    Param, Pattern, PrefixDecl, PresentDecl, Program, Stmt, TypeExpr, UnOp, WindFieldDecl,
};
pub use ast_query::{
    builtin_policies, check_custom_policies, check_policies, function_has_budget, hook_has_budget,
    parse_query, run_policies, Policy, PolicyViolation, QueryPattern,
};
pub use bind::{AccelerationTier, Host, HostEnvironment, LocalHost};
pub use budget::{Budget, SENTINEL_BYTES};
pub use cbor_ast::{
    call_cbor_ld, compress_iri, decode, decode_value_cbor_ld, derive_provider_namespace, encode,
    encode_value_cbor_ld, expand_term, ingest_json_with_provider_ns, DecodeError,
    DEFAULT_CONTEXT_IRI, TAG_CBOR_LD_COMPRESSED, TAG_CBOR_LD_UNCOMPRESSED, TAG_VIBE_AST,
    TAG_VIBE_DISCLOSURE_DENIED, TAG_VIBE_DURATION, TAG_VIBE_INSTANT, TAG_VIBE_IRI,
    TAG_VIBE_QUANTITY, TAG_VIBE_QUIN_REF,
};
pub use check::{
    check_cell, check_program, check_program_all, check_program_with_vocab, CheckResult,
    MAX_DIAGNOSTICS,
};
pub use dag::{
    ControlUnit, DagEdge, DagError, DagNode, DagPipeline, ExecutionState, JudgeClaim, JudgeFrame,
    NodeEffect, NodeStatus, RouterStrategy, MAX_DAG_EDGES, MAX_DAG_NODES, MAX_JUDGE_CLAIMS,
    MAX_NODE_IO,
};
pub use degrade::{gpu_missing, llm_missing};
pub use deontic_interrupt::{
    AgentSandbox, DeonticInterrupt, InterruptType, LeaseError, Phase, PhaseLeaser,
    MAX_CAPS_PER_PHASE, MAX_PHASES, MAX_SANDBOX_AGENTS,
};
pub use diagnose::{
    diagnose, diagnose_nomenclature, diagnose_nomenclature_diagnostics, DiagnoseReport,
    NomenclatureWarning,
};
pub use error::{DiagCode, Diagnostic};
pub use eval::{populate_import_aliases, Engine, Env};
pub use grammar::{DIAGNOSTIC_SCHEMA_JSON, EBNF, GBNF, SOURCE_SCHEMA_JSON};
pub use lexicon_pin::{
    alias_migrate_report, alias_rows_suggested_fix, apply_upgrade_map, diagnose_lexicon_pin,
    living_rewritten_as_artifact, missing_pack_report, parse_alias_rows_json,
    parse_lexicon_pin_from_source, parse_pack_manifest_json, AliasRow, LexiconFraming, LexiconPin,
    PackManifest, EXAMPLE_PIN, HELD_OPEN_PACK, LEXICON_MANIFEST_ID,
};
pub use parse::{parse_cell, parse_program};
pub use topology_decl::{
    parse_geometry_blocks, parse_geometry_or_topology, BoundaryDecl, GeometryDecl,
    HarbouredGraphDecl, TopologyInvokeDescriptor,
};
pub use projectional::{
    apply_edit, apply_edits, make_binary, make_call, make_field, make_float, make_ident, make_int,
    make_law, make_material, make_member, make_string, project_program, Edit, ProjectOptions,
};
pub use reactive_cell::{ReactiveCell, ReactiveCellError, ReactiveCellGraph};
pub use reflection::{
    ReflectionConfig, ReflectionEngine, ReflectionLoop, ReflectionResult, StageResult,
};
pub use span::Span;
pub use unicode_ident::{
    could_be_unicode_ident_start, is_bidi_control, is_xid_continue, is_xid_start,
    validate_identifier, IdentifierPolicyError, MAX_IDENT_LEN,
};
pub use value::{
    CausalRelation, ConservationQuantity, ConservationResult, DisclosureBoundary,
    DisclosureDeniedInfo, Duration, EnumValue, FieldRef, Frame, Instant, LambdaValue, MaterialRef,
    Miscibility, Mixture, MixturePhase, Pose, Quantity, QuinRef, ReifiedQuad, SpeciesRef,
    TimeScale, Transform, Value, WorldLine,
};

/// Parse, check, and evaluate a Pure cell (`= expr`).
pub fn eval_cell<H: Host>(src: &str, host: &mut H, env: &mut Env) -> Result<Value, Diagnostic> {
    let expr = parse_cell(src)?;
    check_cell(&expr)?;
    let mut engine = Engine::new(host, Budget::default());
    engine.eval_expr(&expr, env)
}

/// Parse and check a module. Does not run hooks.
pub fn load_program(src: &str) -> Result<Program, Diagnostic> {
    let program = parse_program(src)?;
    check_program(&program)?;
    Ok(program)
}

/// Evaluate a named function from a checked program.
/// Import aliases from the program are populated into `env` before evaluation.
pub fn eval_function<H: Host>(
    program: &Program,
    name: &str,
    args: Vec<Value>,
    host: &mut H,
    env: &mut Env,
) -> Result<Value, Diagnostic> {
    populate_import_aliases(env, &program.imports)?;
    let mut engine = Engine::with_program(host, Budget::default(), program);
    engine.call_function(program, name, args, env)
}

/// Dispatch a hook event on a checked program.
///
/// `path` is the event path (e.g. `["pulse", "message"]` for `on pulse:message(…)`
/// or `["tick"]` for `on tick(…)`). `args` are bound to the hook's parameters
/// in declaration order. Returns `Ok(Value::Null)` if no matching hook exists.
pub fn dispatch_hook<H: Host>(
    program: &Program,
    path: &[String],
    args: Vec<Value>,
    host: &mut H,
    env: &mut Env,
) -> Result<Value, Diagnostic> {
    populate_import_aliases(env, &program.imports)?;
    let mut engine = Engine::with_program(host, Budget::default(), program);
    engine.call_hook(program, path, args, env)
}
