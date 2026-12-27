// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! `QualiaPortal` pass-throughs for Wave 2 GPU scatter, indirect slab culling, and ID-returning LRU eviction.

use super::QualiaPortal;
use crate::render::gpu::{
    BiomeWindUniformGpu, GrassScatterConfig, SlabAssetInput, SlabInstanceInput,
};

impl QualiaPortal {
    /// Evicts unpinned LRU slots until `target_bytes` are freed, drops their GPU/WebGL2 buffers,
    /// and returns `(bytes_freed, evicted_slot_ids)` so host residency trackers stay consistent.
    pub fn evict_lru_slots_with_ids(&mut self, target_bytes: u64) -> (u64, Vec<String>) {
        let (freed, evicted_ids) = self.slot_residency.evict_lru_with_ids(target_bytes);
        if !evicted_ids.is_empty() {
            self.flush_dirty_slots_to_gpu();
        }
        (freed, evicted_ids)
    }

    /// Configures GPU-driven terrain-grounded Bézier grass scatter (`biome_grass.wgsl`).
    /// No-ops cleanly (`Ok(())`) on non-compute WebGL2 / pre-GPU contexts.
    #[allow(clippy::too_many_arguments)]
    pub fn set_biome_grass_scatter(
        &mut self,
        terrain_samples: &[[f32; 4]],
        grid_dim: (u32, u32),
        min_xz: [f32; 2],
        max_xz: [f32; 2],
        config: GrassScatterConfig,
        wind: BiomeWindUniformGpu,
    ) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            self.adopt_pending_gpu();
            if let Some(gpu) = self.gpu.as_mut() {
                return gpu.set_biome_grass_scatter(
                    terrain_samples,
                    grid_dim,
                    min_xz,
                    max_xz,
                    config,
                    wind,
                );
            }
            return Ok(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (terrain_samples, grid_dim, min_xz, max_xz, config, wind);
            Ok(())
        }
    }

    /// Clears GPU/CPU biome grass scatter state.
    pub fn clear_biome_grass(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.clear_biome_grass();
        }
    }

    /// Uploads a multi-LOD mesh asset into `PortalGpu`'s `MeshSlabArenaGpu`.
    /// Returns `Err` when no compute-capable GPU device is active.
    pub fn upload_slab_mesh(&mut self, asset: &SlabAssetInput) -> Result<u32, String> {
        #[cfg(target_arch = "wasm32")]
        {
            self.adopt_pending_gpu();
            let gpu = self
                .gpu
                .as_mut()
                .ok_or_else(|| "compute GPU unavailable for MeshSlabArenaGpu".to_string())?;
            return gpu.upload_slab_mesh(asset);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = asset;
            Err("compute GPU unavailable on non-wasm32 QualiaPortal".to_string())
        }
    }

    /// Uploads instances evaluated by `SlabIndirectCullGpu`. No-ops on WebGL2 / pre-GPU contexts.
    pub fn set_slab_instances(&mut self, instances: &[SlabInstanceInput]) {
        #[cfg(target_arch = "wasm32")]
        {
            self.adopt_pending_gpu();
            if let Some(gpu) = self.gpu.as_mut() {
                gpu.set_slab_instances(instances);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = instances;
        }
    }

    /// Clears `SlabIndirectCullGpu` state and arena allocations.
    pub fn clear_slab(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.clear_slab();
        }
    }
}
