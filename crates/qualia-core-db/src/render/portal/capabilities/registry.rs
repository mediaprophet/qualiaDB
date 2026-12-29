// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! IRI-addressed `RenderCapabilityRegistry` covering core passes, all 22 audited shaders,
//! procedural instancing, emissive roles, clouds, planar reflections, post-optics, NPR,
//! and hydrology (`ENF-08`).

use etalon_render::anvil_runtime::AnvilRuntimeProfile;
use etalon_render::shader_contracts::ShaderResourceIo;

use super::report::{
    CapabilityResolutionEntry, CapabilityResolutionReport, ResolutionOutcome,
};

pub const FX_IRI_BASE: &str = "https://ns.civics.au/render/fx#";

/// Maximum fallback hops allowed when resolving a capability chain (cycle guard).
pub const MAX_FALLBACK_DEPTH: usize = 8;

/// Runtime hardware and tier capabilities probed by the active player host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeHardwareCapabilities {
    pub anvil_tier: AnvilRuntimeProfile,
    pub has_compute: bool,
    pub has_storage_textures: bool,
    pub has_ray_query: bool,
}

impl RuntimeHardwareCapabilities {
    /// Conservative WebGL2 / `H0` profile (no compute, no storage textures, no ray query).
    pub const fn webgl2_h0() -> Self {
        Self {
            anvil_tier: AnvilRuntimeProfile::H0,
            has_compute: false,
            has_storage_textures: false,
            has_ray_query: false,
        }
    }

    /// Standard WebGPU desktop iGPU / `H2` profile (compute + storage textures, no ray query).
    pub const fn webgpu_h2() -> Self {
        Self {
            anvil_tier: AnvilRuntimeProfile::H2,
            has_compute: true,
            has_storage_textures: true,
            has_ray_query: false,
        }
    }

    /// High-end workstation / `H5` profile with hardware ray query.
    pub const fn workstation_h5() -> Self {
        Self {
            anvil_tier: AnvilRuntimeProfile::H5,
            has_compute: true,
            has_storage_textures: true,
            has_ray_query: true,
        }
    }
}

/// Static contract descriptor for one registered rendering capability IRI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderCapabilitySpec {
    pub iri: &'static str,
    pub min_anvil_tier: AnvilRuntimeProfile,
    pub requires_compute: bool,
    pub requires_storage_textures: bool,
    pub requires_ray_query: bool,
    pub fallback_iri: Option<&'static str>,
    pub resource_io: ShaderResourceIo,
}

impl RenderCapabilitySpec {
    /// Check whether `hw` satisfies this capability directly, returning the first failure reason.
    pub fn check_requirements(&self, hw: &RuntimeHardwareCapabilities) -> Result<(), &'static str> {
        if hw.anvil_tier < self.min_anvil_tier {
            return Err("anvil_tier_below_minimum");
        }
        if self.requires_compute && !hw.has_compute {
            return Err("compute_unavailable");
        }
        if self.requires_storage_textures && !hw.has_storage_textures {
            return Err("storage_textures_unavailable");
        }
        if self.requires_ray_query && !hw.has_ray_query {
            return Err("ray_query_unavailable");
        }
        Ok(())
    }
}

/// Authoritative registry of canonical `https://ns.civics.au/render/fx#*` capabilities.
#[derive(Clone, Debug)]
pub struct RenderCapabilityRegistry {
    specs: Vec<RenderCapabilitySpec>,
}

const fn cap(
    iri: &'static str,
    min_anvil_tier: AnvilRuntimeProfile,
    requires_compute: bool,
    requires_storage_textures: bool,
    requires_ray_query: bool,
    fallback_iri: Option<&'static str>,
    resource_io: ShaderResourceIo,
) -> RenderCapabilitySpec {
    RenderCapabilitySpec {
        iri,
        min_anvil_tier,
        requires_compute,
        requires_storage_textures,
        requires_ray_query,
        fallback_iri,
        resource_io,
    }
}

impl Default for RenderCapabilityRegistry {
    fn default() -> Self {
        Self::with_builtin_catalog()
    }
}

impl RenderCapabilityRegistry {
    pub fn new() -> Self {
        Self { specs: Vec::new() }
    }

