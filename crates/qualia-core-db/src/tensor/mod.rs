// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 10D Volumetric Tensor System
//!
//! Pure coordinate, Q42 integration, buffer export, search, and resident
//! substrate modules live in `qualia-tensor` and are re-exported here with
//! full path compatibility alongside host-bound GPU and KV-provenance adapters.

pub use qualia_tensor::*;

pub mod kv_provenance;
#[cfg(feature = "gpu-runtime")]
pub mod volume_gpu;
