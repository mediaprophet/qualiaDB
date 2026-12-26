// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap Q16.16 O-LoRA basis orthogonality checker, deterministic `.q42` `NQuin` emitter,
//! and pinned `ML-DSA-65` trunk forge energy receipt verification.

use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_p64_runtime::{encode_nquin_le, P64Error};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, NQuin, ML_DSA_65_SIG_LEN};
use sha2::{Digest, Sha256};

use crate::seed_episode_meta;

/// FIPS 204 signing context for trunk forge energy receipts (binds epoch and ruleset digest).
pub const TRUNK_ENERGY_RECEIPT_MLDSA_CTX: &[u8] = b"qualia-p64-trunks/energy-receipt/v2";
/// Active parameter compute tier matching `ComputeWeightTier::Moe26b35bActive` (`4`).
pub const ACTIVE_PARAM_TIER_MOE_26B_35B: u8 = 4;
/// Canonical `.q42` `NQuin` record byte length (`48`).
pub const Q42_NQUIN_BYTES: usize = 48;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum P64TrunkError {
    Runtime(P64Error),
    InvalidDimensions,
    ToleranceNegative,
    BasisNotOrthonormal { row_a: usize, row_b: usize },
    AdapterNotOrthogonal { adapter_row: usize, basis_row: usize },
    IdenticalHostBackbones,
    ZeroRulesDigest,
    InvalidEnergyReceipt,
    UntrustedMeteringAuthority,
    ArithmeticOverflow,
    InvalidCompiledWeightBytes,
}

impl From<P64Error> for P64TrunkError {
    #[inline]
    fn from(err: P64Error) -> Self { Self::Runtime(err) }
}

fn checked_dot_q32(a: &[i32], b: &[i32]) -> Result<i128, P64TrunkError> {
    let mut dot_q32 = 0i128;
    let mut k = 0usize;
    while k < a.len() {
        let prod = (a[k] as i128)
            .checked_mul(b[k] as i128)
            .ok_or(P64TrunkError::ArithmeticOverflow)?;
        dot_q32 = dot_q32.checked_add(prod).ok_or(P64TrunkError::ArithmeticOverflow)?;
        k += 1;
    }
    Ok(dot_q32)
}

/// Pure-integer `Q16.16` check that all rows of `basis_rows_q16` (`num_rows x cols`) are
/// orthonormal within `tol_q16`: `|<row_i, row_j> - delta_ij| <= tol_q16`.
pub fn check_lora_orthogonality(
    basis_rows_q16: &[i32],
    num_rows: usize,
    cols: usize,
    tol_q16: i32,
) -> Result<(), P64TrunkError> {
    if num_rows == 0 || cols == 0 { return Err(P64TrunkError::InvalidDimensions); }
    if tol_q16 < 0 { return Err(P64TrunkError::ToleranceNegative); }
    let expected = num_rows.checked_mul(cols).ok_or(P64TrunkError::InvalidDimensions)?;
    if basis_rows_q16.len() != expected { return Err(P64TrunkError::InvalidDimensions); }
    let tol_q32 = (tol_q16 as u128) << 16;
    let one_q32 = 1i128 << 32;
    let mut i = 0usize;
    while i < num_rows {
        let ri = &basis_rows_q16[i * cols..(i + 1) * cols];
        let mut j = i;
        while j < num_rows {
            let rj = &basis_rows_q16[j * cols..(j + 1) * cols];
            let dot_q32 = checked_dot_q32(ri, rj)?;
            let target = if i == j { one_q32 } else { 0i128 };
            if dot_q32.abs_diff(target) > tol_q32 {
                return Err(P64TrunkError::BasisNotOrthonormal { row_a: i, row_b: j });
            }
            j += 1;
        }
        i += 1;
    }
    Ok(())
}

/// Zero-heap `Q16.16` check over row slices `&[&[i32]]`, returning `(num_rows, cols)` on success.
pub fn check_lora_orthogonality_rows(
    rows_q16: &[&[i32]],
    tol_q16: i32,
) -> Result<(usize, usize), P64TrunkError> {
    if rows_q16.is_empty() || rows_q16[0].is_empty() { return Err(P64TrunkError::InvalidDimensions); }
    if tol_q16 < 0 { return Err(P64TrunkError::ToleranceNegative); }
    let cols = rows_q16[0].len();
    for row in rows_q16 {
        if row.len() != cols { return Err(P64TrunkError::InvalidDimensions); }
    }
    let tol_q32 = (tol_q16 as u128) << 16;
    let one_q32 = 1i128 << 32;
    let mut i = 0usize;
    while i < rows_q16.len() {
        let mut j = i;
        while j < rows_q16.len() {
            let dot_q32 = checked_dot_q32(rows_q16[i], rows_q16[j])?;
            let target = if i == j { one_q32 } else { 0i128 };
            if dot_q32.abs_diff(target) > tol_q32 {
                return Err(P64TrunkError::BasisNotOrthonormal { row_a: i, row_b: j });
            }
            j += 1;
        }
        i += 1;
    }
    Ok((rows_q16.len(), cols))
}

