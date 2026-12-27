// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use qualia_vault::{encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

fn valid_ticket(id_byte: u8, entity_byte: u8, pouw: u64, expiry: u64) -> QuorumTicket {
    let mut ticket_id = [0u8; 32];
    ticket_id[0] = id_byte;
    ticket_id[31] = entity_byte;
    let mut entity = [0u8; 32];
    entity[0] = entity_byte;
    entity[1] = 0xA5;
    QuorumTicket {
        ticket_id,
        entity_class_commitment: entity,
        pouw_epoch: pouw,
        expiry_epoch: expiry,
        coarse_bioregion_cb_usri: 3001,
        ticket_flags: TICKET_FLAG_POUW_ATTESTED | TICKET_FLAG_BIOREGION_VERIFIED,
    }
}

#[test]
fn vertex_id_unused_parent_slots_and_padding_validation() {
    let parents = [[0x11u8; 32], [0x22u8; 32], [0u8; 32], [0u8; 32]];
    let hdr = AvalancheVertexHeader::new(parents, 2, PAYLOAD_CHANNEL_VOUCHER, 42, [0x99u8; 32]);
    assert_eq!(hdr.vertex_id, compute_vertex_id(&hdr));
    assert!(hdr.verify_structure());

    let mut dirty_unused = hdr;
    dirty_unused.parent_vertices[3][0] = 0xFF;
    dirty_unused.vertex_id = compute_vertex_id(&dirty_unused);
    assert!(!dirty_unused.verify_structure());

    let mut bad_pad = hdr;
    bad_pad.reserved_align[0] = 1;
    assert!(!bad_pad.verify_structure());

    let mut bad_kind = hdr;
    bad_kind.payload_kind = 0x7F;
    bad_kind.vertex_id = compute_vertex_id(&bad_kind);
    assert!(!bad_kind.verify_structure());
}

#[test]
fn heapsort_quorum_weight_validates_epochs_flags_and_dedups_above_64() {
    let mut tickets = [valid_ticket(1, 1, 10, 20); 74];
    for i in 0..70usize {
        tickets[i] = valid_ticket((i + 1) as u8, (i + 1) as u8, 10, 20);
    }
    // Duplicate entity #68 (above 64), expired ticket, unattested ticket, zero ticket_id.
    tickets[70] = valid_ticket(0xEE, 68, 10, 20);
    tickets[71] = valid_ticket(0xEF, 200, 10, 14);
    tickets[72] = valid_ticket(0xF0, 201, 10, 20);
    tickets[72].ticket_flags = 0;
    tickets[73] = valid_ticket(0xF1, 202, 10, 20);
    tickets[73].ticket_id = [0u8; 32];
    assert_eq!(count_capped_quorum_weight(&mut tickets, 15), 70);

    // Invalid ticket for entity #1 must not block valid ticket for entity #1.
    let mut pair = [valid_ticket(0x01, 0x01, 10, 12), valid_ticket(0x02, 0x01, 10, 20)];
    assert_eq!(count_capped_quorum_weight(&mut pair, 15), 1);

    // AttestedQuorumTicket ML-DSA-65 verification.
    let seed = VaultMasterSeed::from_bytes([0x51u8; 32]);
    let (sk, vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"ticket");
    let vk_bytes = encode_mldsa65_vk(&vk);
    let ticket = valid_ticket(0x44, 0x22, 10, 20);
    let proof_digest = [0xABu8; 32];
    let digest = quorum_ticket_signing_digest(&ticket, &proof_digest);
    let sig = sk.sign_deterministic(&digest, TICKET_MLDSA_CTX).unwrap();
    let mut attested = AttestedQuorumTicket {
        ticket,
        proof_digest,
        ml_dsa_65_sig: [0u8; ML_DSA_65_SIG_LEN],
        _trailing_padding: [0u8; 3],
    };
    attested.ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    assert!(verify_attested_quorum_ticket(&attested, &vk_bytes, 15).is_ok());
    assert_eq!(verify_attested_quorum_ticket(&attested, &vk_bytes, 21), Err(SnowError::InvalidTicket));
    attested.proof_digest = [0u8; 32];
    assert_eq!(verify_attested_quorum_ticket(&attested, &vk_bytes, 15), Err(SnowError::InvalidTicket));
}

