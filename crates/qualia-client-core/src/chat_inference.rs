//! End-to-end Webizen-gated chat inference with retrieval, streaming, and provenance.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use qualia_core_db::{
    inference::conditioning::{select_prioritized_parts, RequestPart},
    llm_agent::{
        AgentError, AgentIntent, AgentOutput, AgentRuntime, LocalLlmAgent, WebizenVerdict,
    },
    modalities::logic::n3_compiler::N3OutputMode,
    orchestrator::{ModelLifecycle, OrchestrationResult},
    q_hash,
    wal::WriteAheadLog,
    NQuin,
};
use serde::{Deserialize, Serialize};

use crate::chat_retrieval::{GraphCitation, RetrievalBundle};
use crate::chat_session;
use crate::context_binding::{self, InferenceContextPacket};
use crate::ontology_router::OntologyRoutingDecision;

const OBJECT_HASH_MASK: u64 = 0x0FFF_FFFF_FFFF_FFFF;

/// Default output budget fed to the semantic-profile compiler when a profile
/// does not declare its own `budget.output_tokens`. The profile's declared
/// budget always wins; this only bounds the unconfigured case.
const CHAT_CONDITIONING_OUTPUT_TOKENS: u32 = 1024;

static INFERENCE_CANCEL: AtomicBool = AtomicBool::new(false);

/// One consumer GPU normally has one practical full-model decode lane. Named
/// local-agent turns acquire this cold-path lease before switching/using the
/// resident model, preventing competing loads and VRAM overcommit.
static LOCAL_AGENT_DECODE_LANE: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatInferenceResult {
    pub text: String,
    pub provenance_hashes: Vec<String>,
    pub citations: Vec<GraphCitation>,
    pub retrieval_triple_count: usize,
    pub tokens_generated: u32,
    pub inference_duration_ms: u64,
    pub committed: bool,
    pub block_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_agent_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_did: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_backend: Option<String>,
    /// Super-Quin fields when the neuro-symbolic sieve completes (6 × u64, zero JSON objects).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_quin: Option<[u64; 6]>,
    #[serde(default)]
    pub wal_committed: bool,
    #[serde(default)]
    pub sieve_token_count: u8,
    #[serde(default)]
    pub shield_alert: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axiom_bounds_label: Option<String>,
    /// Bilateral micro-commons mutation awaiting guardian co-signature.
    #[serde(default)]
    pub wal_suspended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspended_agreement_id: Option<u64>,
    /// Prompt Precision receipt: which profile/plan drove this turn and how
    /// the prepared request was lowered for the route that served it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditioning: Option<crate::conditioning::PreparedRouteReceipt>,
}

impl Default for ChatInferenceResult {
    fn default() -> Self {
        Self {
            text: String::new(),
            provenance_hashes: Vec::new(),
            citations: Vec::new(),
            retrieval_triple_count: 0,
            tokens_generated: 0,
            inference_duration_ms: 0,
            committed: false,
            block_reason: None,
            sub_agent_of: None,
            agent_did: None,
            model_id: None,
            agent_backend: None,
            semantic_quin: None,
            wal_committed: false,
            sieve_token_count: 0,
            shield_alert: false,
            axiom_bounds_label: None,
            wal_suspended: false,
            suspended_agreement_id: None,
            conditioning: None,
        }
    }
}

/// Requests inference cancellation.
pub fn request_cancel_inference() {
    INFERENCE_CANCEL.store(true, Ordering::SeqCst);
}

/// Clears the cancellation flag.
pub fn clear_cancel_inference() {
    INFERENCE_CANCEL.store(false, Ordering::SeqCst);
}

/// `true` when inference-cancelled.
pub fn is_inference_cancelled() -> bool {
    INFERENCE_CANCEL.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, Default)]
pub struct ChatInferenceOptions {
    pub reply_to_fragment_id: Option<String>,
    /// Override session environment: route through sieve + orchestrator WAL path.
    pub graph_mutation: bool,
    /// Pointed ontology profile of the named agent serving this turn.  The
    /// profile narrows relevance routing; it does not grant access itself.
    pub semantic_profile: Option<crate::agent_registry::AgentSemanticProfile>,
    /// Optional per-agent ontology/data-source boundary. An empty list keeps
    /// the session's existing scope; a populated list can only narrow it.
    pub allowed_ontology_ids: Vec<String>,
}

/// Runs chat inference with options.
pub fn run_chat_inference_with_options(
    session_id: &str,
    prompt: &str,
    on_token: Option<Arc<dyn Fn(String) + Send + Sync>>,
) -> ChatInferenceResult {
    run_chat_inference_full(
        session_id,
        prompt,
        on_token,
        ChatInferenceOptions::default(),
    )
}

