//! Q42 volume integration for the 10D tensor system.
//!
//! This module keeps runtime tensor storage and query execution zero-heap by
//! requiring callers to supply backing slices and output buffers.

use core::ops::ControlFlow;

use super::Tensor10D;
use qualia_core_types::NQuin;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TensorVolumeError {
    MismatchedStorage,
    StorageCapacityExceeded,
    OutputBufferFull,
}

/// Tensor metadata that can be stored alongside NQuin data.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TensorMetadata {
    /// 10D tensor coordinates for this NQuin.
    pub tensor: Tensor10D,
    /// Whether this NQuin has associated tensor data.
    pub has_tensor: bool,
    /// Tensor data version.
    pub tensor_version: u32,
}

impl Default for TensorMetadata {
    /// No tensor data: zeroed coordinates, `has_tensor = false`,
    /// version 1.
    fn default() -> Self {
        Self {
            tensor: Tensor10D::default(),
            has_tensor: false,
            tensor_version: 1,
        }
    }
}

impl TensorMetadata {
    /// Create tensor metadata from NQuin and tensor coordinates.
    pub fn from_nquin_and_tensor(_nquin: &NQuin, tensor: Tensor10D) -> Self {
        Self {
            tensor,
            has_tensor: true,
            tensor_version: 1,
        }
    }

    /// Create tensor metadata from NQuin only (no tensor coordinates yet).
    pub fn from_nquin_only(_nquin: &NQuin) -> Self {
        Self {
            tensor: Tensor10D::default(),
            has_tensor: false,
            tensor_version: 1,
        }
    }
}

/// Lightweight entry view used by zero-heap query APIs.
#[derive(Debug, Clone, Copy)]
pub struct TensorizedEntry<'a> {
    pub nquin: &'a NQuin,
    pub metadata: &'a TensorMetadata,
}

/// Convert NQuin to Tensor10D using semantic mapping.
impl Tensor10D {
    /// Convert NQuin to Tensor10D using semantic mapping.
    pub fn from_nquin(nquin: &NQuin) -> Self {
        let q = Self::extract_quantum_context(nquin);
        let v = Self::extract_topological_class(nquin);
        let w = Self::extract_manifold_index(nquin);
        let (x, y, z) = Self::extract_semantic_coordinates(nquin);
        let t = Self::extract_temporal_state(nquin);
        let (alpha, mu, sigma) = Self::extract_spectral_payload(nquin);

        Tensor10D::new(q, v, w, x, y, z, t, alpha, mu, sigma)
    }

    /// Normalized hyperbolic log-sum-exp distance subtracting $\ln(3)$ so $d(x, x) = 0.0$ (Packet OCS-13).
    #[inline]
    pub fn normalized_hyperbolic_distance(&self, other: &Self) -> f32 {
        let dx = (self.x - other.x).abs();
        let dy = (self.y - other.y).abs();
        let dz = (self.z - other.z).abs();
        let max_d = dx.max(dy).max(dz);
        let lse = max_d + ((dx - max_d).exp() + (dy - max_d).exp() + (dz - max_d).exp()).ln();
        (lse - core::f32::consts::LN_2 - (1.5_f32).ln()).max(0.0)
    }

    /// Full 10D distance with normalized log-sum-exp branch for hyperbolic topology (`v == 2`)
    /// so that $d(x, x) = 0.0$ across all topological classes (Packet OCS-13).
    #[inline]
    pub fn normalized_full_distance(&self, other: &Self) -> f32 {
        if self.v as u32 == 2 {
            self.normalized_hyperbolic_distance(other)
        } else {
            self.full_distance(other)
        }
    }

    /// Whether this tensor represents an empirically anchored / collapsed entity ($q < 1.0$) (Packet OCS-13).
    #[inline]
    pub fn is_empirically_collapsible(&self) -> bool {
        self.q < 1.0
    }

