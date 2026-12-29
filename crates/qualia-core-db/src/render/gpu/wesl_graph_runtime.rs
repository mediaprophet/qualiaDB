// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Per-backend compiled WESL effect-graph cache and origin-isolated TDR quarantine
//! fallback bridge for `surface.wesl_graph`. Hooks into `render_policy::tdr_quarantine`
//! via [`GraphQuarantineHook`] so quarantined `(origin, graph_hash)` pairs always fall
//! back deterministically to Layer-1 static truth without compiling or dispatching.

use std::collections::BTreeMap;
use std::fmt;

pub type GraphHash32 = [u8; 32];
pub const DEFAULT_MAX_CACHE_ENTRIES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphOriginId(String);

impl GraphOriginId {
    pub fn new(origin: impl Into<String>) -> Self { Self(origin.into().trim().to_ascii_lowercase()) }
    pub fn as_str(&self) -> &str { &self.0 }
    pub fn is_empty(&self) -> bool { self.0.trim().is_empty() }
}

impl fmt::Display for GraphOriginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BackendTarget { Vulkan, Metal, Dx12, WebGpu, WebGl2 }

impl BackendTarget {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vulkan => "vulkan",
            Self::Metal => "metal",
            Self::Dx12 => "dx12",
            Self::WebGpu => "webgpu",
            Self::WebGl2 => "webgl2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuarantineReason { TdrTimeout, DeviceLost, ValidationFailure, ManualPolicy }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineRecord {
    pub origin: GraphOriginId,
    pub graph_hash: GraphHash32,
    pub reason: QuarantineReason,
    pub strike_count: u32,
}

/// Bridge trait implemented by `render_policy::tdr_quarantine` or local registries.
pub trait GraphQuarantineHook {
    fn is_quarantined(&self, origin: &GraphOriginId, graph_hash: &GraphHash32) -> bool;
    fn record_tdr_quarantine(&mut self, origin: &GraphOriginId, graph_hash: GraphHash32, reason: QuarantineReason);
}

#[derive(Debug, Clone, Default)]
pub struct OriginQuarantineRegistry {
    entries: BTreeMap<(GraphOriginId, GraphHash32), QuarantineRecord>,
}

impl OriginQuarantineRegistry {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }

    pub fn record_of(&self, origin: &GraphOriginId, graph_hash: &GraphHash32) -> Option<&QuarantineRecord> {
        self.entries.get(&(origin.clone(), *graph_hash))
    }

    pub fn clear_entry(&mut self, origin: &GraphOriginId, graph_hash: &GraphHash32) -> bool {
        self.entries.remove(&(origin.clone(), *graph_hash)).is_some()
    }

    pub fn clear_origin(&mut self, origin: &GraphOriginId) -> usize {
        let before = self.entries.len();
        self.entries.retain(|(o, _), _| o != origin);
        before - self.entries.len()
    }
}

impl GraphQuarantineHook for OriginQuarantineRegistry {
    fn is_quarantined(&self, origin: &GraphOriginId, graph_hash: &GraphHash32) -> bool {
        self.entries.contains_key(&(origin.clone(), *graph_hash))
    }