    /// Construct a registry seeded with all core passes, the 22 audited shaders, procedural
    /// instancing, emissive roles, clouds, planar reflections, post-optics, NPR, and hydrology.
    pub fn with_builtin_catalog() -> Self {
        use AnvilRuntimeProfile as T;
        use ShaderResourceIo as Io;
        let specs = vec![
            // --- Core passes ---
            cap("https://ns.civics.au/render/fx#forward-pbr", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#shadow-csm", T::H0, false, false, false, None, Io::GraphicsReadOnly),
            cap("https://ns.civics.au/render/fx#ao-gtao", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#ao-ssao"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#ao-ssao", T::H1, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#ibl-cubemap", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#bloom-hdr", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#taa-resolve", T::H1, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#holographic-10d", T::H0, false, false, false, None, Io::GraphicsReadOnly),
            cap("https://ns.civics.au/render/fx#diegetic-quad", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#msdf-overlay", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            // --- 22 Audited etalon-render shaders ---
            cap("https://ns.civics.au/render/fx#swe-solver", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#hydrologic-optics"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#precipitation", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#sggx-microflake", T::H0, false, false, false, None, Io::LibraryPure),
            cap("https://ns.civics.au/render/fx#epistemic-lens", T::H0, false, false, false, None, Io::GraphicsReadOnly),
            cap("https://ns.civics.au/render/fx#acoustic-voxel-cone", T::H3, true, true, false, None, Io::ComputeVolumetricRead),
            cap("https://ns.civics.au/render/fx#surfel-instanced", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#slab-mesh"), Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#deferred-resolve", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#forward-pbr"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#vbd-spatial-filter", T::H3, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#foliage-lod", T::H2, true, false, false, Some("https://ns.civics.au/render/fx#procedural-instancing-webgl2-cache"), Io::ComputeIndirectEmit),
            cap("https://ns.civics.au/render/fx#instance-cull-indirect", T::H2, true, false, false, Some("https://ns.civics.au/render/fx#procedural-instancing-webgl2-cache"), Io::ComputeIndirectEmit),
            cap("https://ns.civics.au/render/fx#temporal-warp", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#taa-resolve"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#thermal-emf", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#spectral-cmf", T::H0, false, false, false, None, Io::LibraryPure),
            cap("https://ns.civics.au/render/fx#tile-compaction", T::H2, true, false, false, None, Io::ComputeIndirectEmit),
            cap("https://ns.civics.au/render/fx#emf-volumetric", T::H1, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#emf-opponent-decode", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#sauvola-retinex", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#fourier-mellin-sync", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#tps-dewarp-d4", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#huber-scratch-erasure", T::H2, true, false, false, None, Io::ComputeBufferTransform),
            cap("https://ns.civics.au/render/fx#tensor-projector", T::H1, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#slab-mesh", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            // --- Procedural instancing ---
            cap("https://ns.civics.au/render/fx#procedural-scatter", T::H2, true, false, false, Some("https://ns.civics.au/render/fx#procedural-instancing-webgl2-cache"), Io::ComputeIndirectEmit),
            cap("https://ns.civics.au/render/fx#procedural-instancing-webgpu", T::H2, true, false, false, Some("https://ns.civics.au/render/fx#procedural-instancing-webgl2-cache"), Io::ComputeIndirectEmit),
            cap("https://ns.civics.au/render/fx#procedural-instancing-webgl2-cache", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            // --- Emissive roles (Decision #6 default = appearance-only) ---
            cap("https://ns.civics.au/render/fx#emissive-appearance-only", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#emissive-direct-ltc", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#emissive-appearance-only"), Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#emissive-gi-only", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#emissive-appearance-only"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#emissive-full-coupled", T::H3, true, true, false, Some("https://ns.civics.au/render/fx#emissive-direct-ltc"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#emissive-megalights", T::H4, true, true, true, Some("https://ns.civics.au/render/fx#emissive-direct-ltc"), Io::ComputeImageFilter),
            // --- Clouds & atmosphere ---
            cap("https://ns.civics.au/render/fx#volumetric-clouds-4d", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#sky-2d-domain-clouds"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#sky-2d-domain-clouds", T::H0, false, false, false, None, Io::GraphicsReadOnly),
            cap("https://ns.civics.au/render/fx#froxel-volumetric-fog", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#sky-2d-domain-clouds"), Io::ComputeImageFilter),
            // --- Reflections ---
            cap("https://ns.civics.au/render/fx#planar-reflections", T::H2, false, false, false, Some("https://ns.civics.au/render/fx#ssr-hiz"), Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#ssr-hiz", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#ibl-cubemap"), Io::GraphicsReadSampled),
            // --- Post-optics ---
            cap("https://ns.civics.au/render/fx#post-optics-stack", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#bloom-hdr"), Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#temporal-reactive-mask", T::H1, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#auto-exposure-histogram", T::H2, true, false, false, Some("https://ns.civics.au/render/fx#post-optics-stack"), Io::ComputeBufferTransform),
            // --- Stylized / Cartoon NPR ---
            cap("https://ns.civics.au/render/fx#npr-cel-ramp", T::H0, false, false, false, None, Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#npr-ink-outline", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#npr-cel-ramp"), Io::GraphicsReadSampled),
            cap("https://ns.civics.au/render/fx#npr-hatching", T::H1, false, false, false, Some("https://ns.civics.au/render/fx#npr-cel-ramp"), Io::GraphicsReadSampled),
            // --- Hydrology ---
            cap("https://ns.civics.au/render/fx#ocean-fft", T::H2, true, true, false, Some("https://ns.civics.au/render/fx#hydrologic-optics"), Io::ComputeImageFilter),
            cap("https://ns.civics.au/render/fx#hydrologic-optics", T::H0, false, false, false, None, Io::GraphicsReadSampled),
        ];
        Self { specs }
    }

    /// Register or replace a capability spec by IRI.
    pub fn register(&mut self, spec: RenderCapabilitySpec) {
        if let Some(existing) = self.specs.iter_mut().find(|s| s.iri == spec.iri) {
            *existing = spec;
        } else {
            self.specs.push(spec);
        }
    }

    pub fn get(&self, iri: &str) -> Option<&RenderCapabilitySpec> {
        self.specs.iter().find(|s| s.iri == iri)
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &RenderCapabilitySpec> {
        self.specs.iter()
    }

    /// Deterministically resolve all requested IRIs against `hw`, producing an honest
    /// `CapabilityResolutionReport` with zero silent drops.
    pub fn resolve(
        &self,
        requested_iris: &[&str],
        hw: &RuntimeHardwareCapabilities,
    ) -> CapabilityResolutionReport {
        let mut report = CapabilityResolutionReport::new(
            hw.anvil_tier,
            hw.has_compute,
            hw.has_storage_textures,
            hw.has_ray_query,
        );
        for &iri in requested_iris {
            report.push(self.resolve_one(iri, hw));
        }
        report
    }

    fn resolve_one(
        &self,
        requested_iri: &str,
        hw: &RuntimeHardwareCapabilities,
    ) -> CapabilityResolutionEntry {
        let Some(first) = self.get(requested_iri) else {
            return CapabilityResolutionEntry {
                requested_iri: requested_iri.to_owned(),
                outcome: ResolutionOutcome::Pruned,
                resolved_iri: None,
                fallback_depth: 0,
                reason: "unknown_capability_iri".to_owned(),
            };
        };

        let first_err = match first.check_requirements(hw) {
            Ok(()) => {
                return CapabilityResolutionEntry {
                    requested_iri: requested_iri.to_owned(),
                    outcome: ResolutionOutcome::Resolved,
                    resolved_iri: Some(first.iri.to_owned()),
                    fallback_depth: 0,
                    reason: "satisfied".to_owned(),
                };
            }
            Err(reason) => reason,
        };

        let mut visited: Vec<&str> = Vec::with_capacity(MAX_FALLBACK_DEPTH + 1);
        visited.push(first.iri);
        let mut next_iri = first.fallback_iri;
        let mut depth: u8 = 0;

        while let Some(candidate_iri) = next_iri {
            if visited.contains(&candidate_iri) || usize::from(depth) >= MAX_FALLBACK_DEPTH {
                return CapabilityResolutionEntry {
                    requested_iri: requested_iri.to_owned(),
                    outcome: ResolutionOutcome::Pruned,
                    resolved_iri: None,
                    fallback_depth: depth,
                    reason: format!("{first_err}: fallback_cycle_or_depth_limit"),
                };
            }
            let Some(candidate) = self.get(candidate_iri) else {
                return CapabilityResolutionEntry {
                    requested_iri: requested_iri.to_owned(),
                    outcome: ResolutionOutcome::Pruned,
                    resolved_iri: None,
                    fallback_depth: depth,
                    reason: format!("{first_err}: missing_fallback({candidate_iri})"),
                };
            };
            visited.push(candidate.iri);
            depth += 1;
            if candidate.check_requirements(hw).is_ok() {
                return CapabilityResolutionEntry {
                    requested_iri: requested_iri.to_owned(),
                    outcome: ResolutionOutcome::Fallback,
                    resolved_iri: Some(candidate.iri.to_owned()),
                    fallback_depth: depth,
                    reason: format!("{first_err} -> {}", candidate.iri),
                };
            }
            next_iri = candidate.fallback_iri;
        }

        CapabilityResolutionEntry {
            requested_iri: requested_iri.to_owned(),
            outcome: ResolutionOutcome::Pruned,
            resolved_iri: None,
            fallback_depth: depth,
            reason: format!("{first_err}: no_fallback"),
        }
    }
}
