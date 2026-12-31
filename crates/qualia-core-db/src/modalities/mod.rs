pub mod abductive;
pub mod argumentation;
pub use argumentation::{
    Argument, ArgumentationFramework, Attack, AttackType, ARGUMENT_BIT, ATTACK_BIT, DEFENSE_BIT,
};
pub mod asp;
pub mod ctl;
pub mod fuzzy;
pub mod fuzzy_quantifiers;
pub mod fuzzy_rdf_schema;
pub mod fuzzy_type2;
pub mod modal;
pub use asp::{compute_answer_sets, enumerate_stable_models, AspRule, MAX_STABLE_MODELS};
pub mod calculus;
pub use calculus::{
    detect_simd_width, pack_f32_pair, resolve_aligned_byte_offset, unpack_f32_pair, AlignmentError,
    CalculusError, ContinuousGrid, SimdWidth, OP_ADAPTIVE_STEP, OP_GPU_INTEGRATION, OP_RK4_STEP,
    OP_SIMPSONS_INTEGRATION, OP_TRAPEZOIDAL_INTEGRATION,
};
pub mod control_feedback;
pub use control_feedback::{ControlState, CONTROL_BIT, FEEDBACK_BIT, STABILIZATION_BIT};
pub mod dialectical;
pub use dialectical::{do_intervention, COUNTERFACTUAL_BIT, DO_INTERVENTION_BIT, SYNTHESIZED_BIT};
pub mod defeasible;
pub use defeasible::{
    evaluate_defeasible_frame, DefeasibleError, DefeasibleStatus, DefeasibleVerdict, DEFEATER_BIT,
    OP_DEFEASIBLE_OVERRIDE,
};
pub mod diffusion;
pub use diffusion::{execute_diffusion_pass, trigger_diffusion};
pub mod dl;
pub use dl::check_subsumption_quin;
pub mod epistemic;
pub use epistemic::{
    evaluate_epistemic_frame, EpistemicError, EpistemicStatus, EpistemicVerdict,
    CERTAINTY_BIT_SHIFT, NESTING_BIT_SHIFT, OP_BELIEVES, OP_COMMON_KNOWLEDGE, OP_KNOWS,
};
pub mod epistemic_boundaries;
pub use epistemic_boundaries::{
    degrade_claim_to_socratic, detect_referral_by_severity, detect_referral_trigger,
    forbids_definitive_classification, identify_degradation_vector,
    requires_physiological_quarantine, DegradationVector, ReferralDomain, ReferralTrigger,
    SocraticDegradation, BIO_DISCLAIMER, EMERGENCY_PROMPT, LEGAL_DISCLAIMER, LEGAL_JEOPARDY_PROMPT,
};
pub mod epistemic_ontology;
pub use epistemic_ontology::{
    compile_epistemic_stance_quin, evaluate_epistemic_stances, is_epistemic_subsumed,
    lookup_epistemic_lemma, parse_epistemic_mode_to_synset, synset_to_canonical_label,
    synset_to_cili, EpistemicOntologyError, EpistemicStanceRecord, CILI_CIVICS, CILI_CONJECTURE,
    CILI_FACT, CILI_FICTION, CILI_HYPOTHESIS, CILI_OBSERVATION, CILI_SIMULATION, PRED_CILI_CONCEPT,
    PRED_EPISTEMIC_STANCE, PRED_SUB_CLASS_OF, PRED_WORDNET_SYNSET, SYNSET_BELIEF, SYNSET_CIVICS,
    SYNSET_CONJECTURE, SYNSET_COUNTERFACTUAL, SYNSET_FACT, SYNSET_FICTION, SYNSET_HYPOTHESIS,
    SYNSET_KNOWLEDGE, SYNSET_OBSERVATION, SYNSET_SIMULATION,
};
pub mod graph_theory;
pub use graph_theory::{
    BoundedGraphAnalysisSummary, CommunitySpan, GraphAnalysisError, MotifRecord, TopNodeScore,
    MAX_BOUNDED_GRAPH_ANALYSIS_NODES, MAX_HEAP_GRAPH_ANALYSIS_QUINS,
};
pub mod interval_reasoning;
pub use interval_reasoning::TemporalInterval;
pub mod jural;
pub use jural::{
    compile_jural_quin, correlative, correlative_quin, find_unmet_correlatives,
    jural_correlativity_holds, jural_opposite, personhood_category_error, JURAL_CLAIM,
    JURAL_DISABILITY, JURAL_DUTY, JURAL_IMMUNITY, JURAL_LIABILITY, JURAL_NO_RIGHT, JURAL_POWER,
    JURAL_PRIVILEGE,
};
pub mod likeliness;
pub use likeliness::Likeliness;
pub mod linear;
pub use linear::{consume_quin, is_consumed, CONSUMED_BIT};
pub mod logic;
pub mod n3_deontic_bridge;
pub mod typed_cue_profile;
pub use qualia_core_types::paraconsistent;
pub use paraconsistent::{
    route_paraconsistent, ContradictionStatus, ParaconsistentError, ISOLATED_CONTEXT_PREFIX,
    OP_CONTRADICTION_SCORE, OP_ISOLATE, OP_PARACONSISTENT_MERGE,
};
pub mod blackboard;
pub use blackboard::{
    Channel, Constraint, ConstraintViolation, SemanticBlackboard, MAX_CHANNELS,
    MAX_CONSTRAINTS_PER_CHANNEL, MAX_SUBSCRIBERS_PER_CHANNEL, OP_CONSTRAINT_HARD,
    OP_CONSTRAINT_PIN, OP_CONSTRAINT_SOFT,
};
pub mod evidential_etau;
pub use evidential_etau::{
    evidential_saturation, evidential_score, extract_evidential, f16_to_f32, f32_to_f16,
    is_evidentially_saturated, pack_evidential, route_evidential, route_evidential_batch,
    EvidentialClaim, EvidentialError, EvidentialPair, EvidentialRoute, OP_EVIDENTIAL_PACK,
    OP_EVIDENTIAL_SCORE, OP_EVIDENTIAL_VC,
};
pub mod probabilistic;
pub use probabilistic::{evaluate_threshold, BayesianNetwork, BayesianNode, MAX_BAYESIAN_NODES};
pub mod spatio_temporal;
pub use spatio_temporal::{Rcc8Relation, SpatialRegion, TemporalOp};
pub mod stit;
pub use stit::{
    agentive_status, brought_about, is_duty_bearer, joint_discharged, joint_liable_members,
};
pub mod deontic_compose;
pub use deontic_compose::{
    agent_knows, classify_mens_rea, discharge_obligation, obligation_applies_in,
    obligation_globally, obligation_until, MensRea,
};
pub mod meta_deontic;
pub use meta_deontic::{
    breach_predicate, breach_provenance, build_breach_record, endorsement_credential,
    record_breach_to_wal,
};
pub mod interaction_governance;
pub use interaction_governance::{
    govern_verdict, map_policy, permits_execution, policy_action, Governance, PolicyMode,
};
pub mod inference_guard;
pub use inference_guard::{
    evaluate_inference_guard, InferenceGuardAction, InferenceGuardReason, InferenceGuardVerdict,
    MAX_GUARD_GRAPH_QUINS,
};
pub mod causal;
pub use causal::{but_for_cause, caused, dependents_voided, is_overdetermined, is_voided_by};
pub mod responsibility;
pub use responsibility::{
    accountability_vacuum, adjudicate, enforcer_overreach, is_enforceable_fact,
    rule_of_law_asymmetry, ResponsibilityStatus,
};
pub mod capacity;
pub use capacity::{
    effective_principal, posthumous_standing, stipulation_binding, stipulation_voidable,
    CapacityStatus,
};
pub mod delegation;
pub use delegation::{authority_after_revocation, has_delegated_authority, revoked_descendants};
pub mod contract;
pub use contract::{
    formation_stage, incorporates_by_reference, is_binding_contract, FormationStage,
};
pub mod socioeconomics;
pub use socioeconomics::{commons_cost, is_commons_discharged, outstanding, pool_after, royalty};
pub mod capability_gap;
pub use capability_gap::{capability_gap, requirements_met};
pub mod identity_fabric;
pub use identity_fabric::{
    identifier_is_not_identity, identity_survives_loss, recompute_fabric, surviving_anchors,
};
pub mod legal_compose;
pub use legal_compose::{
    selective_disclosure, translation_status, zk_eligibility, Eligibility, MatchStatus,
};
// §26 proportionality composes the native-only CAS — gated to native (see legal_compose.rs).
#[cfg(not(target_arch = "wasm32"))]
pub use legal_compose::{marginal_harm, proportionality_met};
pub mod consensus;
pub use consensus::{
    can_form_joint_during_partition, is_globally_valid, survives_partition, transaction_status,
    TxStatus,
};
pub mod manifold_logic;
pub use manifold_logic::{continuous_to_fact, integrate_abs, wave_eval, WaveCoord};
pub mod carrier;
pub use carrier::{extract_payload, media_tag, verify_binding};
pub mod temporal_ltl;
pub use temporal_ltl::{
    evaluate_ltl_trace, LtlFormula, OP_LTL_FINALLY, OP_LTL_GLOBALLY, OP_LTL_NEXT, OP_LTL_RELEASE,
    OP_LTL_UNTIL,
};
pub mod manifold;
pub use manifold::project_10d_to_quaternion;
pub mod accrual;
pub use accrual::{
    asymmetry_ratio, eval_accrual_loss, AccrualLossReport, AccrualProfile, IrreversibilityClass,
    LossEvent, MaturityClass, StockEntity,
};
pub mod reconciliation;
pub use reconciliation::{
    cascade_recheck_flags, compare_views, ReconciliationRecord, ReconciliationStatus,
    RECHECKABLE_FLAG,
};
pub mod spatiotemporal_predicates;
pub use spatiotemporal_predicates::*;
pub mod spatiotemporal_linguistics;
pub use spatiotemporal_linguistics::*;
pub mod hydrology;
pub use hydrology::{
    evaluate_hydrological_frame, pack_hydro_barometric_quin, pack_hydro_submersion_quin,
    pack_hydro_wetness_quin, unpack_hydro_submersion_quin, unpack_hydro_wetness_quin, HydroError,
    HydroVerdict, OP_HYDRO_BAROMETRIC, OP_HYDRO_CURRENT, OP_HYDRO_PRECIPITATION,
    OP_HYDRO_SUBMERSION, OP_HYDRO_THERMAL, OP_HYDRO_WETNESS, SUBMERSION_DIVING, SUBMERSION_DRY,
    SUBMERSION_SWIMMING, SUBMERSION_WADING,
};
pub mod botany;
pub use botany::{
    evaluate_botanical_frame, pack_botany_metamer_quin, pack_botany_phenology_quin,
    pack_botany_turgor_quin, unpack_botany_metamer_quin, unpack_botany_turgor_quin, BotanyError,
    BotanyVerdict, OP_BOTANY_ECOTOPE, OP_BOTANY_METAMER, OP_BOTANY_PHENOLOGY,
    OP_BOTANY_RAUNKIAER, OP_BOTANY_TURGOR, OP_BOTANY_VASCULAR,
};
pub mod differential_render;
pub use differential_render::{
    evaluate_differential_frame, pack_f32_to_f16, unpack_f16_to_f32, DeltaNQuin,
    MEDIUM_CLEAR_WATER, MEDIUM_HOMOGENEOUS_AIR, MEDIUM_MIST_FOG, MEDIUM_TURBID_BLACKWATER,
    OP_DIFF_EPOCH_WATERMARK, OP_DIFF_ISOLATION_MASK, OP_DIFF_LTR_PROMOTION,
    OP_DIFF_RADIANCE_DELTA, OP_DIFF_SALIENT_QP, OP_DIFF_TRANSFORM_DELTA, SALIENCE_CLASS_A_FOCAL,
    SALIENCE_CLASS_B_DYNAMIC, SALIENCE_CLASS_C_AMBIENT, SALIENCE_CLASS_D_SUBPERCEPTUAL,
};



pub mod biological_ontology;
pub use biological_ontology::*;

pub mod holographic_scene;
pub use holographic_scene::{
    decode_trigger_rules_cbor_ld_into, encode_scene_slice_cbor_ld_into,
    evaluate_predicate_triggers_zero_heap, pack_preset_command_quin, pack_preset_defeater_quin,
    select_p64_vendor_slot, slice_scene_state_graph, AssetStateNode, P64ExtensionSlot,
    PredicateTriggerRule, SceneGraphError, SceneSliceScope, ScheduledPresetCommand,
    CBOR_LD_SCENE_MAGIC, OP_SCENE_BLEND_SUBPART, OP_SCENE_DEFEATER_CANCEL, OP_SCENE_PLAY_PRESET,
    OP_SCENE_PREDICATE_TRIGGER,
};

pub mod p64_cartridge;
pub use p64_cartridge::{
    encode_trigger_rules_cbor_ld_into, load_p64_slot_f32_seed_into,
    pack_p64_extension_cartridge_into, unpack_p64_extension_cartridge_into, P64ExtensionHeader,
    P64_EXT_CARTRIDGE_MAGIC,
};
#[cfg(any(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
pub use p64_cartridge::mount_p64_cartridge_onto_engine;