/// Run a local turn using a named roster agent.  A pinned model is activated on
/// demand before inference; the lifecycle implementation owns any resident
/// mapping replacement.  This is a cold control-path operation and never runs
/// inside the decode/evaluator hot path.
pub fn run_chat_inference_for_agent(
    session_id: &str,
    prompt: &str,
    agent_slug: Option<&str>,
    on_token: Option<Arc<dyn Fn(String) + Send + Sync>>,
) -> ChatInferenceResult {
    let Some(slug) = agent_slug.filter(|slug| !slug.trim().is_empty()) else {
        return run_chat_inference_with_options(session_id, prompt, on_token);
    };
    let started = std::time::Instant::now();
    let lane = LOCAL_AGENT_DECODE_LANE.get_or_init(|| Mutex::new(()));
    let _lease = lane.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(state) = crate::state::APP_STATE.get() else {
        return empty_result(started, "Application not initialized", None);
    };
    let storage = match state.config.lock() {
        Ok(config) => config.storage_path.clone(),
        Err(error) => return empty_result(started, &error.to_string(), None),
    };
    let Some(agent) = crate::agent_registry::get_agent(Path::new(&storage), slug) else {
        return empty_result(started, &format!("Unknown agent @{slug}"), None);
    };
    if !agent.enabled {
        return empty_result(started, &format!("Agent @{} is disabled", agent.slug), None);
    }
    let model_id = match &agent.backend {
        crate::agent_registry::AgentBackendSpec::LocalEngine { model_id } => model_id.clone(),
        crate::agent_registry::AgentBackendSpec::RemoteMcp { .. } => {
            return empty_result(
                started,
                "Remote agent must be dispatched through its MCP provider",
                None,
            );
        }
    };
    if let Err(error) =
        crate::chat_agents::bind_local_roster_agent(Path::new(&storage), session_id, &agent)
    {
        return empty_result(started, &format!("Could not bind agent: {error}"), None);
    }
    if let Some(model_id) = model_id {
        let active_record = crate::api::load_active_model_record_from_disk();
        let already_active = active_record
            .as_ref()
            .is_some_and(|active| active.model_id == model_id);
        if !already_active {
            // Local agents share a consumer device's bounded decode lane.  A
            // model switch is explicit: scrub the old resident mapping before
            // asking the lifecycle to map and activate the selected agent's
            // model.  Agent definitions and queued-job records remain intact.
            if let Some(active) = active_record {
                crate::model_lifecycle::unload_active_model(Some(active.profile_id));
            }
            if let Err(error) =
                crate::model_lifecycle::activate_model_for_id(&model_id, Path::new(&storage))
            {
                return empty_result(
                    started,
                    &format!("Could not load @{slug}'s model `{model_id}`: {error}"),
                    None,
                );
            }
        }
    }
    run_chat_inference_full(
        session_id,
        prompt,
        on_token,
        ChatInferenceOptions {
            semantic_profile: Some(agent.semantic_profile),
            allowed_ontology_ids: agent.data_policy.allowed_ontology_ids,
            ..ChatInferenceOptions::default()
        },
    )
}

