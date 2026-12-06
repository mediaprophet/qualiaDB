//! Isolated Tier-1 zero-heap allocator verification (`assert_zero_alloc`) for QualiaDB PQC.
//!
//! Installs a thread-local counting `#[global_allocator]` and verifies that ALL Tier-1
//! 48-byte `NQuin` sidecar handles (`QecpProofRef`, `QecpKemRef`, `SdNQuin`) and hot-path
//! deontic culling kernels (`zk_culling` + transparent PQ STARK `zk_pq`) perform **0** heap
//! allocations and allocate **0** bytes inside the measurement window.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use qualia_core_db::crypto::network::hybrid_kem::{
    QecpKemRef, XWingPublicKey, XWingSecretKey,
};
use qualia_core_db::crypto::network::qecp::{
    sign_qecp87_deterministic, QecpProof87, QecpProofRef, QecpSecretKey87,
};
use qualia_core_db::crypto::pq_sd::{PqSdAlg, SdNQuinIssuer};
use qualia_core_db::crypto::zk_pq::{
    self, PqDeonticStatement, PqDeonticWitness, PqZkBackend,
};
use qualia_core_db::crypto::zk_trait::ZkBackend;
use qualia_core_db::NQuin;

#[cfg(feature = "zk-culling")]
use qualia_core_db::crypto::zk_culling::{
    cull_quins_by_clearance, cull_quins_public_only, SENSITIVITY_RESTRICTED,
};