/// Checks that every row of `adapter_rows_q16` (`adapter_rows x cols`) is orthogonal to every
/// row of `basis_rows_q16` (`basis_rows x cols`) within `tol_q16`.
pub fn check_lora_adapter_orthogonal_to_basis(
    adapter_rows_q16: &[i32],
    adapter_rows: usize,
    basis_rows_q16: &[i32],
    basis_rows: usize,
    cols: usize,
    tol_q16: i32,
) -> Result<(), P64TrunkError> {
    if adapter_rows == 0 || basis_rows == 0 || cols == 0 { return Err(P64TrunkError::InvalidDimensions); }
    if tol_q16 < 0 { return Err(P64TrunkError::ToleranceNegative); }
    let a_len = adapter_rows.checked_mul(cols).ok_or(P64TrunkError::InvalidDimensions)?;
    let b_len = basis_rows.checked_mul(cols).ok_or(P64TrunkError::InvalidDimensions)?;
    if adapter_rows_q16.len() != a_len || basis_rows_q16.len() != b_len { return Err(P64TrunkError::InvalidDimensions); }
    let tol_q32 = (tol_q16 as u128) << 16;
    let mut i = 0usize;
    while i < adapter_rows {
        let ra = &adapter_rows_q16[i * cols..(i + 1) * cols];
        let mut j = 0usize;
        while j < basis_rows {
            let rb = &basis_rows_q16[j * cols..(j + 1) * cols];
            let dot_q32 = checked_dot_q32(ra, rb)?;
            if dot_q32.abs_diff(0i128) > tol_q32 {
                return Err(P64TrunkError::AdapterNotOrthogonal { adapter_row: i, basis_row: j });
            }
            j += 1;
        }
        i += 1;
    }
    Ok(())
}

/// Signed metering-authority energy receipt bound to backbone, corpus, ruleset, and epoch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrunkEnergyReceipt {
    pub host_backbone_sha256: [u8; 32],
    pub corpus_root_sha256: [u8; 32],
    pub rules_sha256: [u8; 32],
    pub epoch: u64,
    pub forge_energy_mwh: u64,
    pub energy_cert_sha256: [u8; 32],
    pub meter_pk_digest: [u8; 32],
    pub mldsa_sig: [u8; ML_DSA_65_SIG_LEN],
}

