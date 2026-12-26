// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Unit tests covering `aserti3-2d` lag, Sybil guild-splitting, `t+2` epoch-boundary hopping,
//! real `ML-DSA-65` worker pledges, `V4` RAT/LRAT `.lrat` parser, and SHACL/N3 schema audit.

use super::*;
use ml_dsa::ExpandedSigningKey;
use qualia_juris::{build_inclusion_proof, compute_sorted_merkle_root};
use qualia_vault::encode_mldsa65_vk;

fn mk_keys(seed: u8) -> (ExpandedSigningKey<MlDsa65>, [u8; ML_DSA_65_PK_LEN], [u8; 32]) {
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[seed; 32].into());
    let pk = encode_mldsa65_vk(&sk.verifying_key().clone());
    (sk, pk, *blake3::hash(&pk).as_bytes())
}

fn sign_charter(seed: u8, c: &PouwGuildCharter, iat: u64, exp: u64) -> ([u8; 32], GuildCharterEndorsement) {
    let (sk, pk, id) = mk_keys(seed);
    let sig = sk.sign_deterministic(&charter_endorsement_message(c, iat, exp), CTX_GUILD_CHARTER_ENDORSEMENT).unwrap();
    let mut sb = [0u8; ML_DSA_65_SIG_LEN];
    sb.copy_from_slice(sig.encode().as_slice());
    (id, GuildCharterEndorsement { fiduciary_pk_bytes: pk, signature_bytes: sb, issued_at_epoch: iat, expires_at_epoch: exp })
}

#[test]
fn asert_lag_sybil_split_and_epoch_boundary_hopping() {
    assert!(normalize_guild_asert_difficulty(1_000_000, 100, 100, 10_001).is_err());
    assert_eq!(normalize_guild_asert_difficulty(1_000, 200, 100, 3_500), Ok(2_000));
    assert_eq!(normalize_guild_asert_difficulty(1_000, 1, 1, 3_501), Ok(1_001));
    let fast = qualia_pouw::aserti3_2d_next_target(1_000_000, 60, 1, 120, 60);
    let slow = qualia_pouw::aserti3_2d_next_target(1_000_000, 180, 1, 120, 60);
    assert!(fast < 1_000_000 && slow > 1_000_000);

    // Sybil guild-splitting (0x0001 at 35% + clone 0x000A at 35%) yields identical per-Joule ticket rate.
    let d_0001 = normalize_guild_asert_difficulty(1_000_000, 100, 100, 3_500).unwrap();
    let d_000a_same_j = normalize_guild_asert_difficulty(1_000_000, 100, 100, 3_500).unwrap();
    let d_000a_half_j = normalize_guild_asert_difficulty(1_000_000, 100, 50, 3_500).unwrap();
    let d_surge_70 = normalize_guild_asert_difficulty(1_000_000, 100, 100, 7_000).unwrap();
    assert_eq!(d_0001, d_000a_same_j);
    assert_eq!(d_000a_half_j, d_0001 * 2);
    assert_eq!(d_surge_70, d_0001 * 2);

    let mut reg = GuildRegistry::<8>::with_founding_guilds();
    let mut c = *reg.get(GUILD_OPEN_MEDICINE).unwrap();
    c.guild_id = 0x000A;
    c.allowed_verifier_mask = VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_LRAT_PROOF_CHECK;
    let (_, _, id1) = mk_keys(0x11);
    let (_, _, id2) = mk_keys(0x22);
    c.steward_fiduciary_quorum_root = compute_steward_quorum_root(&[id1, id2]).unwrap();
    let job_a = QueuedGuildJob {
        job_id: [2; 32],
        guild_id: 0x000A,
        required_verifier_mask: VERIFIER_LRAT_PROOF_CHECK,
        bioregion_cb_usri: 42,
        working_set_bytes: 1_024,
        estimated_millijoules: 500,
    };
    let leaf = job_a.queue_leaf_digest();
    c.active_job_queue_merkle_root = compute_sorted_merkle_root(&[leaf]).unwrap();
    let (_, e1) = sign_charter(0x11, &c, 10, 50);
    let (_, e2) = sign_charter(0x22, &c, 10, 50);
    reg.register_chartered_guild(c, &[e1, e2], &[id1, id2], 12).unwrap();

    let (wsk, wpk, wid) = mk_keys(0x44);
    let mut alloc = WorkerGuildAllocation {
        worker_commitment_id: wid,
        primary_guild_id: 0x000A,
        secondary_guild_id: GUILD_OPEN_MEDICINE,
        g0_self_clean_bps: 2_500,
        energy_schedule_flags: ENERGY_FLAG_SOLAR_SURPLUS_ONLY,
        effective_from_epoch: 12,
        bioregion_affinity_cb_usri: 42,
        reserved_pad: 0,
        max_daily_millijoules: 5_000,
        pledge_signature_digest: [0; 32],
    };
    let wsig = wsk.sign_deterministic(&worker_allocation_signing_message(&alloc), CTX_WORKER_GUILD_PLEDGE).unwrap();
    let mut wsb = [0u8; ML_DSA_65_SIG_LEN];
    wsb.copy_from_slice(wsig.encode().as_slice());
    alloc.pledge_signature_digest = *blake3::hash(&wsb).as_bytes();
    validate_worker_allocation(&alloc, &wpk, &wsb, 10, true, &reg).unwrap();
    assert_eq!(validate_worker_allocation(&alloc, &wpk, &wsb, 11, true, &reg), Err(GuildError::AllocationDelayNotMet));
    let mut bad_wsb = wsb;
    bad_wsb[0] ^= 1;
    assert_eq!(validate_worker_allocation(&alloc, &wpk, &bad_wsb, 10, true, &reg), Err(GuildError::InvalidPledgeSignature));

    let proof = build_inclusion_proof(&[leaf], 0).unwrap();
    assert!(select_next_guild_job(&alloc, &reg, &[job_a], &[proof], 11, ENERGY_FLAG_SOLAR_SURPLUS_ONLY, 1_000, false, 0).is_none());
    assert_eq!(select_next_guild_job(&alloc, &reg, &[job_a], &[proof], 12, ENERGY_FLAG_SOLAR_SURPLUS_ONLY, 1_000, false, 0).unwrap().job_id, [2; 32]);
    assert!(select_next_guild_job(&alloc, &reg, &[job_a], &[proof], 12, 0, 1_000, false, 0).is_none());
    assert!(select_next_guild_job(&alloc, &reg, &[job_a], &[proof], 12, ENERGY_FLAG_SOLAR_SURPLUS_ONLY, 499, false, 0).is_none());
}

