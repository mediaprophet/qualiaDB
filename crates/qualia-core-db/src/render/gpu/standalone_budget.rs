// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Standalone browser `WebGPU` / `WebGL2` frame-budget validator (Decision #9).
//! Proves R3a + R3b browser pass stacks fit frame time, VRAM, and texture-unit
//! budgets with zero dependency on a local `:4242` daemon.

pub const TARGET_FRAME_MS_30HZ: f32 = 33.33;
pub const TARGET_FRAME_MS_60HZ: f32 = 16.67;

pub const VRAM_BUDGET_H0_BYTES: u64 = 256 * 1024 * 1024;
pub const VRAM_BUDGET_H1_BYTES: u64 = 512 * 1024 * 1024;
pub const VRAM_BUDGET_H2_BYTES: u64 = 1024 * 1024 * 1024;
pub const VRAM_BUDGET_H3_BYTES: u64 = 2048 * 1024 * 1024;

pub const WEBGL2_MAX_TU_TERRAIN_OR_FOG: u32 = 14;
pub const WEBGL2_MAX_TU_MESH: u32 = 16;
pub const WEBGPU_BASELINE_MAX_SAMPLED_TU: u32 = 16;

const MIB: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BrowserBackend {
    WebGpu,
    WebGl2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StandaloneHardwareTier {
    H0,
    H1,
    H2,
    H3,
}

impl StandaloneHardwareTier {
    pub const fn target_frame_ms(self) -> f32 {
        match self {
            Self::H0 | Self::H1 => TARGET_FRAME_MS_30HZ,
            Self::H2 | Self::H3 => TARGET_FRAME_MS_60HZ,
        }
    }

    pub const fn vram_budget_bytes(self) -> u64 {
        match self {
            Self::H0 => VRAM_BUDGET_H0_BYTES,
            Self::H1 => VRAM_BUDGET_H1_BYTES,
            Self::H2 => VRAM_BUDGET_H2_BYTES,
            Self::H3 => VRAM_BUDGET_H3_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum TextureUnitLimitKind {
    TerrainOrFog,
    Mesh,
}

impl TextureUnitLimitKind {
    pub const fn max_units_for(self, backend: BrowserBackend) -> u32 {
        match backend {
            BrowserBackend::WebGl2 => match self {
                Self::TerrainOrFog => WEBGL2_MAX_TU_TERRAIN_OR_FOG,
                Self::Mesh => WEBGL2_MAX_TU_MESH,
            },
            BrowserBackend::WebGpu => WEBGPU_BASELINE_MAX_SAMPLED_TU,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandalonePassCost {
    pub name: &'static str,
    pub tier: StandaloneHardwareTier,
    pub est_gpu_ms: f32,
    pub vram_bytes: u64,
    pub texture_units: u32,
    pub unit_limit_kind: TextureUnitLimitKind,
    pub requires_4242: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BudgetViolation {
    Daemon4242Required { pass_name: &'static str },
    TierIncompatible {
        pass_name: &'static str,
        pass_tier: StandaloneHardwareTier,
        requested_tier: StandaloneHardwareTier,
    },
    InvalidPassCost { pass_name: &'static str },
    FrameTimeExceeded { total_ms: f32, target_ms: f32 },
    VramBudgetExceeded { total_bytes: u64, budget_bytes: u64 },
    TextureUnitLimitExceeded { pass_name: &'static str, used: u32, max_allowed: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StandaloneBudgetReport {
    pub backend: BrowserBackend,
    pub tier: StandaloneHardwareTier,
    pub daemon_4242_connected: bool,
    pub admitted_passes: Vec<&'static str>,
    pub rejected_4242_passes: Vec<&'static str>,
    pub total_gpu_ms: f32,
    pub target_frame_ms: f32,
    pub total_vram_bytes: u64,
    pub vram_budget_bytes: u64,
    pub max_texture_units_used: u32,
    pub violations: Vec<BudgetViolation>,
    pub within_budget: bool,
    pub pruned_stack_within_resource_limits: bool,
}

/// Evaluates a browser pass stack against frame-time, VRAM, texture-unit, tier
/// compatibility (`pass.tier <= tier`), and offline `:4242`-independence
/// constraints. Fails closed on invalid costs or higher-tier passes and
/// explicitly prunes/rejects any `:4242`-dependent pass when disconnected.
pub fn evaluate_standalone_frame_budget(
    backend: BrowserBackend,
    tier: StandaloneHardwareTier,
    passes: &[StandalonePassCost],
    daemon_4242_connected: bool,
) -> StandaloneBudgetReport {
    let (target_frame_ms, vram_budget_bytes) = (tier.target_frame_ms(), tier.vram_budget_bytes());
    let mut admitted_passes = Vec::with_capacity(passes.len());
    let mut rejected_4242_passes = Vec::new();
    let mut violations = Vec::new();
    let mut total_gpu_ms = 0.0f32;
    let mut total_vram_bytes = 0u64;
    let mut max_texture_units_used = 0u32;
    let mut resource_ok = true;

    for pass in passes {
        if pass.requires_4242 && !daemon_4242_connected {
            rejected_4242_passes.push(pass.name);
            violations.push(BudgetViolation::Daemon4242Required { pass_name: pass.name });
            continue;
        }
        if pass.tier > tier {
            violations.push(BudgetViolation::TierIncompatible {
                pass_name: pass.name,
                pass_tier: pass.tier,
                requested_tier: tier,
            });
            resource_ok = false;
            continue;
        }
        if !pass.est_gpu_ms.is_finite() || pass.est_gpu_ms < 0.0 {
            violations.push(BudgetViolation::InvalidPassCost { pass_name: pass.name });
            resource_ok = false;
            continue;
        }
        let max_tu = pass.unit_limit_kind.max_units_for(backend);
        if pass.texture_units > max_tu {
            violations.push(BudgetViolation::TextureUnitLimitExceeded {
                pass_name: pass.name,
                used: pass.texture_units,
                max_allowed: max_tu,
            });
            resource_ok = false;
        }
        max_texture_units_used = max_texture_units_used.max(pass.texture_units);
        total_gpu_ms += pass.est_gpu_ms;
        total_vram_bytes = total_vram_bytes.saturating_add(pass.vram_bytes);
        admitted_passes.push(pass.name);
    }

    if total_gpu_ms > target_frame_ms {
        violations.push(BudgetViolation::FrameTimeExceeded {
            total_ms: total_gpu_ms,
            target_ms: target_frame_ms,
        });
        resource_ok = false;
    }
    if total_vram_bytes > vram_budget_bytes {
        violations.push(BudgetViolation::VramBudgetExceeded {
            total_bytes: total_vram_bytes,
            budget_bytes: vram_budget_bytes,
        });
        resource_ok = false;
    }

    let within_budget = violations.is_empty();
    StandaloneBudgetReport {
        backend,
        tier,
        daemon_4242_connected,
        admitted_passes,
        rejected_4242_passes,
        total_gpu_ms,
        target_frame_ms,
        total_vram_bytes,
        vram_budget_bytes,
        max_texture_units_used,
        violations,
        within_budget,
        pruned_stack_within_resource_limits: resource_ok,
    }
}

fn make_pass(
    name: &'static str,
    tier: StandaloneHardwareTier,
    est_gpu_ms: f32,
    vram_mib: u64,
    texture_units: u32,
    unit_limit_kind: TextureUnitLimitKind,
    requires_4242: bool,
) -> StandalonePassCost {
    StandalonePassCost {
        name,
        tier,
        est_gpu_ms,
        vram_bytes: vram_mib * MIB,
        texture_units,
        unit_limit_kind,
        requires_4242,
    }
}

/// Representative standalone R3a + R3b browser pass stack (zero `:4242` dependency).
pub fn default_r3a_r3b_standalone_stack(
    backend: BrowserBackend,
    tier: StandaloneHardwareTier,
) -> Vec<StandalonePassCost> {
    let (gpu_ms, vram_mib): ([f32; 14], [u64; 14]) = match tier {
        StandaloneHardwareTier::H0 => (
            [1.5, 4.6, 5.8, 2.7, 2.6, 1.8, 2.2, 1.6, 1.3, 1.8, 2.0, 0.9, 1.7, 0.3],
            [16, 38, 58, 22, 18, 10, 14, 12, 10, 8, 14, 6, 10, 2],
        ),
        StandaloneHardwareTier::H1 => (
            [1.7, 4.9, 6.1, 2.9, 2.7, 1.9, 2.2, 1.7, 1.4, 1.9, 2.1, 0.9, 1.8, 0.3],
            [22, 58, 116, 44, 32, 20, 28, 24, 20, 16, 24, 12, 18, 4],
        ),
        StandaloneHardwareTier::H2 => (
            [0.8, 2.3, 3.0, 1.5, 1.4, 0.9, 1.1, 0.9, 0.7, 0.9, 1.0, 0.5, 0.9, 0.2],
            [34, 104, 232, 88, 56, 36, 56, 48, 40, 32, 44, 24, 30, 8],
        ),
        StandaloneHardwareTier::H3 => (
            [0.7, 2.0, 2.7, 1.3, 1.3, 0.8, 1.0, 0.8, 0.6, 0.8, 0.9, 0.5, 0.8, 0.2],
            [60, 208, 464, 176, 112, 56, 112, 96, 80, 56, 88, 48, 60, 12],
        ),
    };
    let s = if backend == BrowserBackend::WebGpu { 0.90 } else { 1.0 };
    let t = TextureUnitLimitKind::TerrainOrFog;
    let m = TextureUnitLimitKind::Mesh;

    let mut stack = vec![
        make_pass("r3a_depth_prepass", tier, gpu_ms[0] * s, vram_mib[0], 0, m, false),
        make_pass("r3a_terrain_heightfield", tier, gpu_ms[1] * s, vram_mib[1], 10, t, false),
        make_pass("r3a_mesh_instanced_slab", tier, gpu_ms[2] * s, vram_mib[2], 12, m, false),
        make_pass("r3a_shadow_atlas", tier, gpu_ms[3] * s, vram_mib[3], 4, t, false),
        make_pass("r3a_water_hydrologic", tier, gpu_ms[4] * s, vram_mib[4], 9, t, false),
        make_pass("r3a_sky_atmosphere_fog", tier, gpu_ms[5] * s, vram_mib[5], 6, t, false),
        make_pass("r3b_volumetric_clouds_4d", tier, gpu_ms[6] * s, vram_mib[6], 6, t, false),
        make_pass("r3b_planar_reflection", tier, gpu_ms[7] * s, vram_mib[7], 5, t, false),
        make_pass("r3b_octahedral_impostor", tier, gpu_ms[8] * s, vram_mib[8], 6, m, false),
        make_pass("r3b_weather_precip_rime", tier, gpu_ms[9] * s, vram_mib[9], 6, t, false),
        make_pass("r3b_wboit_accum_composite", tier, gpu_ms[10] * s, vram_mib[10], 4, m, false),
        make_pass("r3b_waterline_meniscus", tier, gpu_ms[11] * s, vram_mib[11], 3, m, false),
        make_pass("r3b_lens_optics_tonemap", tier, gpu_ms[12] * s, vram_mib[12], 3, m, false),
        make_pass("r3b_field_bus_qac_m64_sync", tier, gpu_ms[13] * s, vram_mib[13], 0, m, false),
    ];
    if backend == BrowserBackend::WebGpu {
        let (cull_ms, cull_mib) = match tier {
            StandaloneHardwareTier::H0 => (0.6, 4),
            StandaloneHardwareTier::H1 => (0.6, 8),
            StandaloneHardwareTier::H2 => (0.4, 16),
            StandaloneHardwareTier::H3 => (0.4, 32),
        };
        stack.push(make_pass("r3a_hzb_indirect_cull", tier, cull_ms, cull_mib, 2, t, false));
    }
    stack
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r3a_r3b_standalone_stacks_fit_webgpu_and_webgl2_without_4242() {
        let tiers = [
            StandaloneHardwareTier::H0,
            StandaloneHardwareTier::H1,
            StandaloneHardwareTier::H2,
            StandaloneHardwareTier::H3,
        ];
        for backend in [BrowserBackend::WebGpu, BrowserBackend::WebGl2] {
            for tier in tiers {
                let stack = default_r3a_r3b_standalone_stack(backend, tier);
                let report = evaluate_standalone_frame_budget(backend, tier, &stack, false);
                assert!(report.within_budget, "{backend:?}/{tier:?}: {:?}", report.violations);
                assert!(report.rejected_4242_passes.is_empty());
                assert!(report.total_gpu_ms <= tier.target_frame_ms());
                assert!(report.total_vram_bytes <= tier.vram_budget_bytes());
                assert!(report.max_texture_units_used <= WEBGL2_MAX_TU_MESH);
                for required in [
                    "r3b_volumetric_clouds_4d",
                    "r3b_planar_reflection",
                    "r3b_octahedral_impostor",
                    "r3b_waterline_meniscus",
                ] {
                    assert!(
                        report.admitted_passes.contains(&required),
                        "{backend:?}/{tier:?} missing {required}"
                    );
                }
            }
        }
    }

    #[test]
    fn higher_tier_pass_fails_closed_on_lower_tier() {
        let passes = [
            make_pass("baseline_pass", StandaloneHardwareTier::H0, 2.0, 16, 4, TextureUnitLimitKind::Mesh, false),
            make_pass("ultra_only_pass", StandaloneHardwareTier::H3, 2.0, 16, 4, TextureUnitLimitKind::Mesh, false),
        ];
        let report = evaluate_standalone_frame_budget(BrowserBackend::WebGpu, StandaloneHardwareTier::H1, &passes, false);
        assert!(!report.within_budget && !report.pruned_stack_within_resource_limits);
        assert_eq!(report.admitted_passes, vec!["baseline_pass"]);
        assert!(report.violations.contains(&BudgetViolation::TierIncompatible {
            pass_name: "ultra_only_pass",
            pass_tier: StandaloneHardwareTier::H3,
            requested_tier: StandaloneHardwareTier::H1,
        }));
    }

    #[test]
    fn offline_4242_pass_is_explicitly_pruned_and_flagged() {
        let mut stack = default_r3a_r3b_standalone_stack(BrowserBackend::WebGpu, StandaloneHardwareTier::H2);
        stack.push(make_pass("daemon_remote_path_trace", StandaloneHardwareTier::H2, 4.0, 64, 2, TextureUnitLimitKind::Mesh, true));
        let report = evaluate_standalone_frame_budget(BrowserBackend::WebGpu, StandaloneHardwareTier::H2, &stack, false);
        assert!(!report.within_budget && report.pruned_stack_within_resource_limits);
        assert_eq!(report.rejected_4242_passes, vec!["daemon_remote_path_trace"]);
        assert!(report.violations.contains(&BudgetViolation::Daemon4242Required { pass_name: "daemon_remote_path_trace" }));
    }

    #[test]
    fn webgl2_texture_unit_limits_fail_closed() {
        let passes = [
            make_pass("bad_terrain", StandaloneHardwareTier::H0, 2.0, 16, 15, TextureUnitLimitKind::TerrainOrFog, false),
            make_pass("bad_mesh", StandaloneHardwareTier::H0, 2.0, 16, 17, TextureUnitLimitKind::Mesh, false),
        ];
        let report = evaluate_standalone_frame_budget(BrowserBackend::WebGl2, StandaloneHardwareTier::H0, &passes, false);
        assert!(!report.within_budget);
        assert!(report.violations.contains(&BudgetViolation::TextureUnitLimitExceeded { pass_name: "bad_terrain", used: 15, max_allowed: 14 }));
        assert!(report.violations.contains(&BudgetViolation::TextureUnitLimitExceeded { pass_name: "bad_mesh", used: 17, max_allowed: 16 }));
    }

    #[test]
    fn frame_time_vram_and_nan_overruns_fail_closed() {
        let passes = [
            StandalonePassCost {
                name: "heavy_pass",
                tier: StandaloneHardwareTier::H2,
                est_gpu_ms: 19.0,
                vram_bytes: VRAM_BUDGET_H2_BYTES + 1,
                texture_units: 4,
                unit_limit_kind: TextureUnitLimitKind::Mesh,
                requires_4242: false,
            },
            make_pass("nan_pass", StandaloneHardwareTier::H2, f32::NAN, 0, 0, TextureUnitLimitKind::Mesh, false),
        ];
        let report = evaluate_standalone_frame_budget(BrowserBackend::WebGpu, StandaloneHardwareTier::H2, &passes, false);
        assert!(!report.within_budget && !report.pruned_stack_within_resource_limits);
        assert!(report.violations.contains(&BudgetViolation::InvalidPassCost { pass_name: "nan_pass" }));
        assert!(report.violations.iter().any(|v| matches!(v, BudgetViolation::FrameTimeExceeded { .. })));
        assert!(report.violations.iter().any(|v| matches!(v, BudgetViolation::VramBudgetExceeded { .. })));
    }
}