/// Runs full chat inference.
pub fn run_chat_inference_full(
    session_id: &str,
    prompt: &str,
    on_token: Option<Arc<dyn Fn(String) + Send + Sync>>,
    options: ChatInferenceOptions,
) -> ChatInferenceResult {
    clear_cancel_inference();
    // Interactive chat uses the sampling chain (temperature / top-p / repeat-penalty) instead of
    // greedy argmax, which collapses instruct models into repetition / degenerate loops. Benchmarks
    // keep the unconfigured greedy default. See qualia_core_db::sampler::SamplerConfig::chat_default.
    qualia_core_db::llm_bench::set_sampler_config(Some(
        qualia_core_db::sampler::SamplerConfig::chat_default(),
    ));
    let started = std::time::Instant::now();

    let state = match crate::state::APP_STATE.get() {
        Some(s) => s,
        None => {
            return empty_result(started, "Application not initialized", None);
        }
    };

    let storage = state.config.lock().unwrap().storage_path.clone();
    let catalog = crate::api::load_workspace_catalog();
    let ib_settings = crate::inference_backend::load_inference_backend_settings();
    let use_ollama = matches!(
        ib_settings.backend,
        crate::chat_agents::AgentBackendKind::Ollama
    );

    // Native GGUF path requires an active model; optional Ollama harness does not.
    if !use_ollama && crate::model_lifecycle::get_model_lifecycle_state() != ModelLifecycle::Active
    {
        return empty_result(
            started,
            "No active model — download and activate a model in LLM Hub, or switch Inference Backend to Ollama in Settings.",
            None,
        );
    }

    let env = match context_binding::refresh_session_environment(
        Path::new(&storage),
        &catalog,
        session_id,
    ) {
        Ok(e) => e,
        Err(e) => return empty_result(started, &e.to_string(), None),
    };

    let bounds_label = env.axiom_bounds.label();
    let empty = |reason: &str| empty_result(started, reason, Some(&bounds_label));

    if let Err(reason) = validate_axiom_preflight(prompt, &env.axiom_bounds) {
        return empty_result(started, &reason, Some(&bounds_label));
    }

    let profile = crate::user_profile::load_profile();
    let mut agent_cfg =
        match crate::chat_agents::load_local_agent_config(Path::new(&storage), session_id) {
            Ok(c) => c,
            Err(e) => return empty(&e),
        };
    // Session agent backend tracks the global preference for this turn.
    agent_cfg.backend = ib_settings.backend;
    if use_ollama {
        agent_cfg.model_id = Some(ib_settings.ollama_model.clone());
    }

    let focus_terms = options
        .semantic_profile
        .as_ref()
        .map(crate::agent_registry::AgentSemanticProfile::focus_terms)
        .unwrap_or_default();
    let routing = crate::ontology_router::route_prompt_with_focus_and_allowlist(
        &env,
        prompt,
        &focus_terms,
        &options.allowed_ontology_ids,
    );
    let retrieval = crate::chat_retrieval::retrieve_graph_context(
        Path::new(&storage),
        &env,
        prompt,
        &routing.ontology_ids,
    );

    let mut packet = match build_augmented_packet(
        Path::new(&storage),
        session_id,
        &env,
        prompt,
        &retrieval,
        &catalog,
        &routing,
        options.semantic_profile.as_ref(),
        options.reply_to_fragment_id.as_deref(),
    ) {
        Ok(p) => p,
        Err(e) => return empty(&e.to_string()),
    };

    let graph_mutation = options.graph_mutation || env.graph_mutation;

    // Prompt Precision: the persisted active profile is compiled once per turn
    // into the shared prepared semantic request; each route below lowers the
    // same plan (Ollama `system` role, native/orchestrated envelope prepend).
    // A declared profile that fails to compile fails closed — enforced
    // requirements are never silently dropped.
    let prepared = match crate::conditioning::prepare_active_semantic_request(
        Path::new(&storage),
        prompt,
        &profile.public_did,
        &packet.graph_context_json,
        CHAT_CONDITIONING_OUTPUT_TOKENS,
    ) {
        Ok(p) => p,
        Err(error) => {
            return empty(&format!(
                "Conditioning profile rejected this request: {error}"
            ))
        }
    };

    // Precision contracts are cold-path model configuration. They apply only
    // to the direct native chat decode path, where both input and output caps
    // can be enforced. Graph-mutation turns use the orchestrator-owned decode
    // path and therefore remain unchanged until it accepts a DecodeControl.
    let active_precision = if graph_mutation || use_ollama {
        None
    } else {
        let Some(active) = crate::api::load_active_model_record_from_disk() else {
            return empty("No active model record — activate in LLM Hub.");
        };
        match crate::conditioning::apply_active_model_precision(
            &active.model_id,
            &mut packet.augmented_prompt,
            prompt,
        ) {
            Ok(precision) => precision,
            Err(error) => {
                return empty(&format!(
                    "Conditioning contract rejected chat input: {error}"
                ))
            }
        }
    };

    // ── Optional Ollama harness (retrieval + ontology routing + governance gates still Qualia) ──
    if use_ollama {
        if graph_mutation {
            return empty(
                "Graph-mutation turns require the native orchestrated inference path, not the optional Ollama harness.",
            );
        }
        return run_ollama_chat_turn(
            session_id,
            &agent_cfg,
            &packet,
            &retrieval,
            &ib_settings,
            &profile.public_did,
            prepared.as_ref(),
            on_token,
            started,
            Path::new(&storage),
            empty,
        );
    }

    // The compiled envelope is prepended after contract lowering so the model
    // precision byte cap cannot truncate declared enforced requirements; the
    // envelope itself is already bounded by the profile's own max_bytes.
    if let Some(request) = &prepared {
        packet.augmented_prompt = format!("{}\n\n{}", request.text, packet.augmented_prompt);
    }

    let active = match crate::api::load_active_model_record_from_disk() {
        Some(r) => r,
        None => return empty("No active model record — activate in LLM Hub."),
    };

    let agent = LocalLlmAgent::with_local_backend(
        agent_cfg.sub_agent_did.clone(),
        qualia_core_db::llm_agent::AgentBackend::Local {
            model_path: packet.model_path.clone(),
            context_window: active.context_window,
            quantization: active.quantization.clone(),
            vision_projector_path: active.mmproj_path.clone(),
            modality: active.modality.clone(),
            architecture: active.architecture.clone(),
        },
    );

    if let Some(lex_path) = resolve_sieve_lex_path(
        Path::new(&storage),
        &env,
        &packet.model_path,
        &routing.ontology_ids,
    ) {
        agent.configure_sieve_lex(lex_path);
    }
    if let Err(err) =
        crate::model_lifecycle::task_orchestrator().load_model(&agent, active.profile_id)
    {
        return empty(&format!("Model unavailable: {err}"));
    }
    crate::model_lifecycle::record_llm_memory_sample(
        agent
            .memory_used_bytes
            .load(std::sync::atomic::Ordering::Relaxed),
    );

    let frame_hash = q_hash(&format!("purpose:ChatSession:{session_id}"));
    let (intent_predicate, mcp_intent_frame_hash, output_mode) = if graph_mutation {
        (frame_hash, frame_hash, N3OutputMode::GraphMutation)
    } else {
        (
            q_hash("llm:ReadGraph"),
            q_hash("purpose:General"),
            N3OutputMode::FreeText,
        )
    };

    let intent = AgentIntent {
        intent_predicate,
        requested_graph_scope: packet.graph_scope_hashes.clone(),
        context_namespaces: packet.context_namespaces.clone(),
        requires_network: false,
        ilp_offer_micro_cents: 0,
        principal_did_hash: q_hash(&profile.public_did),
        mcp_intent_frame_hash,
        output_mode,
        clearance_ceiling: 0,
        max_sentinel_depth: 32,
        active_profile: packet.active_profile.clone(),
    };

    if is_inference_cancelled() {
        return empty("Generation cancelled");
    }

    #[cfg(not(target_arch = "wasm32"))]
    if let Err(reason) = crate::inference_policy::bind_turn(session_id, &agent) {
        return empty(&format!("Inference authority unavailable: {reason}"));
    }

    if graph_mutation {
        return run_orchestrated_inference(
            session_id,
            &agent,
            &agent_cfg,
            &packet,
            &retrieval,
            intent,
            prepared.as_ref(),
            started,
            Path::new(&storage),
            empty,
        );
    }

    match agent.validate_intent(&intent) {
        WebizenVerdict::Deny { reason, .. } => return empty(reason),
        WebizenVerdict::DenyWithExplanation { explanation, .. } => return empty(&explanation),
        WebizenVerdict::RequireReconfirmation { reason } => return empty(&reason),
        _ => {}
    }

    // The active precision contract's output cap wins when present; otherwise
    // the semantic profile's own output budget is enforced on native decode.
    let decode_output_budget = active_precision
        .as_ref()
        .map(|precision| precision.output_budget_tokens)
        .or_else(|| prepared.as_ref().map(|request| request.token_budget));

    let t0 = std::time::Instant::now();
    let output = if let Some(cb) = on_token {
        let (text, mut prov, tokens, semantic_quin) = if let Some(budget) = decode_output_budget {
            let control = qualia_core_db::llm_agent::DecodeControl::default();
            control.set_token_budget(budget);
            if let Some(thinking) = active_precision
                .as_ref()
                .and_then(|p| p.thinking_budget_tokens)
            {
                control.set_thinking_token_budget(thinking);
            }
            agent.infer_local_model_controlled(
                &packet.augmented_prompt,
                &packet.graph_context_json,
                control,
                Some(move |delta: String| {
                    if !is_inference_cancelled() {
                        cb(delta);
                    }
                }),
            )
        } else {
            agent.infer_local_model_streaming(
                &packet.augmented_prompt,
                &packet.graph_context_json,
                Some(move |delta: String| {
                    if !is_inference_cancelled() {
                        cb(delta);
                    }
                }),
            )
        };
        prov.extend(retrieval.provenance_hashes.iter().copied());
        prov.sort_unstable();
        prov.dedup();
        AgentOutput {
            text,
            semantic_quin,
            provenance_quins: prov,
            tokens_generated: tokens,
            inference_duration_ms: t0.elapsed().as_millis() as u64,
            peak_memory_bytes: 0,
        }
    } else {
        match if let Some(budget) = decode_output_budget {
            let control = qualia_core_db::llm_agent::DecodeControl::default();
            control.set_token_budget(budget);
            if let Some(thinking) = active_precision
                .as_ref()
                .and_then(|p| p.thinking_budget_tokens)
            {
                control.set_thinking_token_budget(thinking);
            }
            let (text, provenance_quins, tokens_generated, semantic_quin) = agent
                .infer_local_model_controlled(
                    &packet.augmented_prompt,
                    &packet.graph_context_json,
                    control,
                    None::<fn(String)>,
                );
            Ok(AgentOutput {
                text,
                semantic_quin,
                provenance_quins,
                tokens_generated,
                inference_duration_ms: t0.elapsed().as_millis() as u64,
                peak_memory_bytes: 0,
            })
        } else {
            agent.infer(&packet.augmented_prompt, &packet.graph_context_json)
        } {
            Ok(mut o) => {
                o.provenance_quins
                    .extend(retrieval.provenance_hashes.iter().copied());
                o.provenance_quins.sort_unstable();
                o.provenance_quins.dedup();
                o
            }
            Err(AgentError::WebizenDenied { reason, .. }) => return empty(&reason),
            Err(AgentError::SieveMisaligned) => {
                return empty(
                    "Shield — sieve misaligned: model output did not match graph grammar.",
                );
            }
            Err(e) => return empty(&format!("{e:?}")),
        }
    };

    if is_inference_cancelled() {
        return cancelled_result(&output, &retrieval, started);
    }

    match agent.validate_output(&output) {
        WebizenVerdict::Deny { reason, .. } => {
            return blocked_result(&output, &retrieval, started, reason.to_string());
        }
        WebizenVerdict::DenyWithExplanation { explanation, .. } => {
            return blocked_result(&output, &retrieval, started, explanation);
        }
        _ => {}
    }

    let _ = persist_citations(session_id, Path::new(&storage), &output, &retrieval);

    crate::model_lifecycle::record_llm_memory_sample(
        agent
            .memory_used_bytes
            .load(std::sync::atomic::Ordering::Relaxed),
    );
    let mut result = finalize_success_result(
        output, &retrieval, started, &agent_cfg, false, 0, false, None,
    );
    result.conditioning = prepared
        .as_ref()
        .map(|request| request.receipt("native", "envelope", false, None));
    result
}

