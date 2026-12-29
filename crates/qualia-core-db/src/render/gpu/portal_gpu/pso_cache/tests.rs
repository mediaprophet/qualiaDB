// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `pso_cache`: canonical keys, binary codec, tamper/mismatch rejection,
//! native `.etalon-pso-cache` disk persistence, and `AsyncPsoWarmupQueue` state machine.

use super::*;

fn sample_adapter() -> AdapterFingerprint {
    AdapterFingerprint::from_driver_info(0x10DE, 0x2684, 1, "560.94-vulkan-1.3")
}

fn sample_key(adapter: &AdapterFingerprint, shader: &[u8]) -> PsoCacheKey {
    PsoCacheKey::compute(&PsoKeyInputs {
        shader_wgsl: shader,
        pipeline_layout_bytes: b"layout-g0-ubo-tex",
        target_format_id: 24,
        sample_count: 1,
        adapter,
        schema_version: PSO_CACHE_SCHEMA_VERSION,
    })
}

#[test]
fn pso_cache_key_is_deterministic_and_sensitive_to_every_input() {
    let a = sample_adapter();
    let k0 = sample_key(&a, b"fn main() {}");
    let k0_dup = sample_key(&a, b"fn main() {}");
    assert_eq!(k0, k0_dup);

    assert_ne!(k0, sample_key(&a, b"fn main() { let x = 1; }"));
    let diff_layout = PsoCacheKey::compute(&PsoKeyInputs {
        shader_wgsl: b"fn main() {}",
        pipeline_layout_bytes: b"layout-g0-ubo-other",
        target_format_id: 24,
        sample_count: 1,
        adapter: &a,
        schema_version: PSO_CACHE_SCHEMA_VERSION,
    });
    assert_ne!(k0, diff_layout);
    let diff_samples = PsoCacheKey::compute(&PsoKeyInputs {
        shader_wgsl: b"fn main() {}",
        pipeline_layout_bytes: b"layout-g0-ubo-tex",
        target_format_id: 24,
        sample_count: 4,
        adapter: &a,
        schema_version: PSO_CACHE_SCHEMA_VERSION,
    });
    assert_ne!(k0, diff_samples);
    let diff_driver = AdapterFingerprint::from_driver_info(0x10DE, 0x2684, 1, "561.09-vulkan-1.3");
    assert_ne!(k0, sample_key(&diff_driver, b"fn main() {}"));
}