    /// Extract quantum context from NQuin metadata and predicate modality.
    /// q = 0.0: Collapsed Ground Truth; q > 0.0: Parallel epistemic contexts.
    fn extract_quantum_context(nquin: &NQuin) -> f32 {
        let q_index = ((nquin.metadata >> 24) & 0xFF) as f32;
        if q_index > 0.0 {
            q_index
        } else {
            let opcode = (nquin.predicate & 0xFF) as u8;
            if (0x20..=0x22).contains(&opcode) {
                // Epistemic modality active -> non-zero quantum context
                1.0
            } else if opcode == 0x55 {
                // OP_ELEMENT_COLLAPSE: low nibble of metadata encodes GroundingStatus
                // (0 = EmpiricallyAnchored -> 0.0, 1..=3 -> uncollapsed narrative realm >= 1.0)
                (nquin.metadata & 0x0F) as f32
            } else {
                0.0
            }
        }
    }

    /// Extract topological class from NQuin metadata routing lane and object tag.
    /// v = 0: Euclidean (Passthrough), v = 1: Cyclic/Toroidal (Commons),
    /// v = 2: Hyperbolic/Tree (Bilateral), v = 3: Boundary Cliques (Spatial).
    fn extract_topological_class(nquin: &NQuin) -> f32 {
        // Universal Quin bit layout: metadata [61..62] stores PermissiveRoutingLane
        let routing_lane = (nquin.metadata >> 61) & 0x03;
        routing_lane as f32
    }

    /// Extract manifold index from NQuin predicate modality and context tags.
    /// w = 0: Medical, w = 1: Legal, w = 2: Personal, w = 3: Environmental, w = 4: Socioeconomic.
    fn extract_manifold_index(nquin: &NQuin) -> f32 {
        let opcode = (nquin.predicate & 0xFF) as u8;
        if (0x10..=0x12).contains(&opcode) {
            // Deontic logic / normative contracts -> Legal
            super::manifold::ManifoldDomain::Legal.to_index()
        } else if (0x20..=0x32).contains(&opcode) {
            // Epistemic / paraconsistent -> Personal
            super::manifold::ManifoldDomain::Personal.to_index()
        } else if (0x40..=0x44).contains(&opcode) {
            // LTL / temporal traces -> Environmental
            super::manifold::ManifoldDomain::Environmental.to_index()
        } else {
            // Decode domain tag from context bits [52..55] modulo 5
            let tag = ((nquin.context >> 52) & 0x07) as f32;
            if tag < 5.0 {
                tag
            } else {
                super::manifold::ManifoldDomain::Medical.to_index()
            }
        }
    }

    /// Extract semantic coordinates from NQuin object field.
    fn extract_semantic_coordinates(nquin: &NQuin) -> (f32, f32, f32) {
        super::bake_pipeline::semantic_xyz_from_nquin(nquin)
    }

    /// Extract temporal state from NQuin metadata Lamport clock.
    fn extract_temporal_state(nquin: &NQuin) -> f32 {
        let clock = nquin.metadata >> 32;
        clock as f32
    }

    /// Extract spectral payload from NQuin metadata.
    fn extract_spectral_payload(nquin: &NQuin) -> (f32, f32, f32) {
        let payload = nquin.metadata & 0xFFFF_FFFF;
        let alpha = (payload & 0xFF) as f32 / 255.0;
        let mu = ((payload >> 8) & 0xFF) as f32 / 255.0;
        let sigma = ((payload >> 16) & 0xFF) as f32 / 255.0;
        (alpha, mu, sigma)
    }
}

/// Volume-level tensor configuration.
#[repr(C)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TensorVolumeConfig {
    /// Enable 10D tensor operations.
    pub tensor_enabled: bool,
    /// Default manifold index for new NQuins.
    pub default_manifold: f32,
    /// Default topological class for new NQuins.
    pub default_topology: f32,
    /// Tensor version for this volume.
    pub tensor_version: u32,
}

impl Default for TensorVolumeConfig {
    /// Tensor operations enabled, manifold/topology defaults 0.0,
    /// version 1.
    fn default() -> Self {
        Self {
            tensor_enabled: true,
            default_manifold: 0.0,
            default_topology: 0.0,
            tensor_version: 1,
        }
    }
}

/// Zero-heap tensor volume backed by caller-owned storage.
pub struct Q42TensorVolume<'a> {
    nquins: &'a mut [NQuin],
    tensor_metadata: &'a mut [TensorMetadata],
    len: usize,
    volume_config: TensorVolumeConfig,
}