/// Chat turn via optional Ollama HTTP harness.
///
/// Qualia still owns retrieval, ontology routing, axiom preflight, and
/// citation provenance. Generation is delegated to Ollama so ETL/chat work
/// can proceed while native GGUF inference is unavailable.
fn run_ollama_chat_turn(
    session_id: &str,
    agent_cfg: &crate::chat_agents::ParticipantAgentConfig,
    packet: &InferenceContextPacket,
    retrieval: &RetrievalBundle,
    settings: &crate::inference_backend::InferenceBackendSettings,
    principal_did: &str,
    prepared: Option<&crate::conditioning::PreparedSemanticRequest>,
    on_token: Option<Arc<dyn Fn(String) + Send + Sync>>,
    started: std::time::Instant,
    storage: &Path,
    empty: impl Fn(&str) -> ChatInferenceResult,
) -> ChatInferenceResult {
    if is_inference_cancelled() {
        return empty("Generation cancelled");
    }

    // Governance pre-flight: optional Ollama turns MUST pass the same intent gate as native turns.
    let gate_agent = LocalLlmAgent::new(agent_cfg.sub_agent_did.clone(), "");
    let intent = AgentIntent {
        intent_predicate: q_hash("llm:ReadGraph"),
        requested_graph_scope: packet.graph_scope_hashes.clone(),
        context_namespaces: packet.context_namespaces.clone(),
        requires_network: false,
        ilp_offer_micro_cents: 0,
        principal_did_hash: q_hash(principal_did),
        mcp_intent_frame_hash: q_hash("purpose:General"),
        output_mode: N3OutputMode::FreeText,
        clearance_ceiling: 0,
        max_sentinel_depth: 32,
        active_profile: packet.active_profile.clone(),
    };
    match gate_agent.validate_intent(&intent) {
        WebizenVerdict::Deny { reason, .. } => return empty(reason),
        WebizenVerdict::DenyWithExplanation { explanation, .. } => return empty(&explanation),
        WebizenVerdict::RequireReconfirmation { reason } => return empty(&reason),
        _ => {}
    }

    let harness = crate::ollama_harness::OllamaHarness::from_settings(settings);
    const BASE_SYSTEM: &str = "You are a Webizen/Qualia assistant. Ground answers in the provided graph context when present. Prefer precise, citation-aware replies. Do not invent legal or medical facts.";
    // Ollama natively supports a system role: the prepared semantic request
    // travels there unflattened, and the profile's output budget is carried
    // as `num_predict`.
    let system_owned;
    let system = match prepared {
        Some(request) => {
            system_owned = format!("{BASE_SYSTEM}\n\n{}", request.text);
            system_owned.as_str()
        }
        None => BASE_SYSTEM,
    };
    let user = packet.augmented_prompt.as_str();

    let generation = match harness.generate_with_options(
        system,
        user,
        prepared.map(|request| request.token_budget),
    ) {
        Ok(g) => g,
        Err(e) => {
            return empty(&format!(
                "Ollama harness failed ({url}): {e}. Check Settings → Ollama (base URL, model, daemon running).",
                url = harness.base_url
            ));
        }
    };

    if is_inference_cancelled() {
        return empty("Generation cancelled");
    }

    // Surface full completion once (streaming wire-up for Ollama is a follow-up).
    if let Some(cb) = on_token.as_ref() {
        if !generation.text.is_empty() {
            cb(generation.text.clone());
        }
    }

    let mut provenance = retrieval.provenance_hashes.clone();
    provenance.sort_unstable();
    provenance.dedup();

    let tokens = generation.eval_count.unwrap_or(0);
    let output = AgentOutput {
        text: generation.text,
        semantic_quin: None,
        provenance_quins: provenance,
        tokens_generated: tokens,
        inference_duration_ms: started.elapsed().as_millis() as u64,
        peak_memory_bytes: 0,
    };

    if output.text.trim().is_empty() {
        return empty("Ollama returned an empty completion");
    }

    // Provenance from retrieval is required for grounded turns when graph context exists.
    if !retrieval.citations.is_empty() && output.provenance_quins.is_empty() {
        return empty("Ollama turn produced no provenance hashes from graph retrieval");
    }

    // Governance post-flight: optional Ollama output MUST pass the same output gate as native turns.
    match gate_agent.validate_output(&output) {
        WebizenVerdict::Deny { reason, .. } => {
            return blocked_result(&output, retrieval, started, reason.to_string());
        }
        WebizenVerdict::DenyWithExplanation { explanation, .. } => {
            return blocked_result(&output, retrieval, started, explanation);
        }
        _ => {}
    }

    let _ = persist_citations(session_id, storage, &output, retrieval);
    let mut result =
        finalize_success_result(output, retrieval, started, agent_cfg, false, 0, false, None);
    result.model_id = Some(generation.model);
    result.agent_backend = Some("ollama".into());
    result.conditioning = prepared.map(|request| request.receipt("ollama", "system", false, None));
    result
}