    fn record_tdr_quarantine(&mut self, origin: &GraphOriginId, graph_hash: GraphHash32, reason: QuarantineReason) {
        let key = (origin.clone(), graph_hash);
        if let Some(existing) = self.entries.get_mut(&key) {
            existing.reason = reason;
            existing.strike_count = existing.strike_count.saturating_add(1);
        } else {
            self.entries.insert(key, QuarantineRecord { origin: origin.clone(), graph_hash, reason, strike_count: 1 });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledGraphHandle {
    pub backend: BackendTarget,
    pub graph_hash: GraphHash32,
    pub artifact_id: u64,
    pub compiled_bytes_len: usize,
    pub compile_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphCompileError(pub String);

impl fmt::Display for GraphCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}

impl std::error::Error for GraphCompileError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FallbackReason { Quarantined, CompileError, EmptyOrigin }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer1StaticMaterial {
    pub base_color: [f32; 4],
    pub roughness: f32,
    pub emissive: [f32; 3],
}

pub const fn layer1_static_fallback_material() -> Layer1StaticMaterial {
    Layer1StaticMaterial { base_color: [0.5, 0.5, 0.5, 1.0], roughness: 1.0, emissive: [0.0, 0.0, 0.0] }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphResolution {
    CacheHit { handle: CompiledGraphHandle },
    CompiledAndCached { handle: CompiledGraphHandle },
    Layer1StaticFallback {
        reason: FallbackReason,
        origin: GraphOriginId,
        graph_hash: GraphHash32,
        detail: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct CompiledGraphCache {
    entries: BTreeMap<(BackendTarget, GraphHash32), CompiledGraphHandle>,
    max_entries: usize,
    next_generation: u64,
    hits: u64,
    misses: u64,
}

impl Default for CompiledGraphCache {
    fn default() -> Self { Self::new(DEFAULT_MAX_CACHE_ENTRIES) }
}

impl CompiledGraphCache {
    pub fn new(max_entries: usize) -> Self {
        Self { entries: BTreeMap::new(), max_entries: max_entries.max(1), next_generation: 1, hits: 0, misses: 0 }
    }

    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn hits(&self) -> u64 { self.hits }
    pub fn misses(&self) -> u64 { self.misses }
    pub fn max_entries(&self) -> usize { self.max_entries }

    pub fn get(&self, backend: BackendTarget, graph_hash: &GraphHash32) -> Option<&CompiledGraphHandle> {
        self.entries.get(&(backend, *graph_hash))
    }

    pub fn remove_hash_all_backends(&mut self, graph_hash: &GraphHash32) -> usize {
        let before = self.entries.len();
        self.entries.retain(|(_, h), _| h != graph_hash);
        before - self.entries.len()
    }

    pub fn clear(&mut self) { self.entries.clear(); }

    fn insert_with_eviction(&mut self, mut handle: CompiledGraphHandle) -> CompiledGraphHandle {
        let key = (handle.backend, handle.graph_hash);
        if !self.entries.contains_key(&key) && self.entries.len() >= self.max_entries {
            if let Some(evict_key) = self.entries.iter().min_by_key(|(_, h)| h.compile_generation).map(|(k, _)| *k) {
                self.entries.remove(&evict_key);
            }
        }
        handle.compile_generation = self.next_generation;
        self.next_generation = self.next_generation.saturating_add(1);
        self.entries.insert(key, handle.clone());
        handle
    }
}

/// Resolves a certified graph hash for `(origin, backend)`. Quarantined pairs
/// return `Layer1StaticFallback { reason: Quarantined }` before cache or compile.
pub fn resolve_graph_or_fallback<Q, F>(
    origin: &GraphOriginId,
    backend: BackendTarget,
    graph_hash: GraphHash32,
    cache: &mut CompiledGraphCache,
    quarantine: &Q,
    compile: F,
) -> GraphResolution
where
    Q: GraphQuarantineHook + ?Sized,
    F: FnOnce(BackendTarget, GraphHash32) -> Result<CompiledGraphHandle, GraphCompileError>,
{
    if origin.is_empty() {
        return GraphResolution::Layer1StaticFallback {
            reason: FallbackReason::EmptyOrigin,
            origin: origin.clone(),
            graph_hash,
            detail: Some("origin identifier must not be empty".into()),
        };
    }
    if quarantine.is_quarantined(origin, &graph_hash) {
        return GraphResolution::Layer1StaticFallback {
            reason: FallbackReason::Quarantined,
            origin: origin.clone(),
            graph_hash,
            detail: None,
        };
    }
    if let Some(cached) = cache.get(backend, &graph_hash).cloned() {
        cache.hits = cache.hits.saturating_add(1);
        return GraphResolution::CacheHit { handle: cached };
    }
    cache.misses = cache.misses.saturating_add(1);
    match compile(backend, graph_hash) {
        Ok(handle) if handle.backend == backend && handle.graph_hash == graph_hash => {
            GraphResolution::CompiledAndCached { handle: cache.insert_with_eviction(handle) }
        }
        Ok(_) => GraphResolution::Layer1StaticFallback {
            reason: FallbackReason::CompileError,
            origin: origin.clone(),
            graph_hash,
            detail: Some("compiler returned mismatched backend or graph hash".into()),
        },
        Err(err) => GraphResolution::Layer1StaticFallback {
            reason: FallbackReason::CompileError,
            origin: origin.clone(),
            graph_hash,
            detail: Some(err.0),
        },
    }
}

pub fn report_tdr_and_quarantine<Q: GraphQuarantineHook + ?Sized>(
    origin: &GraphOriginId,
    graph_hash: GraphHash32,
    reason: QuarantineReason,
    quarantine: &mut Q,
) {
    quarantine.record_tdr_quarantine(origin, graph_hash, reason);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(b: u8) -> GraphHash32 { [b; 32] }
    fn mk(backend: BackendTarget, graph_hash: GraphHash32, artifact_id: u64) -> CompiledGraphHandle {
        CompiledGraphHandle { backend, graph_hash, artifact_id, compiled_bytes_len: 1024, compile_generation: 0 }
    }

    #[test]
    fn cache_miss_and_hit_are_scoped_per_backend() {
        let origin = GraphOriginId::new("origin://studio.local");
        let h = hash(0xAA);
        let mut cache = CompiledGraphCache::new(8);
        let q = OriginQuarantineRegistry::new();
        let mut compiles = 0u64;

        let r1 = resolve_graph_or_fallback(&origin, BackendTarget::Vulkan, h, &mut cache, &q, |b, gh| { compiles += 1; Ok(mk(b, gh, compiles)) });
        let r2 = resolve_graph_or_fallback(&origin, BackendTarget::Vulkan, h, &mut cache, &q, |b, gh| { compiles += 1; Ok(mk(b, gh, compiles)) });
        let r3 = resolve_graph_or_fallback(&origin, BackendTarget::WebGl2, h, &mut cache, &q, |b, gh| { compiles += 1; Ok(mk(b, gh, compiles)) });
        assert!(matches!(r1, GraphResolution::CompiledAndCached { .. }));
        assert!(matches!(r2, GraphResolution::CacheHit { .. }));
        assert!(matches!(r3, GraphResolution::CompiledAndCached { .. }));
        assert_eq!((compiles, cache.hits(), cache.misses(), cache.len()), (2, 1, 2, 2));
    }

    #[test]
    fn quarantine_forces_immediate_fallback_without_compiling() {
        let origin = GraphOriginId::new("origin://untrusted.example");
        let h = hash(0x55);
        let mut cache = CompiledGraphCache::new(4);
        let mut q = OriginQuarantineRegistry::new();

        let _ = resolve_graph_or_fallback(&origin, BackendTarget::Dx12, h, &mut cache, &q, |b, gh| Ok(mk(b, gh, 7)));
        report_tdr_and_quarantine(&origin, h, QuarantineReason::TdrTimeout, &mut q);
        let mut called = false;
        let res = resolve_graph_or_fallback(&origin, BackendTarget::Dx12, h, &mut cache, &q, |b, gh| { called = true; Ok(mk(b, gh, 99)) });
        assert!(!called);
        assert_eq!(res, GraphResolution::Layer1StaticFallback { reason: FallbackReason::Quarantined, origin: origin.clone(), graph_hash: h, detail: None });
        assert_eq!(q.record_of(&origin, &h).unwrap().strike_count, 1);
    }

    #[test]
    fn quarantine_is_origin_isolated() {
        let (a, b) = (GraphOriginId::new("origin://a.example"), GraphOriginId::new("origin://b.example"));
        let (h_bad, h_good) = (hash(0x11), hash(0x22));
        let mut cache = CompiledGraphCache::new(8);
        let mut q = OriginQuarantineRegistry::new();
        report_tdr_and_quarantine(&a, h_bad, QuarantineReason::DeviceLost, &mut q);

        assert!(matches!(
            resolve_graph_or_fallback(&a, BackendTarget::Metal, h_bad, &mut cache, &q, |bk, gh| Ok(mk(bk, gh, 1))),
            GraphResolution::Layer1StaticFallback { reason: FallbackReason::Quarantined, .. }
        ));
        assert!(matches!(
            resolve_graph_or_fallback(&b, BackendTarget::Metal, h_bad, &mut cache, &q, |bk, gh| Ok(mk(bk, gh, 2))),
            GraphResolution::CompiledAndCached { .. }
        ));
        assert!(matches!(
            resolve_graph_or_fallback(&a, BackendTarget::Metal, h_good, &mut cache, &q, |bk, gh| Ok(mk(bk, gh, 3))),
            GraphResolution::CompiledAndCached { .. }
        ));
    }

    #[test]
    fn bounded_cache_evicts_oldest_generation() {
        let origin = GraphOriginId::new("origin://studio.local");
        let mut cache = CompiledGraphCache::new(2);
        let q = OriginQuarantineRegistry::new();
        for (i, byte) in [1u8, 2, 3].into_iter().enumerate() {
            let _ = resolve_graph_or_fallback(&origin, BackendTarget::Vulkan, hash(byte), &mut cache, &q, |b, gh| Ok(mk(b, gh, i as u64)));
        }
        assert_eq!(cache.len(), 2);
        assert!(cache.get(BackendTarget::Vulkan, &hash(1)).is_none());
        assert!(cache.get(BackendTarget::Vulkan, &hash(2)).is_some());
        assert!(cache.get(BackendTarget::Vulkan, &hash(3)).is_some());
    }

    #[test]
    fn fail_closed_on_empty_origin_compile_error_and_mismatch() {
        let (empty, origin, h) = (GraphOriginId::new("   "), GraphOriginId::new("origin://valid.example"), hash(0x33));
        let mut cache = CompiledGraphCache::new(2);
        let q = OriginQuarantineRegistry::new();

        assert!(matches!(
            resolve_graph_or_fallback(&empty, BackendTarget::WebGpu, h, &mut cache, &q, |b, gh| Ok(mk(b, gh, 1))),
            GraphResolution::Layer1StaticFallback { reason: FallbackReason::EmptyOrigin, .. }
        ));
        assert!(matches!(
            resolve_graph_or_fallback(&origin, BackendTarget::WebGpu, h, &mut cache, &q, |_, _| Err(GraphCompileError("backend failure".into()))),
            GraphResolution::Layer1StaticFallback { reason: FallbackReason::CompileError, .. }
        ));
        assert!(matches!(
            resolve_graph_or_fallback(&origin, BackendTarget::WebGpu, h, &mut cache, &q, |_, _| Ok(mk(BackendTarget::Vulkan, h, 4))),
            GraphResolution::Layer1StaticFallback { reason: FallbackReason::CompileError, .. }
        ));
        assert!(cache.is_empty());
    }

    #[test]
    fn origin_canonicalization_prevents_quarantine_bypass() {
        let canonical = GraphOriginId::new("origin://a");
        let variant = GraphOriginId::new("origin://A ");
        assert_eq!(canonical, variant);
        assert_eq!(variant.as_str(), "origin://a");
        let h = hash(0x77);
        let mut cache = CompiledGraphCache::new(4);
        let mut q = OriginQuarantineRegistry::new();
        report_tdr_and_quarantine(&canonical, h, QuarantineReason::TdrTimeout, &mut q);
        let mut called = false;
        let res = resolve_graph_or_fallback(&variant, BackendTarget::Vulkan, h, &mut cache, &q, |bk, gh| { called = true; Ok(mk(bk, gh, 1)) });
        assert!(!called);
        assert_eq!(res, GraphResolution::Layer1StaticFallback { reason: FallbackReason::Quarantined, origin: canonical, graph_hash: h, detail: None });
    }
}