/// Immutable zero-heap tensor query view.
#[derive(Debug)]
pub struct Q42TensorView<'a> {
    nquins: &'a [NQuin],
    tensor_metadata: &'a [TensorMetadata],
    volume_config: &'a TensorVolumeConfig,
}

impl<'a> Q42TensorVolume<'a> {
    /// Create a new tensor volume over caller-supplied storage.
    pub fn new(
        nquins: &'a mut [NQuin],
        tensor_metadata: &'a mut [TensorMetadata],
    ) -> Result<Self, TensorVolumeError> {
        Self::with_config(nquins, tensor_metadata, TensorVolumeConfig::default())
    }

    /// Create a new tensor volume with specific configuration.
    pub fn with_config(
        nquins: &'a mut [NQuin],
        tensor_metadata: &'a mut [TensorMetadata],
        config: TensorVolumeConfig,
    ) -> Result<Self, TensorVolumeError> {
        if nquins.len() != tensor_metadata.len() {
            return Err(TensorVolumeError::MismatchedStorage);
        }

        Ok(Self {
            nquins,
            tensor_metadata,
            len: 0,
            volume_config: config,
        })
    }

    /// Borrow this volume as a zero-heap query view.
    pub fn as_view(&self) -> Q42TensorView<'_> {
        Q42TensorView {
            nquins: &self.nquins[..self.len],
            tensor_metadata: &self.tensor_metadata[..self.len],
            volume_config: &self.volume_config,
        }
    }

    /// Add an NQuin to the volume with tensor coordinates.
    pub fn add_nquin_with_tensor(
        &mut self,
        nquin: NQuin,
        tensor: Tensor10D,
    ) -> Result<usize, TensorVolumeError> {
        if self.len >= self.nquins.len() {
            return Err(TensorVolumeError::StorageCapacityExceeded);
        }

        self.nquins[self.len] = nquin;
        self.tensor_metadata[self.len] =
            TensorMetadata::from_nquin_and_tensor(&self.nquins[self.len], tensor);
        self.len += 1;
        Ok(self.len)
    }

    /// Add an NQuin to the volume without tensor coordinates.
    pub fn add_nquin(&mut self, nquin: NQuin) -> Result<usize, TensorVolumeError> {
        if self.len >= self.nquins.len() {
            return Err(TensorVolumeError::StorageCapacityExceeded);
        }

        self.nquins[self.len] = nquin;
        self.tensor_metadata[self.len] = TensorMetadata::from_nquin_only(&self.nquins[self.len]);
        self.len += 1;
        Ok(self.len)
    }

    /// Reset the used prefix and scrub old entries.
    pub fn clear(&mut self) {
        for index in 0..self.len {
            self.nquins[index] = NQuin::default();
            self.tensor_metadata[index] = TensorMetadata::default();
        }
        self.len = 0;
    }

    /// Get tensor metadata for an NQuin by index.
    pub fn get_tensor_metadata(&self, index: usize) -> Option<&TensorMetadata> {
        self.tensor_metadata.get(index).filter(|_| index < self.len)
    }

    /// The volume's tensor configuration.
    pub fn config(&self) -> &TensorVolumeConfig {
        &self.volume_config
    }

    /// Replace the volume configuration.
    pub fn update_config(&mut self, config: TensorVolumeConfig) {
        self.volume_config = config;
    }

    /// Number of live entries (≤ `capacity`).
    pub fn len(&self) -> usize {
        self.len
    }

    /// Total slots in the caller-owned backing storage.
    pub fn capacity(&self) -> usize {
        self.nquins.len()
    }

    /// `true` when no entries are stored.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entries whose metadata carries tensor coordinates.
    pub fn tensor_count(&self) -> usize {
        self.as_view().tensor_count()
    }

    /// Copy every tensorized `(NQuin, metadata)` pair into `out`;
    /// `OutputBufferFull` when `out` can't hold all of them.
    /// Delegates to the view.
    pub fn get_tensorized_nquins_into<'b>(
        &'b self,
        out: &mut [TensorizedEntry<'b>],
    ) -> Result<usize, TensorVolumeError> {
        self.as_view().get_tensorized_nquins_into(out)
    }

    /// Copy only empirically anchored / collapsible entries ($q < 1.0$) into `out`,
    /// leaving counterfactual or narrative realm entries ($q \ge 1.0$) uncollapsed (Packet OCS-13).
    pub fn collapse_empirically_anchored_into<'b>(
        &'b self,
        out: &mut [TensorizedEntry<'b>],
    ) -> Result<usize, TensorVolumeError> {
        self.as_view().collapse_empirically_anchored_into(out)
    }

    /// Zero-allocation variant of `get_tensorized_nquins_into` —
    /// `on_entry` per tensorized pair, `Break` to stop early.
    pub fn visit_tensorized_nquins<F>(&self, on_entry: F) -> Result<(), TensorVolumeError>
    where
        F: FnMut(TensorizedEntry<'_>) -> ControlFlow<()>,
    {
        self.as_view().visit_tensorized_nquins(on_entry)
    }

    /// Indices of entries within `max_distance` of `query` in 10D
    /// (full-distance metric) written to `out`. Delegates to the view.
    pub fn tensor_search_into(
        &self,
        query: &Tensor10D,
        max_distance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.as_view().tensor_search_into(query, max_distance, out)
    }

    /// Zero-allocation variant of `tensor_search_into` — `on_match`
    /// per index, `Break` to stop early.
    pub fn visit_tensor_search<F>(
        &self,
        query: &Tensor10D,
        max_distance: f32,
        on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        self.as_view()
            .visit_tensor_search(query, max_distance, on_match)
    }

    /// Indices whose tensor `t` coordinate is within `tolerance` of
    /// `target_t` written to `out`. Delegates to the view.
    pub fn temporal_query_into(
        &self,
        target_t: f32,
        tolerance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.as_view().temporal_query_into(target_t, tolerance, out)
    }

    /// Zero-allocation variant of `temporal_query_into` — `on_match`
    /// per index, `Break` to stop early.
    pub fn visit_temporal_query<F>(
        &self,
        target_t: f32,
        tolerance: f32,
        on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        self.as_view()
            .visit_temporal_query(target_t, tolerance, on_match)
    }

    /// Indices matching manifold coordinate `target_w` within
    /// `max_distance` (see `manifold_matches`) written to `out`.
    /// Delegates to the view.
    pub fn manifold_query_into(
        &self,
        target_w: f32,
        max_distance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.as_view()
            .manifold_query_into(target_w, max_distance, out)
    }

    /// Zero-allocation variant of `manifold_query_into` — `on_match`
    /// per index, `Break` to stop early.
    pub fn visit_manifold_query<F>(
        &self,
        target_w: f32,
        max_distance: f32,
        on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        self.as_view()
            .visit_manifold_query(target_w, max_distance, on_match)
    }
}