fn run_orchestrated_inference(
    session_id: &str,
    agent: &LocalLlmAgent,
    agent_cfg: &crate::chat_agents::ParticipantAgentConfig,
    packet: &InferenceContextPacket,
    retrieval: &RetrievalBundle,
    intent: AgentIntent,
    prepared: Option<&crate::conditioning::PreparedSemanticRequest>,
    started: std::time::Instant,
    storage: &Path,
    empty: impl Fn(&str) -> ChatInferenceResult,
) -> ChatInferenceResult {
    let orch = crate::model_lifecycle::task_orchestrator();
    let mut suspended = crate::guardianship::suspended_queue()
        .lock()
        .expect("suspended_queue");
    let mut result = orch.orchestrate_inference(
        agent,
        &packet.augmented_prompt,
        &packet.graph_context_json,
        intent.clone(),
        Some(&mut *suspended),
    );

    if let OrchestrationResult::Blocked {
        rule_violated,
        reason,
    } = &result
    {
        if should_retry_symbolic_block(*rule_violated, reason) {
            let corrective_prompt = build_corrective_retry_prompt(packet, reason);
            result = orch.orchestrate_inference(
                agent,
                &corrective_prompt,
                &packet.graph_context_json,
                intent,
                Some(&mut *suspended),
            );
        }
    }

    match result {
        OrchestrationResult::Committed {
            text,
            mut provenance_quins,
            semantic_quin,
            wal_committed,
            wal_suspended,
            suspended_agreement_id,
        } => {
            provenance_quins.extend(retrieval.provenance_hashes.iter().copied());
            provenance_quins.sort_unstable();
            provenance_quins.dedup();

            let sieve_tokens = if semantic_quin.is_some() { 3 } else { 0 };
            let output = AgentOutput {
                text,
                semantic_quin,
                provenance_quins,
                tokens_generated: sieve_tokens,
                inference_duration_ms: started.elapsed().as_millis() as u64,
                peak_memory_bytes: 0,
            };
            let _ = persist_citations(session_id, storage, &output, retrieval);
            crate::model_lifecycle::record_llm_memory_sample(
                agent
                    .memory_used_bytes
                    .load(std::sync::atomic::Ordering::Relaxed),
            );
            let mut result = finalize_success_result(
                output,
                retrieval,
                started,
                agent_cfg,
                wal_committed,
                sieve_tokens.min(255) as u8,
                wal_suspended,
                suspended_agreement_id,
            );
            result.conditioning = prepared.map(|request| {
                request.receipt(
                    "orchestrated",
                    "envelope",
                    false,
                    Some(
                        "orchestrated decode carries the prepared request as a prompt envelope; the output token budget is advisory until DecodeControl is wired through the orchestrator"
                            .to_string(),
                    ),
                )
            });
            result
        }
        OrchestrationResult::Blocked { reason, .. } => empty(reason),
        OrchestrationResult::Failed(ref msg) if msg.contains("SieveMisaligned") => {
            empty("Shield — sieve misaligned: model output did not match graph grammar.")
        }
        OrchestrationResult::Failed(msg) => empty(&msg),
    }
}