#[test]
fn v4_lrat_rat_text_parser_and_schema_syntax_audit() {
    let formula: [&[i32]; 4] = [&[1, 2], &[-1, 2], &[1, -2], &[-1, -2]];
    let text = "c rup unsat\n5 2 0 1 2 0\n6 -2 0 3 4 0\n7 0 5 6 0\n";
    let (mut lb, mut ab, mut db, mut ps) = ([0i32; 16], [0i32; 16], [0u32; 8], [ParsedLratStep::default(); 8]);
    let count = parse_lrat_text_into(text, &mut lb, &mut ab, &mut db, &mut ps).unwrap();
    let steps: [LratProofStep<'_>; 3] = core::array::from_fn(|i| ps[i].as_proof_step(&lb, &ab, &db));
    assert_eq!(count, 3);
    let commit = compute_lrat_proof_commitment(9, &[0x55; 32], &formula, &steps);
    let (mut slots, mut assign, mut trail) = ([LratClauseSlot::default(); 16], [0i8; 8], [0u32; 7]);
    verify_v4_lrat_proof_check(9, &[0x55; 32], &commit, &formula, &steps, &mut slots, &mut assign, &mut trail).unwrap();

    let rat_f: [&[i32]; 5] = [&[1, 2], &[-1, 2], &[1, -2], &[-1, -2], &[-3, 1, 2]];
    let rat_s = [
        LratProofStep { clause: LratClause { id: 6, literals: &[3] }, antecedents: &[-5, 1], delete_ids: &[] },
        LratProofStep { clause: LratClause { id: 7, literals: &[2] }, antecedents: &[1, 2], delete_ids: &[1, 2] },
        LratProofStep { clause: LratClause { id: 8, literals: &[-2] }, antecedents: &[3, 4], delete_ids: &[3, 4] },
        LratProofStep { clause: LratClause { id: 9, literals: &[] }, antecedents: &[7, 8], delete_ids: &[] },
    ];
    let rc = compute_lrat_proof_commitment(1, &[0x77; 32], &rat_f, &rat_s);
    verify_v4_lrat_proof_check(1, &[0x77; 32], &rc, &rat_f, &rat_s, &mut slots, &mut assign, &mut trail).unwrap();
    let bad_rat = [LratProofStep { clause: LratClause { id: 6, literals: &[3] }, antecedents: &[1], delete_ids: &[] }, rat_s[1], rat_s[2], rat_s[3]];
    let bad_rc = compute_lrat_proof_commitment(1, &[0x77; 32], &rat_f, &bad_rat);
    assert_eq!(verify_v4_lrat_proof_check(1, &[0x77; 32], &bad_rc, &rat_f, &bad_rat, &mut slots, &mut assign, &mut trail), Err(GuildError::V4LratUnsoundStep));

    let forbidden_word = concat!("sov", "ereign");
    for (src, is_n3) in [(SHACL_SAFETY_SIEVE_TTL, false), (N3_ASERT_RULES, true)] {
        let low = src.to_ascii_lowercase();
        assert!(!low.contains("owl:") && !low.contains(forbidden_word) && !low.contains("http://qualia.org"));
        assert!(src.contains("3500") && src.contains("2500"));
        if !is_n3 {
            for req in [
                "https://qualia.org/currency/AUD", "minEpochShareBps", "shaclSafetySieve",
                "guildCrest", "primaryGuildId", "secondaryGuildId", "workerCommitmentId",
                "pledgeSignatureDigest", "16777216",
            ] {
                assert!(src.contains(req), "missing {req}");
            }
            assert!(!src.contains("odrl:partOf"));
        } else {
            for req in [
                "math:notGreaterThan 3500", "math:integerQuotient",
                "zeroHumanPhiVerified", "toxinTrieIntersectionEmpty", "qguild:Admissible",
            ] {
                assert!(src.contains(req), "missing {req}");
            }
            assert!(!src.contains("math:lessThan 3501"));
        }
        let (mut b, mut p, mut k) = (0i32, 0i32, 0i32);
        for ch in src.chars() {
            match ch {
                '{' => b += 1, '}' => b -= 1,
                '(' => p += 1, ')' => p -= 1,
                '[' => k += 1, ']' => k -= 1,
                _ => {}
            }
            assert!(b >= 0 && p >= 0 && k >= 0);
        }
        assert_eq!((b, p, k), (0, 0, 0));
    }
}