#[test]
fn quota_spend_and_pinned_reserve_attestation_wan_reconcile() {
    let seed = VaultMasterSeed::from_bytes([0x92u8; 32]);
    let (res_sk, res_vk) = seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"reserve");
    let (_, rogue_vk) = seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rogue");
    let res_vk_bytes = encode_mldsa65_vk(&res_vk);
    let rogue_vk_bytes = encode_mldsa65_vk(&rogue_vk);
    let pin = [reserve_fiduciary_pk_digest(&res_vk_bytes)];

    let envelope = ScopedVelocityEnvelope {
        envelope_id: [0x44u8; 32],
        entity_class_commitment: [0x55u8; 32],
        allowed_domain_mask: 0x0F,
        max_units_per_24h: LeU128::from_u64(1_000),
        expiry_epoch: 500,
        authority_tree_proof_root: [0x66u8; 32],
    };
    let mut account = IslandLeaseAccount {
        lease: PartitionEpochLease {
            lease_id: [0x77u8; 32],
            envelope_id: envelope.envelope_id,
            lease_expiry_epoch: 200,
            lease_flags: LEASE_FLAG_ISLAND_ACTIVE,
            coarse_bioregion_cb_usri: 88,
        },
        allocated_quota_units: LeU128::from_u64(400),
        spent_units: LeU128::ZERO,
    };

    assert_eq!(apply_island_quota_spend(&mut account, LeU128::from_u64(50), 88, 201), Err(SnowError::LeaseExpired));
    assert_eq!(apply_island_quota_spend(&mut account, LeU128::from_u64(50), 99, 200), Err(SnowError::BioregionMismatch));
    assert_eq!(apply_island_quota_spend(&mut account, LeU128::ZERO, 88, 190), Err(SnowError::ZeroSpendUnits));
    apply_island_quota_spend(&mut account, LeU128::from_u64(250), 88, 190).unwrap();
    assert_eq!(apply_island_quota_spend(&mut account, LeU128::from_u64(200), 88, 191), Err(SnowError::LeaseBudgetExceeded));

    let att = sign_reserve_reconcile_attestation(
        account.lease.lease_id, envelope.envelope_id, account.spent_units, LeU128::from_u64(700), 88, 195, &res_sk, &res_vk_bytes,
    ).unwrap();
    assert_eq!(
        reconcile_island_with_wan(&mut account, &envelope, LeU128::from_u64(700), 88, 201, &att, &res_vk_bytes, &pin),
        Err(SnowError::LeaseExpired)
    );
    assert_eq!(
        reconcile_island_with_wan(&mut account, &envelope, LeU128::from_u64(700), 88, 195, &att, &rogue_vk_bytes, &pin),
        Err(SnowError::UntrustedAttestationSigner)
    );
    assert_eq!(
        reconcile_island_with_wan(&mut account, &envelope, LeU128::from_u64(700), 88, 195, &att, &res_vk_bytes, &[]),
        Err(SnowError::UntrustedAttestationSigner)
    );
    let mut bad_sig = att;
    bad_sig.ml_dsa_65_sig[0] ^= 1;
    assert_eq!(
        reconcile_island_with_wan(&mut account, &envelope, LeU128::from_u64(700), 88, 195, &bad_sig, &res_vk_bytes, &pin),
        Err(SnowError::InvalidAttestation)
    );

    let total = reconcile_island_with_wan(&mut account, &envelope, LeU128::from_u64(700), 88, 195, &att, &res_vk_bytes, &pin).unwrap();
    assert_eq!(total, LeU128::from_u64(950));
    assert!(account.lease.is_reconciled_wan() && !account.lease.is_island_active());
    assert_eq!(apply_island_quota_spend(&mut account, LeU128::from_u64(1), 88, 195), Err(SnowError::LeaseAlreadyReconciled));
}

