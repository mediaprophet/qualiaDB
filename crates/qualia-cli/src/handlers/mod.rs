// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

pub mod app;
pub mod bench;
pub mod containers_q42_hmc;
pub mod entity_compile;
pub use entity_compile as twin_compile;
pub mod entity_verify;
pub use entity_verify as twin_verify;
pub mod evaluate;
pub mod governance_and_shacl;
pub mod inference_policy;
pub mod llm;
pub mod p64_rollout;
pub mod qpu;
pub mod science;
pub mod solid;
pub mod solve;
pub mod system_and_extensions;
pub mod v22_instruments;
pub mod webizen;

pub use containers_q42_hmc::*;
pub use governance_and_shacl::*;
pub use system_and_extensions::*;
