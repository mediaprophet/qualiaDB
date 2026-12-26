// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

pub mod app;
pub mod bench;
pub mod evaluate;
pub mod inference_policy;
pub mod llm;
pub mod misc;
pub mod qpu;
pub mod science;
pub mod solid;
pub mod solve;
pub mod entity_compile;
pub use entity_compile as twin_compile;
pub mod entity_verify;
pub use entity_verify as twin_verify;
pub mod v22_instruments;
pub mod p64_rollout;
pub mod webizen;