#[test]
fn dag_arena_transitive_chits_and_conflict_rejection() {
    let mut arena = DagArena::<32>::new();
    let genesis = AvalancheVertexHeader::new([[0u8; 32]; 4], 0, PAYLOAD_GUILD_CHARTER, 1, [0x01; 32]);
    let g_idx = arena.insert_vertex(genesis, [0x10; 32]).unwrap();

    let a_hdr = AvalancheVertexHeader::new([genesis.vertex_id, [0; 32], [0; 32], [0; 32]], 1, PAYLOAD_CHANNEL_VOUCHER, 2, [0x02; 32]);
    let b_hdr = AvalancheVertexHeader::new([genesis.vertex_id, [0; 32], [0; 32], [0; 32]], 1, PAYLOAD_CHANNEL_VOUCHER, 2, [0x03; 32]);
    let a_idx = arena.insert_vertex(a_hdr, [0x20; 32]).unwrap();
    let b_idx = arena.insert_vertex(b_hdr, [0x20; 32]).unwrap();
    let tip_hdr = AvalancheVertexHeader::new([a_hdr.vertex_id, [0; 32], [0; 32], [0; 32]], 1, PAYLOAD_TAX_SETTLEMENT, 3, [0x04; 32]);
    let t_idx = arena.insert_vertex(tip_hdr, [0x30; 32]).unwrap();

    for _ in 0..SNOW_BETA_2 {
        arena.record_poll_chit(t_idx, true).unwrap();
    }
    assert_eq!(arena.vertex_chits(t_idx), Some(SNOW_BETA_2 as u32));
    assert_eq!(arena.vertex_confidence(g_idx), Some(SNOW_BETA_2 as u32));
    assert!(arena.is_accepted(g_idx) && arena.is_accepted(a_idx) && arena.is_accepted(t_idx));
    assert!(arena.is_rejected(b_idx));
    assert!(!arena.is_strongly_preferred(b_idx));
    assert_eq!(arena.record_poll_chit(b_idx, true), Err(ArenaError::VertexRejected));
}

#[test]
fn radix_sync_partition_split_merge_under_2s_and_convergence() {
    let (mut set_a, mut set_b) = (RadixTicketSet::<64>::new(), RadixTicketSet::<64>::new());
    for i in 0..16u8 {
        let shared = valid_ticket(i.wrapping_mul(13).wrapping_add(1), i + 1, 10, 50);
        set_a.insert(shared).unwrap();
        set_b.insert(shared).unwrap();
    }
    for i in 0..8u8 {
        set_a.insert(valid_ticket(0xA0 + i, 50 + i, 10, 50)).unwrap();
        set_b.insert(valid_ticket(0xB0 + i, 80 + i, 10, 50)).unwrap();
    }
    let report = simulate_partition_split_merge(
        [0x77; 32], [0xAA; 32], [0xBB; 32], 60, &mut set_a, &mut set_b, 80, 0x51A0_2026,
    );
    assert!(report.sync_a_to_b.converged && report.sync_b_to_a.converged);
    assert_eq!(report.merged_ticket_count, 32);
    assert!(report.all_agreed && report.finalized_nodes == SIM_NODE_COUNT);
    assert!(report.double_spend_rejected);
    assert!(report.total_elapsed_ms < 2_000);

    let virtuous = simulate_100_node_convergence([0x01; 32], [0xAA; 32], [0xBB; 32], 100, 64, 0x1234_5678);
    assert_eq!((virtuous.rounds_executed, virtuous.finalized_nodes, virtuous.winning_vertex, virtuous.all_agreed), (SNOW_BETA_1, 100, [0xAA; 32], true));
    let contested = simulate_100_node_convergence([0x01; 32], [0xAA; 32], [0xBB; 32], 65, 200, 0x9E37_79B9);
    assert!(contested.finalized_nodes == 100 && contested.all_agreed && contested.rounds_executed >= SNOW_BETA_2);
}
