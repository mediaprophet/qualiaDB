// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Host device-policy registration hook for optional `etalon-wgsl-forge` dispatch.
//!
//! Keeps `qualia-solvers` acyclic while allowing `qualia-core-db` to install its
//! backend override and shared GPU context before forge capability probes run.

use std::sync::OnceLock;

static DEVICE_POLICY_HOOK: OnceLock<fn()> = OnceLock::new();

/// Register a process-wide callback invoked before `etalon_wgsl_forge::numerical::dispatch` probes.
pub fn register_device_policy_hook(hook: fn()) {
    let _ = DEVICE_POLICY_HOOK.set(hook);
}

#[doc(hidden)]
pub fn is_device_policy_hook_registered() -> bool {
    DEVICE_POLICY_HOOK.get().is_some()
}

#[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
#[inline]
pub(crate) fn install_device_policy() {
    if let Some(hook) = DEVICE_POLICY_HOOK.get() {
        hook();
    }
}
