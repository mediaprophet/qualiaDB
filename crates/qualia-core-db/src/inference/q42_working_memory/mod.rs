// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Persistent `.q42` Spatial Working Memory Offload (`NS-WP4`, Monograph §4.5).
//!
//! Offloads multi-turn spatial entity state, coordinate reference frames, SI unit invariants,
//! bounding volumes, and turn revisions into canonical 48-byte `NQuin` records verified with
//! 5-field XOR parity so agent attention windows remain lean and entity drift fails closed.

pub mod entity_store;
pub mod mcp_bridge;

pub use entity_store::{
    SpatialEntityState, SpatialEntityStore, WorkingMemoryError, C_WM_PLANE,
    MAX_WORKING_MEMORY_ENTITIES, P_WM_BMAX_X, P_WM_BMAX_Y, P_WM_BMAX_Z, P_WM_BMIN_X, P_WM_BMIN_Y,
    P_WM_BMIN_Z, P_WM_ENERGY_RATIO, P_WM_FRAME, P_WM_MATERIAL_TAG, P_WM_SI_UNIT,
    P_WM_TEMPERATURE_K, P_WM_TURN_REV, QUINS_PER_ENTITY, SENTINEL_MAX_BYTES,
};
pub use mcp_bridge::{
    apply_turn_mutations, compute_nquin_merkle_root, decode_and_apply_turn,
    query_entities_in_frame, query_entity_state, restore_nquins, snapshot_nquins, EntityMutation,
    TurnCommitReceipt, WorkingMemoryBridgeError,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::cascaded_q42_decode::{RefFrame, SiUnits9};
    use crate::q_hash;

    fn sample_entity(name: &str, frame: RefFrame, unit: SiUnits9, turn: u64) -> SpatialEntityState {
        SpatialEntityState {
            subject_hash: q_hash(name),
            frame,
            si_unit: unit,
            bounds_min_m: [-1.5, 0.0, -2.0],
            bounds_max_m: [1.5, 3.0, 2.0],
            material_tag: q_hash("urn:qualia:mat:basalt"),
            energy_budget_ratio: 0.85,
            temperature_k: 293.15,
            turn_revision: turn,
        }
    }

    #[test]
    fn multi_turn_persistence_and_nquin_snapshot_restore_roundtrip() {
        let mut store = SpatialEntityStore::new();
        let river = sample_entity("urn:entity:cotter_river", RefFrame::WorldSpace, SiUnits9::SPECTRAL_RADIANCE, 1);
        let bank = sample_entity("urn:entity:granite_bank", RefFrame::WorldSpace, SiUnits9::IRRADIANCE, 1);
        let r1 = apply_turn_mutations(
            &mut store,
            1,
            &[EntityMutation::Upsert(river), EntityMutation::Upsert(bank)],
        )
        .expect("turn 1 commit");
        assert_eq!(r1.applied_count, 2);
        assert_eq!(r1.entity_count, 2);
        assert_eq!(r1.nquin_count, 2 * QUINS_PER_ENTITY);

        // Turn 2 updates river temperature while preserving frame and SI unit invariants.
        let mut river_t2 = river;
        river_t2.temperature_k = 288.4;
        river_t2.turn_revision = 2;
        let r2 = apply_turn_mutations(&mut store, 2, &[EntityMutation::Upsert(river_t2)])
            .expect("turn 2 commit");
        assert_ne!(r1.merkle_root, r2.merkle_root);

        // Snapshot -> restore yields identical deterministic state and Merkle root.
        let quins = snapshot_nquins(&store).expect("snapshot");
        assert!(quins.iter().all(|q| q.verify_ecc_parity()));
        let restored = restore_nquins(&quins).expect("restore");
        assert_eq!(restored, store);
        assert_eq!(
            query_entity_state(&restored, river.subject_hash).unwrap().temperature_k,
            288.4
        );
        assert_eq!(
            query_entities_in_frame(&restored, RefFrame::WorldSpace).len(),
            2
        );
        let quins2 = snapshot_nquins(&restored).expect("snapshot2");
        assert_eq!(compute_nquin_merkle_root(&quins), compute_nquin_merkle_root(&quins2));
    }

    #[test]
    fn restore_nquins_rejects_corrupted_5_field_parity_fail_closed() {
        let mut store = SpatialEntityStore::new();
        let e = sample_entity("urn:entity:fern", RefFrame::WorldSpace, SiUnits9::IRRADIANCE, 1);
        apply_turn_mutations(&mut store, 1, &[EntityMutation::Upsert(e)]).unwrap();
        let mut quins = snapshot_nquins(&store).unwrap();
        quins[3].parity ^= 0x40;
        assert!(matches!(
            restore_nquins(&quins),
            Err(WorkingMemoryError::ParityMismatch { index: 3, .. })
        ));
    }

    #[test]
    fn frame_mismatch_and_unit_mismatch_reject_atomically_without_partial_mutation() {
        let mut store = SpatialEntityStore::new();
        let a = sample_entity("urn:entity:a", RefFrame::WorldSpace, SiUnits9::RADIANCE, 1);
        let b = sample_entity("urn:entity:b", RefFrame::WorldSpace, SiUnits9::IRRADIANCE, 1);
        apply_turn_mutations(&mut store, 1, &[EntityMutation::Upsert(a), EntityMutation::Upsert(b)]).unwrap();

        let mut a_ok = a;
        a_ok.turn_revision = 2;
        a_ok.energy_budget_ratio = 0.5;
        let mut b_drift = b;
        b_drift.turn_revision = 2;
        b_drift.frame = RefFrame::ViewSpace;
        let err = apply_turn_mutations(
            &mut store,
            2,
            &[EntityMutation::Upsert(a_ok), EntityMutation::Upsert(b_drift)],
        )
        .unwrap_err();
        assert!(matches!(
            err,
            WorkingMemoryError::FrameMismatch {
                existing: RefFrame::WorldSpace,
                requested: RefFrame::ViewSpace,
                ..
            }
        ));
        // Atomicity check: entity `a` must still hold turn 1 state.
        assert_eq!(query_entity_state(&store, a.subject_hash).unwrap().energy_budget_ratio, 0.85);
        assert_eq!(query_entity_state(&store, a.subject_hash).unwrap().turn_revision, 1);

        // Explicit TransformFrame succeeds and advances turn.
        apply_turn_mutations(
            &mut store,
            3,
            &[EntityMutation::TransformFrame {
                subject_hash: b.subject_hash,
                target_frame: RefFrame::ViewSpace,
                bounds_min_m: [-1.0, -1.0, -1.0],
                bounds_max_m: [1.0, 1.0, 1.0],
            }],
        )
        .expect("explicit transform");
        assert_eq!(query_entity_state(&store, b.subject_hash).unwrap().frame, RefFrame::ViewSpace);

        // SI unit mismatch fails closed.
        let mut a_unit_bad = a;
        a_unit_bad.turn_revision = 4;
        a_unit_bad.si_unit = SiUnits9::VELOCITY;
        assert!(matches!(
            apply_turn_mutations(&mut store, 4, &[EntityMutation::Upsert(a_unit_bad)]),
            Err(WorkingMemoryError::UnitMismatch { .. })
        ));
    }

    #[test]
    fn decode_and_apply_turn_catches_cross_turn_frame_drift() {
        let mut store = SpatialEntityStore::new();
        let t1 = "@node water frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=24 loop_max=31 depth_read=false conserve=true energy_ratio=0.9";
        let (_, r1) = decode_and_apply_turn(&mut store, 1, t1, [-5.0, -1.0, -5.0], [5.0, 1.0, 5.0])
            .expect("turn 1");
        assert_eq!(r1.entity_count, 1);

        let t2_drift = "@node water frame=ViewSpace unit=W.sr-1.m-2.nm-1 steps=24 loop_max=31 depth_read=false conserve=true energy_ratio=0.88";
        let err = decode_and_apply_turn(&mut store, 2, t2_drift, [-5.0, -1.0, -5.0], [5.0, 1.0, 5.0])
            .unwrap_err();
        assert!(matches!(
            err,
            WorkingMemoryBridgeError::Memory(WorkingMemoryError::FrameMismatch { .. })
        ));
    }

    #[test]
    fn round1_regressions_float_padding_intraturn_conflict_and_stale_remove() {
        use crate::foundation::frame_layout::pack_float_object;
        // 1. Non-zero bits [32..59] in INLINE_TAG_FLOAT rejected on restore_nquins.
        let mut store = SpatialEntityStore::new();
        let e = sample_entity("urn:entity:pad", RefFrame::WorldSpace, SiUnits9::RADIANCE, 2);
        apply_turn_mutations(&mut store, 2, &[EntityMutation::Upsert(e)]).unwrap();
        let mut quins = snapshot_nquins(&store).unwrap();
        let idx = quins.iter().position(|q| q.predicate == P_WM_ENERGY_RATIO).unwrap();
        quins[idx].object |= 1u64 << 44;
        quins[idx].recalculate_parity();
        assert!(matches!(
            restore_nquins(&quins),
            Err(WorkingMemoryError::InvalidEncoding { predicate: P_WM_ENERGY_RATIO, .. })
        ));

        // 2. Non-zero high bits [32..59] in @nquin energyRatio rejected in decode_and_apply_turn.
        let bad_energy_obj = pack_float_object(0.5) | (1u64 << 40);
        let mut s2 = SpatialEntityStore::new();
        let p_er = crate::inference::cascaded_q42_decode::P_Q42_ENERGY_RATIO;
        let bad_draft2 = format!("@nquin e 0x123 {p_er:#x} {bad_energy_obj:#x}");
        assert!(matches!(
            decode_and_apply_turn(&mut s2, 1, &bad_draft2, [0.0; 3], [1.0; 3]),
            Err(WorkingMemoryBridgeError::Memory(WorkingMemoryError::InvalidEncoding { .. }))
        ));

        // 3. Conflicting intra-turn frame / si_unit rejected.
        let conflict_frame = "\
@node dup frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true
@node dup frame=ViewSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true
";
        assert!(matches!(
            decode_and_apply_turn(&mut s2, 1, conflict_frame, [0.0; 3], [1.0; 3]),
            Err(WorkingMemoryBridgeError::Memory(WorkingMemoryError::ConflictingField { .. }))
        ));
        let conflict_unit = "\
@node dup2 frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true
@node dup2 frame=WorldSpace unit=m.s-1 loop_max=31 depth_read=false conserve=true
";
        assert!(matches!(
            decode_and_apply_turn(&mut s2, 1, conflict_unit, [0.0; 3], [1.0; 3]),
            Err(WorkingMemoryBridgeError::Memory(WorkingMemoryError::ConflictingField { .. }))
        ));

        // 4. Stale Remove (turn < current_turn) rejected fail-closed without removing entity.
        let err = apply_turn_mutations(&mut store, 1, &[EntityMutation::Remove { subject_hash: e.subject_hash }])
            .unwrap_err();
        assert!(matches!(err, WorkingMemoryError::StaleTurnRevision { current: 2, attempted: 1, .. }));
        assert!(query_entity_state(&store, e.subject_hash).is_some());

        // 5. Stale TransformFrame across entities (A@1, B@3, transform A@2) rejected fail-closed.
        let mut s3 = SpatialEntityStore::new();
        let a = sample_entity("urn:entity:tf_a", RefFrame::WorldSpace, SiUnits9::RADIANCE, 1);
        let b = sample_entity("urn:entity:tf_b", RefFrame::WorldSpace, SiUnits9::RADIANCE, 3);
        apply_turn_mutations(&mut s3, 1, &[EntityMutation::Upsert(a)]).unwrap();
        apply_turn_mutations(&mut s3, 3, &[EntityMutation::Upsert(b)]).unwrap();
        let tf_err = apply_turn_mutations(
            &mut s3,
            2,
            &[EntityMutation::TransformFrame {
                subject_hash: a.subject_hash,
                target_frame: RefFrame::ViewSpace,
                bounds_min_m: [-1.0; 3],
                bounds_max_m: [1.0; 3],
            }],
        )
        .unwrap_err();
        assert!(matches!(tf_err, WorkingMemoryError::StaleTurnRevision { current: 3, attempted: 2, .. }));
        assert_eq!(query_entity_state(&s3, a.subject_hash).unwrap().frame, RefFrame::WorldSpace);

        // 6. Conflicting intra-turn energy_ratio rejected fail-closed.
        let conflict_er = "\
@node er_dup frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true energy_ratio=0.5
@node er_dup frame=WorldSpace unit=W.m-2 loop_max=31 depth_read=false conserve=true energy_ratio=0.8
";
        assert!(matches!(
            decode_and_apply_turn(&mut s3, 4, conflict_er, [0.0; 3], [1.0; 3]),
            Err(WorkingMemoryBridgeError::Memory(WorkingMemoryError::ConflictingField { .. }))
        ));

        // 7. Repro A: turn < store.current_turn() fails closed even when entity rev > current_turn.
        let mut s4 = SpatialEntityStore::new();
        let e3 = sample_entity("urn:entity:t3", RefFrame::WorldSpace, SiUnits9::RADIANCE, 3);
        apply_turn_mutations(&mut s4, 3, &[EntityMutation::Upsert(e3)]).unwrap();
        let e5 = sample_entity("urn:entity:t5", RefFrame::WorldSpace, SiUnits9::RADIANCE, 5);
        assert!(matches!(
            apply_turn_mutations(&mut s4, 2, &[EntityMutation::Upsert(e5)]),
            Err(WorkingMemoryError::StaleTurnRevision { current: 3, attempted: 2, .. })
        ));
        assert_eq!(s4.current_turn(), 3);
        assert!(query_entity_state(&s4, e5.subject_hash).is_none());

        // 8. Repro B: empty batch / empty draft at stale turn fails closed.
        assert!(matches!(
            apply_turn_mutations(&mut s4, 1, &[]),
            Err(WorkingMemoryError::StaleTurnRevision { current: 3, attempted: 1, .. })
        ));
        assert!(matches!(
            decode_and_apply_turn(&mut s4, 1, "", [0.0; 3], [1.0; 3]),
            Err(WorkingMemoryBridgeError::Memory(WorkingMemoryError::StaleTurnRevision { current: 3, attempted: 1, .. }))
        ));

        // 9. Signed-zero (-0.0 vs +0.0) energy_ratio mismatch rejected bitwise on restore.
        let mut qz = snapshot_nquins(&s4).unwrap();
        let mut neg_zero = qz.iter().copied().find(|q| q.predicate == P_WM_ENERGY_RATIO).unwrap();
        neg_zero.object = pack_float_object(-0.0f32);
        neg_zero.recalculate_parity();
        let mut pos_zero = neg_zero;
        pos_zero.object = pack_float_object(0.0f32);
        pos_zero.recalculate_parity();
        qz.retain(|q| q.predicate != P_WM_ENERGY_RATIO);
        qz.push(pos_zero);
        qz.push(neg_zero);
        assert!(matches!(
            restore_nquins(&qz),
            Err(WorkingMemoryError::ConflictingField { predicate: P_WM_ENERGY_RATIO, .. })
        ));
    }
}
