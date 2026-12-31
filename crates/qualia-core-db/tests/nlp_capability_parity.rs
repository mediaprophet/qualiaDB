// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Parity check between `poet_host::invoke::ids::ALL_BOUND` and `qualia_nlp::capability::NLP_CAPABILITIES`.
//! Moved out of `qualia-nlp/src/capability.rs` so `qualia-nlp` remains independent of `poet_host`.

#[cfg(not(all(
    target_arch = "wasm32",
    feature = "wasm-ontology",
    not(any(
        feature = "wasm-logic",
        feature = "wasm-scientific",
        feature = "wasm-full"
    ))
)))]
#[test]
fn every_bound_nlp_dot_id_is_in_the_table() {
    for id in qualia_core_db::poet_host::invoke::ids::ALL_BOUND
        .iter()
        .copied()
        .filter(|id| id.starts_with("NLP."))
    {
        assert!(
            qualia_core_db::nlp::capability::lookup(id).is_some(),
            "bound invoke {id} missing from NLP_CAPABILITIES"
        );
    }
}