impl TrunkEnergyReceipt {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"qualia-p64-trunks/energy-receipt-digest/v2\0");
        h.update(self.host_backbone_sha256);
        h.update(self.corpus_root_sha256);
        h.update(self.rules_sha256);
        h.update(self.epoch.to_le_bytes());
        h.update(self.forge_energy_mwh.to_le_bytes());
        h.update(self.energy_cert_sha256);
        h.update(self.meter_pk_digest);
        h.finalize().into()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sign(
        host_backbone_sha256: [u8; 32],
        corpus_root_sha256: [u8; 32],
        rules_sha256: [u8; 32],
        epoch: u64,
        forge_energy_mwh: u64,
        energy_cert_sha256: [u8; 32],
        meter_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> Result<Self, P64TrunkError> {
        if host_backbone_sha256 == [0u8; 32]
            || corpus_root_sha256 == [0u8; 32]
            || rules_sha256 == [0u8; 32]
            || energy_cert_sha256 == [0u8; 32]
            || epoch == 0
            || forge_energy_mwh == 0
        {
            return Err(P64TrunkError::InvalidEnergyReceipt);
        }
        let meter_pk_digest = *blake3::hash(&encode_mldsa65_vk(&meter_sk.verifying_key())).as_bytes();
        let mut r = Self {
            host_backbone_sha256,
            corpus_root_sha256,
            rules_sha256,
            epoch,
            forge_energy_mwh,
            energy_cert_sha256,
            meter_pk_digest,
            mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        };
        let sig = meter_sk
            .sign_deterministic(&r.signing_digest(), TRUNK_ENERGY_RECEIPT_MLDSA_CTX)
            .map_err(|_| P64TrunkError::InvalidEnergyReceipt)?;
        r.mldsa_sig.copy_from_slice(sig.encode().as_slice());
        Ok(r)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn verify_pinned(
        &self,
        expected_backbone_sha256: &[u8; 32],
        expected_corpus_root_sha256: &[u8; 32],
        expected_rules_sha256: &[u8; 32],
        expected_epoch: u64,
        meter_vk: &MlDsaVerifyingKey<MlDsa65>,
        pinned_meter_pk_digests: &[[u8; 32]],
    ) -> Result<(), P64TrunkError> {
        if pinned_meter_pk_digests.is_empty() {
            return Err(P64TrunkError::UntrustedMeteringAuthority);
        }
        let actual_pk_digest = *blake3::hash(&encode_mldsa65_vk(meter_vk)).as_bytes();
        let mut pinned = false;
        for p in pinned_meter_pk_digests {
            pinned |= !ct_eq_32(p, &[0u8; 32]) && ct_eq_32(&actual_pk_digest, p);
        }
        if !pinned || !ct_eq_32(&self.meter_pk_digest, &actual_pk_digest) {
            return Err(P64TrunkError::UntrustedMeteringAuthority);
        }
        if self.forge_energy_mwh == 0
            || self.epoch == 0
            || self.epoch != expected_epoch
            || self.energy_cert_sha256 == [0u8; 32]
            || self.rules_sha256 == [0u8; 32]
            || !ct_eq_32(&self.host_backbone_sha256, expected_backbone_sha256)
            || !ct_eq_32(&self.corpus_root_sha256, expected_corpus_root_sha256)
            || !ct_eq_32(&self.rules_sha256, expected_rules_sha256)
        {
            return Err(P64TrunkError::InvalidEnergyReceipt);
        }
        let enc = EncodedSignature::<MlDsa65>::try_from(self.mldsa_sig.as_slice())
            .map_err(|_| P64TrunkError::InvalidEnergyReceipt)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc)
            .ok_or(P64TrunkError::InvalidEnergyReceipt)?;
        if !meter_vk.verify_with_context(&self.signing_digest(), TRUNK_ENERGY_RECEIPT_MLDSA_CTX, &sig) {
            return Err(P64TrunkError::InvalidEnergyReceipt);
        }
        Ok(())
    }
}

/// External pinned issuer + metering-authority auth bundle for trunk compilation.
#[derive(Copy, Clone, Debug)]
pub struct TrunkCompileAuth<'a> {
    pub issuer_sk: &'a ExpandedSigningKey<MlDsa65>,
    pub pinned_issuer_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub expected_issuer_pk_digest: &'a [u8; 32],
    pub metering_authority_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub pinned_metering_pk_digests: &'a [[u8; 32]],
    pub qwen4_energy_receipt: &'a TrunkEnergyReceipt,
    pub gemma4_energy_receipt: &'a TrunkEnergyReceipt,
}

/// Emits one deterministic `.q42` `NQuin` tuple for seed episode `index`.
#[inline]
pub fn emit_seed_corpus_nquin(index: usize, temporal_epoch: u64) -> Option<NQuin> {
    seed_episode_meta(index).map(|m| m.to_nquin(temporal_epoch))
}

/// Zero-heap batch emitter writing deterministic `.q42` `NQuin` tuples into `out`.
pub fn emit_seed_corpus_q42_slice(start_index: usize, out: &mut [NQuin], temporal_epoch: u64) -> usize {
    let mut written = 0usize;
    while written < out.len() {
        let Some(nq) = emit_seed_corpus_nquin(start_index + written, temporal_epoch) else { break };
        out[written] = nq;
        written += 1;
    }
    written
}