#[test]
fn cache_file_round_trip_and_fail_closed_tamper_rejection() {
    let adapter = sample_adapter();
    let entries = vec![
        PsoCacheEntry {
            key: sample_key(&adapter, b"shader_a"),
            payload: vec![1, 2, 3, 4, 5],
        },
        PsoCacheEntry {
            key: sample_key(&adapter, b"shader_b"),
            payload: b"compiled-pipeline-blob".to_vec(),
        },
    ];
    let encoded = encode_cache_file(&adapter, &entries).expect("encode");
    assert_eq!(&encoded[0..4], &PSO_CACHE_MAGIC);
    let decoded = decode_cache_file(&encoded, &adapter).expect("decode");
    assert_eq!(decoded, entries);

    // Bad magic rejected.
    let mut bad_magic = encoded.clone();
    bad_magic[0] ^= 0xFF;
    assert!(matches!(
        decode_cache_file(&bad_magic, &adapter),
        Err(PsoCacheError::InvalidMagic(_))
    ));

    // Wrong version rejected.
    let mut bad_ver = encoded.clone();
    bad_ver[4..8].copy_from_slice(&99u32.to_le_bytes());
    assert_eq!(
        decode_cache_file(&bad_ver, &adapter),
        Err(PsoCacheError::UnsupportedVersion(99))
    );

    // Header tamper rejected via CRC-32C.
    let mut bad_hdr = encoded.clone();
    bad_hdr[12] ^= 0x01;
    assert!(matches!(
        decode_cache_file(&bad_hdr, &adapter),
        Err(PsoCacheError::HeaderCrcMismatch { .. })
    ));

    // Payload tamper rejected via trailing SHA-256.
    let mut bad_body = encoded.clone();
    let body_idx = PSO_CACHE_HEADER_BYTES + 36;
    bad_body[body_idx] ^= 0x80;
    assert_eq!(
        decode_cache_file(&bad_body, &adapter),
        Err(PsoCacheError::BodyChecksumMismatch)
    );

    // Adapter mismatch rejected fail-closed.
    let other_adapter = AdapterFingerprint::from_driver_info(0x1002, 0x744C, 1, "mesa-radv");
    assert_eq!(
        decode_cache_file(&encoded, &other_adapter),
        Err(PsoCacheError::AdapterMismatch)
    );

    // Truncated buffer rejected.
    assert_eq!(
        decode_cache_file(&encoded[..16], &adapter),
        Err(PsoCacheError::Truncated)
    );

    // Duplicate key rejected on encode.
    let dup = vec![entries[0].clone(), entries[0].clone()];
    assert!(matches!(
        encode_cache_file(&adapter, &dup),
        Err(PsoCacheError::DuplicateKey(_))
    ));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_disk_round_trip_and_corrupt_rejection() {
    let adapter = sample_adapter();
    let dir = std::env::temp_dir().join(format!(
        "qualia-pso-cache-test-{}",
        std::process::id()
    ));
    let path = native_disk::default_cache_path(&dir, &adapter);
    let entries = vec![PsoCacheEntry {
        key: sample_key(&adapter, b"disk_shader"),
        payload: vec![42, 43, 44],
    }];
    let written = native_disk::save_cache_file(&path, &adapter, &entries).expect("save");
    assert!(written > PSO_CACHE_HEADER_BYTES + PSO_CACHE_TRAILER_BYTES);
    let loaded = native_disk::load_cache_file(&path, &adapter).expect("load");
    assert_eq!(loaded, entries);

    // Corrupt file fails closed.
    std::fs::write(&path, b"not-a-valid-cache").expect("corrupt write");
    assert!(native_disk::load_cache_file(&path, &adapter).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn async_queue_lifecycle_bounds_and_fallback_handles() {
    let adapter = sample_adapter();
    let k1 = sample_key(&adapter, b"p1");
    let k2 = sample_key(&adapter, b"p2");
    let k3 = sample_key(&adapter, b"p3");
    let fb = PipelineHandle(10);

    let mut q = AsyncPsoWarmupQueue::new(1, 2);
    assert_eq!(q.enqueue(k1, fb), Ok(true));
    // Dedup returns false without error.
    assert_eq!(q.enqueue(k1, fb), Ok(false));
    assert_eq!(q.enqueue(k2, fb), Ok(true));
    // Capacity bound enforced.
    assert_eq!(q.enqueue(k3, fb), Err(PsoQueueError::CapacityExceeded));

    // Deterministic fallback active while Queued.
    assert_eq!(q.active_handle(&k1), Some(fb));
    assert_eq!(q.state(&k1), Some(&PsoCompileState::Queued));

    // Illegal transition from Queued -> Ready rejected.
    assert_eq!(
        q.mark_ready(&k1, PipelineHandle(99)),
        Err(PsoQueueError::InvalidTransition)
    );

    // Bounded in-flight == 1.
    assert_eq!(q.begin_next(), Some(k1));
    assert_eq!(q.begin_next(), None);
    assert_eq!(q.state(&k1), Some(&PsoCompileState::Compiling));
    assert_eq!(q.active_handle(&k1), Some(fb));

    // Ready transition promotes active handle to compiled pipeline.
    assert_eq!(q.mark_ready(&k1, PipelineHandle(42)), Ok(()));
    assert_eq!(q.active_handle(&k1), Some(PipelineHandle(42)));

    // Next entry compiles then transitions to FailedFallback cleanly.
    assert_eq!(q.begin_next(), Some(k2));
    assert_eq!(q.mark_failed(&k2, "shader compile error"), Ok(fb));
    assert_eq!(q.active_handle(&k2), Some(fb));
    assert!(matches!(
        q.state(&k2),
        Some(PsoCompileState::FailedFallback { .. })
    ));

    let stats = q.stats();
    assert_eq!(stats.queued, 0);
    assert_eq!(stats.compiling, 0);
    assert_eq!(stats.ready, 1);
    assert_eq!(stats.failed_fallback, 1);
    assert_eq!(stats.total_entries, 2);
}