fn should_retry_symbolic_block(rule_violated: u64, reason: &str) -> bool {
    rule_violated == q_hash("q42:N3Compiler")
        || reason.contains("SHACL")
        || reason.contains("parseable N3")
}

fn build_corrective_retry_prompt(packet: &InferenceContextPacket, reason: &str) -> String {
    let mut lines = vec![packet.augmented_prompt.clone()];
    lines.push("[Symbolic corrective prompt]".to_string());
    lines.push(format!(
        "Your previous structured output was blocked by the deterministic SHACL/N3 gate: {reason}"
    ));
    if !packet.routed_ontology_ids.is_empty() {
        lines.push(format!(
            "Routed ontologies for this turn: {}",
            packet.routed_ontology_ids.join(", ")
        ));
    }
    if !packet.context_namespaces.is_empty() {
        lines.push(format!(
            "Context namespaces: {}",
            packet
                .context_namespaces
                .iter()
                .map(|h| format!("0x{h:016x}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    lines.push(
        "Emit only grounded N3 assertions or graph-mutation output that stays within the routed ontology predicates and shape expectations."
            .to_string(),
    );
    lines.join("\n")
}

fn finalize_success_result(
    output: AgentOutput,
    retrieval: &RetrievalBundle,
    started: std::time::Instant,
    agent_cfg: &crate::chat_agents::ParticipantAgentConfig,
    wal_committed: bool,
    sieve_token_count: u8,
    wal_suspended: bool,
    suspended_agreement_id: Option<u64>,
) -> ChatInferenceResult {
    let duration_ms = started.elapsed().as_millis() as u64;
    crate::model_lifecycle::record_last_decode_tok_s(output.tokens_generated, duration_ms);
    ChatInferenceResult {
        text: output.text,
        provenance_hashes: output
            .provenance_quins
            .iter()
            .map(|h| format!("0x{h:016x}"))
            .collect(),
        citations: retrieval.citations.clone(),
        retrieval_triple_count: retrieval.triple_count,
        tokens_generated: output.tokens_generated,
        inference_duration_ms: duration_ms,
        committed: true,
        block_reason: None,
        sub_agent_of: Some(agent_cfg.principal_did.clone()),
        agent_did: Some(agent_cfg.sub_agent_did.clone()),
        model_id: agent_cfg.model_id.clone(),
        agent_backend: Some(agent_cfg.backend.as_str().to_string()),
        semantic_quin: output.semantic_quin.map(quin_to_fields),
        wal_committed,
        sieve_token_count,
        shield_alert: false,
        axiom_bounds_label: None,
        wal_suspended,
        suspended_agreement_id,
        conditioning: None,
    }
}

fn cancelled_result(
    output: &AgentOutput,
    retrieval: &RetrievalBundle,
    started: std::time::Instant,
) -> ChatInferenceResult {
    ChatInferenceResult {
        text: output.text.clone(),
        provenance_hashes: vec![],
        citations: retrieval.citations.clone(),
        retrieval_triple_count: retrieval.triple_count,
        tokens_generated: output.tokens_generated,
        inference_duration_ms: started.elapsed().as_millis() as u64,
        committed: false,
        block_reason: Some("Generation cancelled".to_string()),
        sub_agent_of: None,
        agent_did: None,
        model_id: None,
        agent_backend: None,
        semantic_quin: output.semantic_quin.map(quin_to_fields),
        wal_committed: false,
        sieve_token_count: 0,
        shield_alert: false,
        axiom_bounds_label: None,
        wal_suspended: false,
        suspended_agreement_id: None,
        conditioning: None,
    }
}

fn quin_to_fields(q: NQuin) -> [u64; 6] {
    [
        q.subject,
        q.predicate,
        q.object,
        q.context,
        q.metadata,
        q.parity,
    ]
}

fn resolve_sieve_lex_path(
    storage: &Path,
    env: &crate::chat_session::ChatEnvironment,
    model_path: &str,
    preferred_ontology_ids: &[String],
) -> Option<String> {
    let index = storage.join("Index");
    let ordered_ids = if preferred_ontology_ids.is_empty() {
        env.ontology_ids.clone()
    } else {
        let mut ids = preferred_ontology_ids.to_vec();
        for ont_id in &env.ontology_ids {
            if !ids.contains(ont_id) {
                ids.push(ont_id.clone());
            }
        }
        ids
    };
    for ont_id in &ordered_ids {
        let q42 = index.join(format!("{ont_id}.q42"));
        if q42.is_file() {
            if qualia_core_db::q42_volume::is_unified_volume(&q42).ok() == Some(true) {
                return Some(q42.to_string_lossy().into_owned());
            }
        }
        if let Some(lex) = crate::chat_ontology::resolve_wordnet_lex(&q42) {
            return Some(lex.to_string_lossy().into_owned());
        }
        let lex_sibling = index.join(format!("{ont_id}.q42.lex"));
        if lex_sibling.is_file() {
            return Some(lex_sibling.to_string_lossy().into_owned());
        }
    }
    if let Some(q42) = crate::chat_ontology::resolve_wordnet_q42(storage) {
        if let Some(lex) = crate::chat_ontology::resolve_wordnet_lex(&q42) {
            return Some(lex.to_string_lossy().into_owned());
        }
    }
    let schema_q42 = "data/schemaorg/30.0/schemaorg-current-https.q42";
    if Path::new(schema_q42).is_file() {
        return Some(schema_q42.to_string());
    }
    let schema_lex = "data/schemaorg/30.0/schemaorg-current-https.q42.lex";
    if Path::new(schema_lex).is_file() {
        return Some(schema_lex.to_string());
    }
    let mut p = Path::new(model_path).to_path_buf();
    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) {
        p.set_file_name(format!("{stem}.q42.lex"));
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    None
}

fn blocked_result(
    output: &AgentOutput,
    retrieval: &RetrievalBundle,
    started: std::time::Instant,
    reason: String,
) -> ChatInferenceResult {
    ChatInferenceResult {
        text: output.text.clone(),
        provenance_hashes: output
            .provenance_quins
            .iter()
            .map(|h| format!("0x{h:016x}"))
            .collect(),
        citations: retrieval.citations.clone(),
        retrieval_triple_count: retrieval.triple_count,
        tokens_generated: output.tokens_generated,
        inference_duration_ms: started.elapsed().as_millis() as u64,
        committed: false,
        block_reason: Some(reason.clone()),
        sub_agent_of: None,
        agent_did: None,
        model_id: None,
        agent_backend: None,
        semantic_quin: output.semantic_quin.map(quin_to_fields),
        wal_committed: false,
        sieve_token_count: 0,
        shield_alert: reason.contains("Shield"),
        axiom_bounds_label: None,
        wal_suspended: false,
        suspended_agreement_id: None,
        conditioning: None,
    }
}

fn empty_result(
    started: std::time::Instant,
    reason: &str,
    bounds_label: Option<&str>,
) -> ChatInferenceResult {
    let shield = reason.contains("Shield");
    ChatInferenceResult {
        text: String::new(),
        provenance_hashes: vec![],
        citations: vec![],
        retrieval_triple_count: 0,
        tokens_generated: 0,
        inference_duration_ms: started.elapsed().as_millis() as u64,
        committed: false,
        block_reason: Some(reason.to_string()),
        sub_agent_of: None,
        agent_did: None,
        model_id: None,
        agent_backend: None,
        semantic_quin: None,
        wal_committed: false,
        sieve_token_count: 0,
        shield_alert: shield,
        axiom_bounds_label: if shield {
            bounds_label.map(str::to_string)
        } else {
            None
        },
        wal_suspended: false,
        suspended_agreement_id: None,
        conditioning: None,
    }
}

const ANACHRONISM_TERMS: &[&str] = &[
    "internet",
    "smartphone",
    "blockchain",
    "covid",
    "tiktok",
    "youtube",
    "wifi",
    "email",
];

/// Pre-flight axiom bounds check before KV prefill / orchestrator dispatch.
pub fn validate_axiom_preflight(
    prompt: &str,
    bounds: &context_binding::AxiomBounds,
) -> Result<(), String> {
    if bounds.start_year > bounds.end_year {
        return Err("Shield — invalid axiom bounds (start year is after end year)".to_string());
    }

    for year in extract_years(prompt) {
        if year < bounds.start_year || year > bounds.end_year {
            return Err(format!(
                "Shield — Fact clipped — outside axiom bounds [{}–{}]",
                bounds.start_year, bounds.end_year
            ));
        }
    }

    if bounds.end_year <= 1935 {
        let lower = prompt.to_ascii_lowercase();
        for term in ANACHRONISM_TERMS {
            if lower.contains(term) {
                return Err(format!(
                    "Shield — Fact clipped — anachronism detected outside axiom bounds [{}–{}]",
                    bounds.start_year, bounds.end_year
                ));
            }
        }
    }

    Ok(())
}

fn extract_years(text: &str) -> Vec<u16> {
    let bytes = text.as_bytes();
    let mut years = Vec::new();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            if let Ok(s) = std::str::from_utf8(&bytes[i..i + 4]) {
                if let Ok(y) = s.parse::<u16>() {
                    if (1000..=2999).contains(&y) {
                        years.push(y);
                    }
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    years
}

fn build_augmented_packet(
    storage: &Path,
    session_id: &str,
    env: &crate::chat_session::ChatEnvironment,
    user_prompt: &str,
    retrieval: &RetrievalBundle,
    catalog: &qualia_core_db::resource_catalog::ResourceCatalog,
    routing: &OntologyRoutingDecision,
    semantic_profile: Option<&crate::agent_registry::AgentSemanticProfile>,
    reply_to_fragment_id: Option<&str>,
) -> Result<InferenceContextPacket, String> {
    let mut packet = context_binding::build_inference_packet(env, user_prompt, catalog)
        .map_err(|e| e.to_string())?;
    packet.context_namespaces = routing.context_namespaces.clone();
    packet.routed_ontology_ids = routing.ontology_ids.clone();
    packet.routing_brief = routing.routing_brief.clone();

    let thread_block = if let Some(fragment_id) = reply_to_fragment_id {
        crate::chat_graph::build_thread_context_block(storage, session_id, fragment_id, 6)
            .unwrap_or_default()
    } else {
        String::new()
    };

    let files_block =
        crate::chat_files::build_chat_files_context_block(storage, session_id, 12_000);

    // Inforg (CML) context: prior turns the person marked with #project/#topic/#task, permission-gated.
    let inforg_block = crate::cml_context::retrieve_context(storage, user_prompt, 6);

    let session = crate::chat_session::load_session(storage, session_id).ok();
    let cooperative_block = session
        .as_ref()
        .map(|s| {
            crate::chat_agents::build_cooperative_agents_block(
                storage,
                session_id,
                &s.messages,
                &s.meta.participants,
            )
        })
        .unwrap_or_default();
    let semantic_block = semantic_profile
        .map(crate::agent_registry::AgentSemanticProfile::briefing)
        .unwrap_or_default();

    let enriched_context = serde_json::json!({
        "environment": serde_json::from_str::<serde_json::Value>(&packet.graph_context_json).unwrap_or_default(),
        "axiom_bounds": {
            "start_year": env.axiom_bounds.start_year,
            "end_year": env.axiom_bounds.end_year,
            "spatial_context_hash": format!("0x{:016x}", env.axiom_bounds.spatial_context_hash),
            "spatial_context_label": env.axiom_bounds.spatial_context_label,
            "label": env.axiom_bounds.label(),
        },
        "retrieval": {
            "triple_count": retrieval.triple_count,
            "daemon_match_count": retrieval.daemon_match_count,
            "citations": retrieval.citations,
            "provenance_hashes": retrieval.provenance_hashes.iter().map(|h| format!("0x{h:016x}")).collect::<Vec<_>>(),
        },
        "ontology_routing": {
            "ontology_ids": routing.ontology_ids.clone(),
            "matched_terms": routing.matched_terms.clone(),
            "context_namespaces": routing.context_namespaces.iter().map(|h| format!("0x{h:016x}")).collect::<Vec<_>>(),
            "brief": routing.routing_brief.clone(),
        },
        "agent_semantic_profile": semantic_profile,
        "chat_graph_thread": thread_block,
        "chat_files": files_block,
        "cooperative_agents": cooperative_block,
        "inforg_context": inforg_block.clone(),
    });
    packet.graph_context_json =
        serde_json::to_string(&enriched_context).unwrap_or(packet.graph_context_json);

    // Typed conditioning admission (Prompt Precision chat-graph stages): the
    // grounded chat-graph thread is a `RequestPart::chat_graph` admitted ahead
    // of evidence and ungrounded linear history, so a tight context window
    // prunes the flat fallback blocks before the DAG thread. Blocks are
    // reassembled in document order after selection — selection decides
    // admission, not layout.
    let user_tail = if thread_block.is_empty() {
        format!("\n\n---\nUser: {user_prompt}\n---")
    } else {
        format!("\n\n---\nUser (replying to graph fragment): {user_prompt}\n---")
    };
    // Byte approximation of the active context window (~4 bytes per token);
    // 0 = unknown window → unbounded (pre-conditioning behaviour).
    let byte_cap = if env.context_window == 0 {
        usize::MAX
    } else {
        (env.context_window as usize).saturating_mul(4)
    };

    let blocks = [
        RequestPart::required_instruction(&env.capability_briefing),
        RequestPart::evidence("agent-profile", &semantic_block, None),
        RequestPart::evidence("ontology-routing", &routing.routing_brief, None),
        RequestPart::history(&cooperative_block),
        RequestPart::chat_graph(&thread_block, reply_to_fragment_id),
        RequestPart::evidence("chat-files", &files_block, None),
        RequestPart::evidence("graph-retrieval", &retrieval.context_block, None),
        RequestPart::history(&inforg_block),
    ];
    let mut parts = [RequestPart::required_instruction(""); 9];
    parts[..8].copy_from_slice(&blocks);
    parts[8] = RequestPart::user_prompt(&user_tail);

    let mut selected = [RequestPart::required_instruction(""); 9];
    let selected_count =
        select_prioritized_parts(&parts, byte_cap, &mut selected).map_err(|e| {
            format!("conditioning could not retain mandatory chat request parts: {e:?}")
        })?;
    let admitted = &selected[..selected_count];

    let mut augmented = String::new();
    for part in &blocks {
        if part.content.is_empty() || !admitted.contains(part) {
            continue;
        }
        if !augmented.is_empty() {
            augmented.push_str("\n\n");
        }
        augmented.push_str(part.content);
    }
    augmented.push_str(&user_tail);
    packet.augmented_prompt = augmented;

    Ok(packet)
}

fn persist_citations(
    session_id: &str,
    storage: &Path,
    output: &AgentOutput,
    retrieval: &RetrievalBundle,
) -> Result<(), String> {
    let dir = chat_session::chats_dir(storage).join(session_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let wal_path = dir.join("citations.wal");
    let mut wal = WriteAheadLog::open(&wal_path).map_err(|e| e.to_string())?;

    let session_subject = q_hash(&format!("chat:session:{session_id}"));
    for hash in &output.provenance_quins {
        let object = *hash & OBJECT_HASH_MASK;
        let quin = NQuin {
            subject: session_subject,
            predicate: q_hash("q42:groundedBy"),
            object,
            context: q_hash("chat:agent"),
            metadata: 0,
            parity: session_subject ^ q_hash("q42:groundedBy") ^ object ^ q_hash("chat:agent"),
        };
        wal.append_mutation(&quin).map_err(|e| e.to_string())?;
    }

    let meta_path = dir.join("last_inference.json");
    let meta = serde_json::json!({
        "provenance_count": output.provenance_quins.len(),
        "citations": retrieval.citations,
        "tokens": output.tokens_generated,
    });
    std::fs::write(
        meta_path,
        serde_json::to_string_pretty(&meta).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// NDJSON stream events for Flutter FRB.
pub fn stream_event_token(delta: &str) -> String {
    serde_json::json!({"event":"token","data":delta}).to_string()
}

/// Done stream event.
pub fn stream_event_done(result: &ChatInferenceResult) -> String {
    serde_json::json!({"event":"done","data":result}).to_string()
}

/// Error stream event.
pub fn stream_event_error(msg: &str) -> String {
    serde_json::json!({"event":"error","data":msg}).to_string()
}