/// Zero-heap batch emitter writing canonical 48-byte LE `.q42` `NQuin` records into `out`.
pub fn emit_seed_corpus_q42_bytes(
    start_index: usize,
    out: &mut [[u8; Q42_NQUIN_BYTES]],
    temporal_epoch: u64,
) -> usize {
    let mut written = 0usize;
    while written < out.len() {
        let Some(nq) = emit_seed_corpus_nquin(start_index + written, temporal_epoch) else { break };
        out[written] = encode_nquin_le(&nq);
        written += 1;
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        compile_fundamentals_trunks, compute_matryoshka_lod_offsets, compute_seed_corpus_root,
        format_seed_episode_vibescript_into, seed_episode_nquins, EpisodeCategory,
        SEED_CORPUS_COUNT,
    };
    use qualia_p64_runtime::{
        verify_p64_cartridge_manifest, MATRYOSHKA_LOD0_NOMINAL_BYTES, MATRYOSHKA_LOD3_NOMINAL_BYTES,
    };
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    const REAL_RULES_N3: &[u8] = include_bytes!("../../../core-ontologies/p64-fundamentals-rules.n3");
    fn sha256(data: &[u8]) -> [u8; 32] { Sha256::digest(data).into() }

    #[test]
    fn seed_corpus_multi_triple_vibescript_and_real_sha256_root() {
        let mut counts = [0usize; 4];
        let mut buf_vs = [0u8; 512];
        for i in 0..SEED_CORPUS_COUNT {
            let ep = seed_episode_meta(i).unwrap();
            assert!(ep.radiative_sum_bps <= 10_000);
            counts[(EpisodeCategory::from_u8(ep.category).unwrap().as_u8() - 1) as usize] += 1;
        }
        assert_eq!(counts, [600, 350, 300, 250]);
        for idx in [0, 600, 950, 1_250] {
            let b = seed_episode_nquins(idx, 1_766_700_000).unwrap();
            assert!(b.iter().all(|n| n.subject_id != 0 && n.predicate_id != 0 && n.object_id != 0));
            let n = format_seed_episode_vibescript_into(idx, &mut buf_vs).unwrap();
            let s = core::str::from_utf8(&buf_vs[..n]).unwrap();
            assert!(s.contains("prov:wasAttributedTo") && s.contains("0xD90501"));
        }
        let root = compute_seed_corpus_root();
        assert_eq!(root, compute_seed_corpus_root());
        assert_ne!(root, [0u8; 32]);
        let mut buf = [NQuin { subject_id: 0, predicate_id: 0, object_id: 0, graph_context_id: 0, temporal_epoch: 0, flags_and_tier: 0 }; 4];
        assert_eq!(emit_seed_corpus_q42_slice(1_498, &mut buf, 1_766_700_000), 2);
        let mut raw = [[0u8; 48]; 2];
        assert_eq!(emit_seed_corpus_q42_bytes(0, &mut raw, 1_766_700_000), 2);
        assert_ne!(raw[0], raw[1]);
    }

    #[test]
    fn lora_orthogonality_checks_q16_and_overflow_safety() {
        let one = 1i32 << 16;
        assert_eq!(check_lora_orthogonality(&[one, 0, 0, one], 2, 2, 16), Ok(()));
        assert_eq!(check_lora_orthogonality(&[i32::MIN], 1, 1, 16), Err(P64TrunkError::BasisNotOrthonormal { row_a: 0, row_b: 0 }));
        assert!(matches!(check_lora_orthogonality(&[one, 0, one / 2, one], 2, 2, 16), Err(P64TrunkError::BasisNotOrthonormal { .. })));
        assert!(matches!(check_lora_orthogonality(&[one / 2, 0, 0, one], 2, 2, 16), Err(P64TrunkError::BasisNotOrthonormal { row_a: 0, row_b: 0 })));
        let basis_r1 = [one, 0, 0];
        assert_eq!(check_lora_adapter_orthogonal_to_basis(&[0, one, 0], 1, &basis_r1, 1, 3, 16), Ok(()));
        assert!(matches!(check_lora_adapter_orthogonal_to_basis(&[one / 4, one, 0], 1, &basis_r1, 1, 3, 16), Err(P64TrunkError::AdapterNotOrthogonal { .. })));
        assert_eq!(compute_matryoshka_lod_offsets(63), Err(P64TrunkError::InvalidCompiledWeightBytes));
        assert_eq!(compute_matryoshka_lod_offsets(64), Ok([3, 10, 27, 64]));
        assert_eq!(compute_matryoshka_lod_offsets(MATRYOSHKA_LOD0_NOMINAL_BYTES), Ok([MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024, 128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES]));
    }

    #[test]
    fn compile_trunks_checks_basis_rules_lod_and_pins() {
        assert!(REAL_RULES_N3.len() > 10_000);
        let rules_sha = sha256(REAL_RULES_N3);
        let seed = VaultMasterSeed::from_bytes([0x64u8; 32]);
        let (iss_sk, iss_vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 5, b"p64-trunks");
        let iss_pin = *blake3::hash(&encode_mldsa65_vk(&iss_vk)).as_bytes();
        let (m_sk, m_vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 6, b"p64-meter");
        let m_pin = *blake3::hash(&encode_mldsa65_vk(&m_vk)).as_bytes();
        let (_, rogue_vk) = seed.derive_mldsa65_keypair(VaultBranch::MutualCredit, 6, b"rogue");
        let (qwen4_bb, gemma4_bb) = (sha256(b"host:qwen4"), sha256(b"host:gemma4"));
        let root = compute_seed_corpus_root();
        let q_e = TrunkEnergyReceipt::sign(qwen4_bb, root, rules_sha, 1_766_700_000, 1_250, sha256(b"cert:q4"), &m_sk).unwrap();
        let g_e = TrunkEnergyReceipt::sign(gemma4_bb, root, rules_sha, 1_766_700_000, 1_080, sha256(b"cert:g4"), &m_sk).unwrap();
        let m_pins = [m_pin];
        let auth = TrunkCompileAuth {
            issuer_sk: &iss_sk, pinned_issuer_vk: &iss_vk, expected_issuer_pk_digest: &iss_pin,
            metering_authority_vk: &m_vk, pinned_metering_pk_digests: &m_pins,
            qwen4_energy_receipt: &q_e, gemma4_energy_receipt: &g_e,
        };
        let one = 1i32 << 16;
        let (r0, r1, r2, bad) = ([one, 0, 0], [0, one, 0], [0, 0, one], [one / 2, one, 0]);
        let (q_basis, g_basis, bad_basis): ([&[i32]; 2], [&[i32]; 2], [&[i32]; 2]) = ([&r0, &r1], [&r1, &r2], [&r0, &bad]);
        let w = MATRYOSHKA_LOD0_NOMINAL_BYTES;
        let compiled = compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, rules_sha, &auth, 1_766_700_000).unwrap();
        assert_eq!(compiled.qwen4.header.active_param_tier, ACTIVE_PARAM_TIER_MOE_26B_35B);
        assert_eq!(compiled.qwen4.header.shacl_n3_rules_q42_sha256, rules_sha);
        assert_eq!((compiled.qwen4.basis.rank_r, compiled.qwen4.basis.hidden_dim), (2, 3));
        assert_ne!(compiled.qwen4.basis.basis_sha256, compiled.gemma4.basis.basis_sha256);
        assert_eq!(compiled.qwen4.header.matryoshka_lod_offsets, [MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024, 128 * 1024 * 1024, w]);
        verify_p64_cartridge_manifest(&compiled.qwen4.header, &compiled.qwen4.signature, &iss_vk, &iss_pin).unwrap();
        // Cross-epoch and cross-ruleset receipt replay MUST fail closed.
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, rules_sha, &auth, 1_766_700_001), Err(P64TrunkError::InvalidEnergyReceipt));
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, sha256(b"other-rules"), &auth, 1_766_700_000), Err(P64TrunkError::InvalidEnergyReceipt));
        assert!(matches!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &bad_basis, &g_basis, 16, w, rules_sha, &auth, 1_766_700_000), Err(P64TrunkError::BasisNotOrthonormal { .. })));
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, 63, rules_sha, &auth, 1_766_700_000), Err(P64TrunkError::InvalidCompiledWeightBytes));
        let bad_iss = TrunkCompileAuth { pinned_issuer_vk: &rogue_vk, ..auth };
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, rules_sha, &bad_iss, 1_766_700_000), Err(P64TrunkError::Runtime(P64Error::IssuerKeyMismatch)));
        let bad_meter = TrunkCompileAuth { metering_authority_vk: &rogue_vk, ..auth };
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, rules_sha, &bad_meter, 1_766_700_000), Err(P64TrunkError::UntrustedMeteringAuthority));
        let mut tampered_e = q_e; tampered_e.forge_energy_mwh = 999;
        let bad_e = TrunkCompileAuth { qwen4_energy_receipt: &tampered_e, ..auth };
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, rules_sha, &bad_e, 1_766_700_000), Err(P64TrunkError::InvalidEnergyReceipt));
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, qwen4_bb, &q_basis, &g_basis, 16, w, rules_sha, &auth, 1_766_700_000), Err(P64TrunkError::IdenticalHostBackbones));
        assert_eq!(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, w, [0; 32], &auth, 1_766_700_000), Err(P64TrunkError::ZeroRulesDigest));
    }
}