impl<'a> Q42TensorView<'a> {
    /// Borrowed view over parallel `nquins`/`tensor_metadata` slices
    /// plus the volume config; `MismatchedStorage` on length mismatch.
    pub fn new(
        nquins: &'a [NQuin],
        tensor_metadata: &'a [TensorMetadata],
        volume_config: &'a TensorVolumeConfig,
    ) -> Result<Self, TensorVolumeError> {
        if nquins.len() != tensor_metadata.len() {
            return Err(TensorVolumeError::MismatchedStorage);
        }

        Ok(Self {
            nquins,
            tensor_metadata,
            volume_config,
        })
    }

    /// The view's borrowed tensor configuration.
    pub fn config(&self) -> &'a TensorVolumeConfig {
        self.volume_config
    }

    /// Total entries in the view (all NQuins, tensorized or not).
    pub fn len(&self) -> usize {
        self.nquins.len()
    }

    /// `true` when the view holds no entries.
    pub fn is_empty(&self) -> bool {
        self.nquins.is_empty()
    }

    /// Entries whose metadata carries tensor coordinates.
    pub fn tensor_count(&self) -> usize {
        self.tensor_metadata.iter().filter(|m| m.has_tensor).count()
    }

    /// Copy every tensorized `(NQuin, metadata)` pair into `out`;
    /// `OutputBufferFull` when `out` can't hold all of them.
    pub fn get_tensorized_nquins_into(
        &self,
        out: &mut [TensorizedEntry<'a>],
    ) -> Result<usize, TensorVolumeError> {
        let mut written = 0;

        self.visit_tensorized_nquins(|entry| {
            if written >= out.len() {
                return ControlFlow::Break(());
            }

            out[written] = entry;
            written += 1;
            ControlFlow::Continue(())
        })?;

        if written < self.tensor_count() {
            return Err(TensorVolumeError::OutputBufferFull);
        }

        Ok(written)
    }

    /// Granular collapse operator $\hat{\mathcal{C}}$ on a zero-heap tensor view (Packet OCS-13):
    /// writes only empirically anchored entries (`has_tensor && tensor.q < 1.0`) into `out`,
    /// preserving counterfactual / narrative entries (`tensor.q >= 1.0`) uncollapsed.
    pub fn collapse_empirically_anchored_into(
        &self,
        out: &mut [TensorizedEntry<'a>],
    ) -> Result<usize, TensorVolumeError> {
        let collapsible_total = self
            .tensor_metadata
            .iter()
            .filter(|m| m.has_tensor && m.tensor.is_empirically_collapsible())
            .count();

        let mut written = 0;
        self.visit_tensorized_nquins(|entry| {
            if !entry.metadata.tensor.is_empirically_collapsible() {
                return ControlFlow::Continue(());
            }
            if written >= out.len() {
                return ControlFlow::Break(());
            }
            out[written] = entry;
            written += 1;
            ControlFlow::Continue(())
        })?;

        if written < collapsible_total {
            return Err(TensorVolumeError::OutputBufferFull);
        }
        Ok(written)
    }

    /// Iterate tensorized entries (`has_tensor`), calling `on_entry`
    /// per pair; `Break` stops early. Zero-allocation query path.
    pub fn visit_tensorized_nquins<F>(&self, mut on_entry: F) -> Result<(), TensorVolumeError>
    where
        F: FnMut(TensorizedEntry<'a>) -> ControlFlow<()>,
    {
        for (nquin, metadata) in self.nquins.iter().zip(self.tensor_metadata.iter()) {
            if !metadata.has_tensor {
                continue;
            }

            if let ControlFlow::Break(()) = on_entry(TensorizedEntry { nquin, metadata }) {
                break;
            }
        }

        Ok(())
    }

    /// Indices of tensorized entries within `max_distance` of `query`
    /// in the 10D normalized full-distance metric written to `out`;
    /// `OutputBufferFull` on overflow.
    pub fn tensor_search_into(
        &self,
        query: &Tensor10D,
        max_distance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.collect_matching_indices_into(out, |metadata| {
            metadata.has_tensor && query.normalized_full_distance(&metadata.tensor) <= max_distance
        })
    }

    /// Zero-allocation variant of `tensor_search_into` — `on_match`
    /// per matching index, `Break` to stop early.
    pub fn visit_tensor_search<F>(
        &self,
        query: &Tensor10D,
        max_distance: f32,
        mut on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        for (index, metadata) in self.tensor_metadata.iter().enumerate() {
            if metadata.has_tensor
                && query.normalized_full_distance(&metadata.tensor) <= max_distance
            {
                if let ControlFlow::Break(()) = on_match(index) {
                    break;
                }
            }
        }

        Ok(())
    }

    /// Indices whose tensor `t` coordinate is within `tolerance` of
    /// `target_t` written to `out`; `OutputBufferFull` on overflow.
    pub fn temporal_query_into(
        &self,
        target_t: f32,
        tolerance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.collect_matching_indices_into(out, |metadata| {
            metadata.has_tensor && (metadata.tensor.t - target_t).abs() <= tolerance
        })
    }

    /// Zero-allocation variant of `temporal_query_into` — `on_match`
    /// per matching index, `Break` to stop early.
    pub fn visit_temporal_query<F>(
        &self,
        target_t: f32,
        tolerance: f32,
        mut on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        for (index, metadata) in self.tensor_metadata.iter().enumerate() {
            if metadata.has_tensor && (metadata.tensor.t - target_t).abs() <= tolerance {
                if let ControlFlow::Break(()) = on_match(index) {
                    break;
                }
            }
        }

        Ok(())
    }

    /// Indices matching manifold coordinate `target_w` within
    /// `max_distance` (see `manifold_matches`) written to `out`;
    /// `OutputBufferFull` on overflow.
    pub fn manifold_query_into(
        &self,
        target_w: f32,
        max_distance: f32,
        out: &mut [usize],
    ) -> Result<usize, TensorVolumeError> {
        self.collect_matching_indices_into(out, |metadata| {
            manifold_matches(metadata, target_w, max_distance)
        })
    }

    /// Zero-allocation variant of `manifold_query_into` — `on_match`
    /// per matching index, `Break` to stop early.
    pub fn visit_manifold_query<F>(
        &self,
        target_w: f32,
        max_distance: f32,
        mut on_match: F,
    ) -> Result<(), TensorVolumeError>
    where
        F: FnMut(usize) -> ControlFlow<()>,
    {
        for (index, metadata) in self.tensor_metadata.iter().enumerate() {
            if manifold_matches(metadata, target_w, max_distance) {
                if let ControlFlow::Break(()) = on_match(index) {
                    break;
                }
            }
        }

        Ok(())
    }

    /// Shared collector behind the `*_into` queries — writes indices
    /// satisfying `predicate` to `out`, `OutputBufferFull` on overflow.
    fn collect_matching_indices_into<F>(
        &self,
        out: &mut [usize],
        mut predicate: F,
    ) -> Result<usize, TensorVolumeError>
    where
        F: FnMut(&TensorMetadata) -> bool,
    {
        let mut written = 0;

        for (index, metadata) in self.tensor_metadata.iter().enumerate() {
            if !predicate(metadata) {
                continue;
            }

            if written >= out.len() {
                return Err(TensorVolumeError::OutputBufferFull);
            }

            out[written] = index;
            written += 1;
        }

        Ok(written)
    }
}

/// Manifold query predicate: entry must be tensorized, within a
/// hardcoded 0.1 neighbourhood of `target_w` on the w axis, then within
/// `max_distance` in the full 10D metric (w substituted by `target_w`).
fn manifold_matches(metadata: &TensorMetadata, target_w: f32, max_distance: f32) -> bool {
    if !metadata.has_tensor {
        return false;
    }

    let w_diff = (metadata.tensor.w - target_w).abs();
    if w_diff > 0.1 {
        return false;
    }

    let query = Tensor10D::new(
        0.0,
        metadata.tensor.v,
        target_w,
        metadata.tensor.x,
        metadata.tensor.y,
        metadata.tensor.z,
        metadata.tensor.t,
        metadata.tensor.alpha,
        metadata.tensor.mu,
        metadata.tensor.sigma,
    );

    query.spatial_distance(&metadata.tensor) <= max_distance
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tensor_volume_creation() {
        let mut nquins = [NQuin::default(); 4];
        let mut metadata = [TensorMetadata::default(); 4];
        let volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();
        assert!(volume.is_empty());
        assert_eq!(volume.len(), 0);
        assert_eq!(volume.capacity(), 4);
    }

    #[test]
    fn test_add_nquin_with_tensor() {
        let mut nquins = [NQuin::default(); 2];
        let mut metadata = [TensorMetadata::default(); 2];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        let nquin = create_test_nquin(1);
        let tensor = Tensor10D::new(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.8, 0.5, 0.3);
        volume.add_nquin_with_tensor(nquin, tensor).unwrap();

        assert_eq!(volume.len(), 1);
        assert_eq!(volume.tensor_count(), 1);
        assert!(volume.get_tensor_metadata(0).unwrap().has_tensor);
    }

    #[test]
    fn test_add_nquin_without_tensor() {
        let mut nquins = [NQuin::default(); 2];
        let mut metadata = [TensorMetadata::default(); 2];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        volume.add_nquin(create_test_nquin(2)).unwrap();

        assert_eq!(volume.len(), 1);
        assert_eq!(volume.tensor_count(), 0);
        assert!(!volume.get_tensor_metadata(0).unwrap().has_tensor);
    }

    #[test]
    fn test_storage_capacity_is_bounded() {
        let mut nquins = [NQuin::default(); 1];
        let mut metadata = [TensorMetadata::default(); 1];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        volume.add_nquin(create_test_nquin(1)).unwrap();
        let result = volume.add_nquin(create_test_nquin(2));

        assert_eq!(result, Err(TensorVolumeError::StorageCapacityExceeded));
    }

    #[test]
    fn test_tensor_search_into() {
        let mut nquins = [NQuin::default(); 8];
        let mut metadata = [TensorMetadata::default(); 8];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();
        seed_linear_tensor_points(&mut volume);

        let query = Tensor10D::new(0.0, 0.0, 0.0, 2.0, 2.0, 0.0, 2.0, 1.0, 0.0, 0.0);
        let mut out = [usize::MAX; 2];
        let written = volume.tensor_search_into(&query, 0.5, &mut out).unwrap();

        assert_eq!(written, 1);
        assert_eq!(out[0], 2);
    }

    #[test]
    fn test_tensor_search_into_reports_overflow() {
        let mut nquins = [NQuin::default(); 4];
        let mut metadata = [TensorMetadata::default(); 4];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        for i in 0..3 {
            let tensor = Tensor10D::new(0.0, 0.0, 0.0, i as f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            volume
                .add_nquin_with_tensor(create_test_nquin(i), tensor)
                .unwrap();
        }

        let query = Tensor10D::new(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        let mut out = [usize::MAX; 1];
        let result = volume.tensor_search_into(&query, 1.5, &mut out);

        assert_eq!(result, Err(TensorVolumeError::OutputBufferFull));
    }

    #[test]
    fn test_temporal_query_into() {
        let mut nquins = [NQuin::default(); 8];
        let mut metadata = [TensorMetadata::default(); 8];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        for i in 0..5 {
            let tensor = Tensor10D::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, i as f32, 1.0, 0.0, 0.0);
            volume
                .add_nquin_with_tensor(create_test_nquin(i), tensor)
                .unwrap();
        }

        let mut out = [usize::MAX; 1];
        let written = volume.temporal_query_into(2.0, 0.1, &mut out).unwrap();

        assert_eq!(written, 1);
        assert_eq!(out[0], 2);
    }

    #[test]
    fn test_manifold_query_into_reports_overflow() {
        let mut nquins = [NQuin::default(); 8];
        let mut metadata = [TensorMetadata::default(); 8];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        for i in 0..5 {
            let w = (i % 3) as f32;
            let tensor = Tensor10D::new(0.0, 0.0, w, i as f32, i as f32, 0.0, 0.0, 1.0, 0.0, 0.0);
            volume
                .add_nquin_with_tensor(create_test_nquin(i), tensor)
                .unwrap();
        }

        let mut out = [usize::MAX; 1];
        let result = volume.manifold_query_into(1.0, 5.0, &mut out);

        assert_eq!(result, Err(TensorVolumeError::OutputBufferFull));
    }

    #[test]
    fn test_get_tensorized_nquins_into() {
        let mut nquins = [NQuin::default(); 4];
        let mut metadata = [TensorMetadata::default(); 4];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();
        let placeholder_nquin = NQuin::default();
        let placeholder_metadata = TensorMetadata::default();

        volume.add_nquin(create_test_nquin(0)).unwrap();
        volume
            .add_nquin_with_tensor(
                create_test_nquin(1),
                Tensor10D::new(0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0),
            )
            .unwrap();

        let mut out = [TensorizedEntry {
            nquin: &placeholder_nquin,
            metadata: &placeholder_metadata,
        }; 1];
        let written = volume.get_tensorized_nquins_into(&mut out).unwrap();

        assert_eq!(written, 1);
        assert_eq!(out[0].nquin.subject, 1);
        assert!(out[0].metadata.has_tensor);
    }

    #[test]
    fn test_visit_tensor_search_stops_when_callback_breaks() {
        let mut nquins = [NQuin::default(); 8];
        let mut metadata = [TensorMetadata::default(); 8];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        for i in 0..4 {
            let tensor = Tensor10D::new(0.0, 0.0, 0.0, i as f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            volume
                .add_nquin_with_tensor(create_test_nquin(i), tensor)
                .unwrap();
        }

        let query = Tensor10D::new(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        let mut first_hit = usize::MAX;
        let mut count = 0usize;
        volume
            .visit_tensor_search(&query, 3.0, |index| {
                first_hit = index;
                count += 1;
                ControlFlow::Break(())
            })
            .unwrap();

        assert_eq!(count, 1);
        assert_eq!(first_hit, 0);
    }

    #[test]
    fn test_clear_scrubs_used_prefix() {
        let mut nquins = [NQuin::default(); 2];
        let mut metadata = [TensorMetadata::default(); 2];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();

        volume
            .add_nquin_with_tensor(
                create_test_nquin(7),
                Tensor10D::new(0.0, 0.0, 0.0, 7.0, 7.0, 0.0, 7.0, 1.0, 0.0, 0.0),
            )
            .unwrap();
        volume.clear();

        assert_eq!(volume.len(), 0);
        assert_eq!(volume.nquins[0], NQuin::default());
        assert_eq!(volume.tensor_metadata[0], TensorMetadata::default());
    }

    #[test]
    fn test_q42_tensor_view_rejects_mismatched_storage() {
        let nquins = [create_test_nquin(1)];
        let metadata = [TensorMetadata::default(), TensorMetadata::default()];
        let config = TensorVolumeConfig::default();

        let result = Q42TensorView::new(&nquins, &metadata, &config);

        assert!(matches!(result, Err(TensorVolumeError::MismatchedStorage)));
    }

    #[test]
    fn test_normalized_hyperbolic_distance_is_zero_at_identity() {
        // v = 2.0 (Hyperbolic / Tree topology): log-sum-exp branch must subtract ln(3) so d(x, x) == 0.0
        let t = Tensor10D::new(0.0, 2.0, 1.0, 4.5, -2.25, 9.0, 1.0, 0.9, 0.5, 0.1);
        assert!(t.normalized_hyperbolic_distance(&t) < 1e-6);
        assert!(t.normalized_full_distance(&t) < 1e-6);

        let mut nquins = [NQuin::default(); 2];
        let mut metadata = [TensorMetadata::default(); 2];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();
        volume
            .add_nquin_with_tensor(create_test_nquin(10), t)
            .unwrap();

        let mut out = [usize::MAX; 1];
        let written = volume.tensor_search_into(&t, 1e-5, &mut out).unwrap();
        assert_eq!(written, 1);
        assert_eq!(out[0], 0);
    }

    #[test]
    fn test_collapse_empirically_anchored_preserves_narrative_entities() {
        let mut nquins = [NQuin::default(); 4];
        let mut metadata = [TensorMetadata::default(); 4];
        let mut volume = Q42TensorVolume::new(&mut nquins, &mut metadata).unwrap();
        let placeholder_nquin = NQuin::default();
        let placeholder_metadata = TensorMetadata::default();

        // Ancient Troy citadel: OP_ELEMENT_COLLAPSE (0x55), metadata low nibble = 0 (EmpiricallyAnchored -> q = 0.0)
        let mut troy_quin = create_test_nquin(101);
        troy_quin.predicate = 0x55;
        troy_quin.metadata = 0;
        let troy_tensor = Tensor10D::from_nquin(&troy_quin);
        assert_eq!(troy_tensor.q, 0.0);

        // Goddess Athena: OP_ELEMENT_COLLAPSE (0x55), metadata low nibble = 3 (CounterfactualMythos -> q = 3.0)
        let mut athena_quin = create_test_nquin(202);
        athena_quin.predicate = 0x55;
        athena_quin.metadata = 3;
        let athena_tensor = Tensor10D::from_nquin(&athena_quin);
        assert_eq!(athena_tensor.q, 3.0);

        volume
            .add_nquin_with_tensor(troy_quin, troy_tensor)
            .unwrap();
        volume
            .add_nquin_with_tensor(athena_quin, athena_tensor)
            .unwrap();

        let mut collapsed = [TensorizedEntry {
            nquin: &placeholder_nquin,
            metadata: &placeholder_metadata,
        }; 2];
        let count = volume
            .collapse_empirically_anchored_into(&mut collapsed)
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(collapsed[0].nquin.subject, 101);
    }

    fn seed_linear_tensor_points(volume: &mut Q42TensorVolume<'_>) {
        for i in 0..5 {
            let tensor = Tensor10D::new(
                0.0, 0.0, 0.0, i as f32, i as f32, 0.0, i as f32, 1.0, 0.0, 0.0,
            );
            volume
                .add_nquin_with_tensor(create_test_nquin(i), tensor)
                .unwrap();
        }
    }

    fn create_test_nquin(id: u64) -> NQuin {
        NQuin {
            subject: id,
            predicate: id,
            object: id,
            context: id,
            metadata: (id << 32) | id,
            parity: 0,
        }
    }
}