struct CountingAllocator;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOC_CALLS: Cell<usize> = const { Cell::new(0) };
    static ALLOC_BYTES: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TRACKING.with(|active| {
            if active.get() {
                ALLOC_CALLS.with(|c| c.set(c.get() + 1));
                ALLOC_BYTES.with(|b| b.set(b.get() + layout.size()));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        TRACKING.with(|active| {
            if active.get() {
                ALLOC_CALLS.with(|c| c.set(c.get() + 1));
                ALLOC_BYTES.with(|b| b.set(b.get() + new_size));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn assert_zero_alloc<F: FnOnce()>(label: &str, f: F) {
    ALLOC_CALLS.with(|c| c.set(0));
    ALLOC_BYTES.with(|b| b.set(0));
    TRACKING.with(|active| active.set(true));
    f();
    TRACKING.with(|active| active.set(false));
    let calls = ALLOC_CALLS.with(|c| c.get());
    let bytes = ALLOC_BYTES.with(|b| b.get());
    assert_eq!(
        calls, 0,
        "Tier-1 zero-heap violation in `{label}`: {calls} heap allocation(s), {bytes} bytes"
    );
    assert_eq!(
        bytes, 0,
        "Tier-1 zero-heap violation in `{label}`: {bytes} bytes allocated"
    );
}

fn make_quin(subject: u64, predicate: u64, object: u64, context: u64, sensitivity: u8) -> NQuin {
    let mut q = NQuin {
        subject,
        predicate,
        object,
        context: ((sensitivity as u64) << 56) | (context & 0x00FF_FFFF_FFFF_FFFF),
        metadata: 0,
        parity: 0,
    };
    q.recalculate_parity();
    assert!(q.verify_ecc_parity());
    q
}

#[test]
fn tier1_pqc_hot_paths_allocate_zero_heap_bytes() {
    // ── Pre-warm all fixtures OUTSIDE the zero-heap window ──
    let (qecp_sk, qecp_pk) =
        QecpSecretKey87::derive_from_master_seed(&[0x42u8; 32], b"tier1-zero-heap-qecp");
    let mut qecp_proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&qecp_sk, b"tier1-msg", b"tier1-ctx", &mut qecp_proof)
        .expect("qecp87 sign");

    let (_xwing_sk, xwing_pk): (XWingSecretKey, XWingPublicKey) =
        XWingSecretKey::from_seed(&[0x55u8; 32]).expect("xwing keygen");
    let (xwing_ct, xwing_ss) = xwing_pk
        .encapsulate_deterministic(&[0x66u8; 64])
        .expect("xwing encaps");
    let kem_ref = QecpKemRef::from_xwing_exchange(7, &xwing_pk, &xwing_ct, &xwing_ss, 1_765_000_000);

    let sd_issuer =
        SdNQuinIssuer::from_seed(PqSdAlg::MlDsa87, &[0x77u8; 32]).expect("sd nquin issuer");
    let sd_quins = [
        make_quin(1, 2, 3, 4, 0),
        make_quin(5, 6, 7, 8, 1),
    ];
    let sd_cred = sd_issuer.issue(&sd_quins).expect("sd nquin issue");

    let input_quins = [
        make_quin(10, 1, 100, 1, 0),
        make_quin(11, 1, 101, 1, 0),
        make_quin(12, 1, 102, 1, 1),
        make_quin(13, 1, 103, 1, 1),
        make_quin(14, 1, 104, 1, 2),
        make_quin(15, 1, 105, 1, 3),
    ];

    let zk_pq_backend = PqZkBackend::new_deterministic([0x88; 32]);
    let (pk, _vk) = zk_pq_backend.setup_params().expect("zk_pq setup");
    let leaf = PqDeonticWitness::leaf_commitment(0xA11CE, 0xB01E, 0xAC71, 2, 1_000, 2_000);
    let (zk_pq_root, mp) =
        PqZkBackend::build_policy_merkle(&[leaf], 0).expect("zk_pq merkle");
    let witness = PqDeonticWitness::new(0xA11CE, 0xB01E, 0xAC71, 2, 1_000, 2_000, mp);
    let stmt = PqDeonticStatement {
        policy_root: zk_pq_root,
        current_time: 1_500,
        required_sensitivity: 1,
    };
    let zk_pq_proof = zk_pq_backend
        .prove(&pk, &witness, &stmt)
        .expect("zk_pq prove");

    // ── Measure strictly zero heap allocations across all Tier-1 hot paths ──
    assert_zero_alloc("QecpProofRef + QecpKemRef + SdNQuin + culling + STARK verify", || {
        let pref =
            QecpProofRef::from_verified_proof87(42, &qecp_pk, &qecp_proof, 1_765_000_000);
        let q_proof = pref.to_nquin(0x10_0001);
        assert!(q_proof.verify_ecc_parity());
        assert_ne!(q_proof.object & (1u64 << 63), 0);

        let q_kem = kem_ref.to_nquin(0x10_0002);
        assert!(q_kem.verify_ecc_parity());
        assert_ne!(q_kem.object & (1u64 << 63), 0);
        let kem_wire = kem_ref.to_wire_bytes();
        let kem_rt = QecpKemRef::from_wire_bytes(&kem_wire).expect("kem_ref decode");
        assert_eq!(kem_rt, kem_ref);

        let q_sd = sd_cred.to_nquin_handle(0x10_0003);
        assert!(q_sd.verify_ecc_parity());
        assert_ne!(q_sd.object & (1u64 << 63), 0);

        #[cfg(feature = "zk-culling")]
        {
            let mut out_pub = [NQuin::default(); 6];
            let n_pub = cull_quins_public_only(&input_quins, &mut out_pub);
            assert_eq!(n_pub, 2);

            let mut out_rest = [NQuin::default(); 6];
            let n_rest =
                cull_quins_by_clearance(&input_quins, &mut out_rest, SENSITIVITY_RESTRICTED);
            assert_eq!(n_rest, 4);
        }

        let mut out_pq = [NQuin::default(); 6];
        let n_pq = zk_pq::cull_quins_zero_heap(&input_quins, &mut out_pq, 1);
        assert_eq!(n_pq, 4);

        let mut out_gated = [NQuin::default(); 6];
        let n_gated = zk_pq_backend
            .cull_quins_with_proof_zero_heap(
                &zk_pq_proof,
                &zk_pq_root,
                1_500,
                1,
                &input_quins,
                &mut out_gated,
            )
            .expect("zk_pq zero-heap proof-gated culling");
        assert_eq!(n_gated, 4);
        assert!(out_gated[..n_gated].iter().all(|q| q.verify_ecc_parity()));
    });
}
