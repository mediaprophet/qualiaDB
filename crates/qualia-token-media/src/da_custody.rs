// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 3-of-N Data-Availability custody mirror attestation verification (pinned `ML-DSA-65`).

use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

use crate::TokenMediaError;

pub const MIN_DA_CUSTODY_MIRRORS: u8 = 3;
pub const DA_CUSTODY_MLDSA_CTX: &[u8] = b"qualia-token-media/da-custody/v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaMirrorAttestation {
    pub mirror_id: [u8; 32],
    pub shard_index: u8,
    pub mirror_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DaCustodyReceipt<'a> {
    pub container_blake3: [u8; 32],
    pub threshold_k: u8,
    pub total_shards_m: u8,
    pub issued_epoch: u64,
    pub attestations: &'a [DaMirrorAttestation],
}

pub fn da_custody_signing_message(
    container_blake3: &[u8; 32],
    threshold_k: u8,
    total_shards_m: u8,
    issued_epoch: u64,
    mirror_id: &[u8; 32],
    shard_index: u8,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/da-custody-msg/v1\0");
    h.update(container_blake3);
    h.update(&[threshold_k, total_shards_m, shard_index]);
    h.update(&issued_epoch.to_le_bytes());
    h.update(mirror_id);
    *h.finalize().as_bytes()
}

pub(crate) fn is_digest_pinned(digest: &[u8; 32], pins: &[[u8; 32]]) -> bool {
    if pins.is_empty() {
        return false;
    }
    let mut matched = false;
    for pin in pins {
        matched |= ct_eq_32(pin, digest);
    }
    matched
}

fn verify_da_custody_receipt_inner(
    receipt: &DaCustodyReceipt<'_>,
    expected_container_blake3: &[u8; 32],
    trusted_mirror_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    max_age_secs: u64,
) -> Result<(), TokenMediaError> {
    if !ct_eq_32(&receipt.container_blake3, expected_container_blake3) {
        return Err(TokenMediaError::DaContainerDigestMismatch);
    }
    if receipt.issued_epoch > now_epoch {
        return Err(TokenMediaError::FutureDaCustodyReceipt);
    }
    if now_epoch.saturating_sub(receipt.issued_epoch) > max_age_secs {
        return Err(TokenMediaError::StaleDaCustodyReceipt);
    }
    if receipt.threshold_k < MIN_DA_CUSTODY_MIRRORS || receipt.threshold_k > receipt.total_shards_m {
        return Err(TokenMediaError::InvalidDaThresholdBounds);
    }
    if receipt.attestations.len() < usize::from(receipt.threshold_k) {
        return Err(TokenMediaError::InsufficientDaThreshold);
    }
    if trusted_mirror_pk_digests.is_empty() {
        return Err(TokenMediaError::UntrustedMirrorPublicKey);
    }
    for (i, att) in receipt.attestations.iter().enumerate() {
        if att.shard_index >= receipt.total_shards_m {
            return Err(TokenMediaError::InvalidShardIndex);
        }
        for prev in &receipt.attestations[..i] {
            if ct_eq_32(&att.mirror_id, &prev.mirror_id) {
                return Err(TokenMediaError::DuplicateMirrorId);
            }
            if att.mirror_pk == prev.mirror_pk {
                return Err(TokenMediaError::DuplicateMirrorPublicKey);
            }
            if att.shard_index == prev.shard_index {
                return Err(TokenMediaError::DuplicateShardIndex);
            }
        }
        let pk_digest = *blake3::hash(&att.mirror_pk).as_bytes();
        if !ct_eq_32(&att.mirror_id, &pk_digest) {
            return Err(TokenMediaError::MirrorIdKeyMismatch);
        }
        if !is_digest_pinned(&pk_digest, trusted_mirror_pk_digests) {
            return Err(TokenMediaError::UntrustedMirrorPublicKey);
        }
        let vk = decode_mldsa65_vk(&att.mirror_pk)
            .map_err(|_| TokenMediaError::InvalidMirrorPublicKey)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(att.signature.as_slice())
            .map_err(|_| TokenMediaError::InvalidMirrorSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
            .ok_or(TokenMediaError::InvalidMirrorSignature)?;
        let msg = da_custody_signing_message(
            &receipt.container_blake3,
            receipt.threshold_k,
            receipt.total_shards_m,
            receipt.issued_epoch,
            &att.mirror_id,
            att.shard_index,
        );
        if !vk.verify_with_context(&msg, DA_CUSTODY_MLDSA_CTX, &sig) {
            return Err(TokenMediaError::InvalidMirrorSignature);
        }
    }
    Ok(())
}

/// Verifies a `3-of-N` DA custody receipt against pinned mirror key digests and epoch freshness
/// bounds (`issued_epoch <= now_epoch` and `now_epoch - issued_epoch <= max_age_secs`).
/// Empty pin lists and stale or future receipts fail closed.
pub fn verify_da_custody_receipt_pinned(
    receipt: &DaCustodyReceipt<'_>,
    expected_container_blake3: &[u8; 32],
    trusted_mirror_pk_digests: &[[u8; 32]],
    now_epoch: u64,
    max_age_secs: u64,
) -> Result<(), TokenMediaError> {
    verify_da_custody_receipt_inner(
        receipt,
        expected_container_blake3,
        trusted_mirror_pk_digests,
        now_epoch,
        max_age_secs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

    fn signed_att(seed: u8, idx: u64, shard: u8, root: &[u8; 32], epoch: u64) -> DaMirrorAttestation {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, idx, b"da-mirror");
        let mirror_pk = encode_mldsa65_vk(&vk);
        let mirror_id = *blake3::hash(&mirror_pk).as_bytes();
        let msg = da_custody_signing_message(root, 3, 5, epoch, &mirror_id, shard);
        let sig = sk.sign_deterministic(&msg, DA_CUSTODY_MLDSA_CTX).unwrap();
        let mut signature = [0u8; ML_DSA_65_SIG_LEN];
        signature.copy_from_slice(sig.encode().as_slice());
        DaMirrorAttestation { mirror_id, shard_index: shard, mirror_pk, signature }
    }

    #[test]
    fn pinned_da_custody_enforces_freshness_and_pins() {
        let root = [0x44u8; 32];
        let a0 = signed_att(0x31, 1, 0, &root, 100);
        let a1 = signed_att(0x32, 2, 1, &root, 100);
        let a2 = signed_att(0x33, 3, 2, &root, 100);
        let pins = [a0.mirror_id, a1.mirror_id, a2.mirror_id];
        let atts = [a0, a1, a2];
        let rcpt = DaCustodyReceipt {
            container_blake3: root, threshold_k: 3, total_shards_m: 5, issued_epoch: 100, attestations: &atts,
        };
        assert_eq!(verify_da_custody_receipt_pinned(&rcpt, &root, &pins, 160, 60), Ok(()));
        assert_eq!(verify_da_custody_receipt_pinned(&rcpt, &root, &pins, 161, 60), Err(TokenMediaError::StaleDaCustodyReceipt));
        assert_eq!(verify_da_custody_receipt_pinned(&rcpt, &root, &pins, 99, 60), Err(TokenMediaError::FutureDaCustodyReceipt));
        assert_eq!(verify_da_custody_receipt_pinned(&rcpt, &root, &[], 100, 60), Err(TokenMediaError::UntrustedMirrorPublicKey));
    }
}
