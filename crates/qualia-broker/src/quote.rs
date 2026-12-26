// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 4,736-byte `ML-KEM-768` + `ChaCha20-Poly1305` AEAD + `ML-DSA-65` sealed RFQ quotes with
//! `zeroize`-backed secret scrubbing (`#![forbid(unsafe_code)]`).

use core::mem::{align_of, offset_of, size_of};
use chacha20poly1305::aead::AeadInPlace;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, Tag};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use ml_kem::kem::Decapsulate;
use ml_kem::{Ciphertext, DecapsulationKey768, EncapsulationKey768, MlKem768, B32};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN};
use zeroize::Zeroize;

use crate::{BrokerError, BrokeredDealIntent, BROKERED_DEAL_INTENT_LEN};

pub const QUOTE_FLAG_SEALED_RFQ: u32 = 1 << 0;
pub const QUOTE_ALLOWED_FLAGS_MASK: u32 = QUOTE_FLAG_SEALED_RFQ;
pub const BROKER_QUOTE_MLDSA_CTX: &[u8] = b"qualia-broker/sealed-quote/v2";

const BROKER_PK_DIGEST_CTX: &[u8] = b"qualia-broker/broker-pk/v2\0";
const BROKER_QUOTE_AAD_CTX: &[u8] = b"qualia-broker/quote-aad/v2\0";
const BROKER_QUOTE_KDF_CTX: &[u8] = b"qualia-broker/quote-aead-kdf/v2\0";
const BROKER_QUOTE_SIG_CTX: &[u8] = b"qualia-broker/quote-sig/v2\0";
const BROKER_QUOTE_COMMIT_CTX: &[u8] = b"qualia-broker/rfq-commit/v2\0";

/// 4,736-byte `#[repr(C, align(8))]` post-quantum sealed broker quote using `ChaCha20-Poly1305`.
#[repr(C, align(8))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedBrokerQuote {
    pub kem_ct: [u8; ML_KEM_768_CT_LEN],
    pub encrypted_payload: [u8; BROKERED_DEAL_INTENT_LEN],
    pub broker_pk_digest: [u8; 32],
    pub intent_id: [u8; 32],
    pub aead_tag: [u8; 16],
    pub nonce: u64,
    pub issued_epoch: u64,
    pub flags: u32,
    pub quote_sig: [u8; ML_DSA_65_SIG_LEN],
    pub reserved_pad: [u8; 79],
}

const _: () = {
    assert!(size_of::<SealedBrokerQuote>() == 4_736 && align_of::<SealedBrokerQuote>() == 8);
    assert!(offset_of!(SealedBrokerQuote, kem_ct) == 0);
    assert!(offset_of!(SealedBrokerQuote, encrypted_payload) == 1_088);
    assert!(offset_of!(SealedBrokerQuote, broker_pk_digest) == 1_248);
    assert!(offset_of!(SealedBrokerQuote, intent_id) == 1_280);
    assert!(offset_of!(SealedBrokerQuote, aead_tag) == 1_312);
    assert!(offset_of!(SealedBrokerQuote, nonce) == 1_328);
    assert!(offset_of!(SealedBrokerQuote, issued_epoch) == 1_336);
    assert!(offset_of!(SealedBrokerQuote, flags) == 1_344);
    assert!(offset_of!(SealedBrokerQuote, quote_sig) == 1_348);
    assert!(offset_of!(SealedBrokerQuote, reserved_pad) == 4_657);
};

struct ZeroGuard<const N: usize>([u8; N]);
impl<const N: usize> Drop for ZeroGuard<N> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// Computes the domain-separated `BLAKE3` digest pinning an `ML-DSA-65` broker verifying key.
pub fn hash_broker_vk(vk: &MlDsaVerifyingKey<MlDsa65>) -> [u8; 32] {
    let encoded = encode_mldsa65_vk(vk);
    let mut h = blake3::Hasher::new();
    h.update(BROKER_PK_DIGEST_CTX);
    h.update(&encoded);
    *h.finalize().as_bytes()
}

fn compute_aad_digest(quote: &SealedBrokerQuote) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BROKER_QUOTE_AAD_CTX);
    h.update(&quote.kem_ct);
    h.update(&quote.broker_pk_digest);
    h.update(&quote.intent_id);
    h.update(&quote.nonce.to_le_bytes());
    h.update(&quote.issued_epoch.to_le_bytes());
    h.update(&quote.flags.to_le_bytes());
    h.update(&quote.reserved_pad);
    *h.finalize().as_bytes()
}

fn derive_aead_key_and_nonce(
    kem_ss: &[u8; 32],
    aad_digest: &[u8; 32],
) -> (ZeroGuard<32>, ZeroGuard<12>) {
    let mut h = blake3::Hasher::new_keyed(kem_ss);
    h.update(BROKER_QUOTE_KDF_CTX);
    h.update(aad_digest);
    let mut okm = ZeroGuard([0u8; 44]);
    h.finalize_xof().fill(&mut okm.0);
    let mut key = ZeroGuard([0u8; 32]);
    let mut nonce = ZeroGuard([0u8; 12]);
    key.0.copy_from_slice(&okm.0[..32]);
    nonce.0.copy_from_slice(&okm.0[32..44]);
    (key, nonce)
}

fn compute_sig_digest(
    aad_digest: &[u8; 32],
    encrypted_payload: &[u8; BROKERED_DEAL_INTENT_LEN],
    aead_tag: &[u8; 16],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BROKER_QUOTE_SIG_CTX);
    h.update(aad_digest);
    h.update(encrypted_payload);
    h.update(aead_tag);
    *h.finalize().as_bytes()
}

pub fn compute_quote_commitment(quote: &SealedBrokerQuote, commit_salt: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BROKER_QUOTE_COMMIT_CTX);
    h.update(commit_salt);
    h.update(&quote.kem_ct);
    h.update(&quote.encrypted_payload);
    h.update(&quote.broker_pk_digest);
    h.update(&quote.intent_id);
    h.update(&quote.aead_tag);
    h.update(&quote.nonce.to_le_bytes());
    h.update(&quote.issued_epoch.to_le_bytes());
    h.update(&quote.flags.to_le_bytes());
    h.update(&quote.quote_sig);
    h.update(&quote.reserved_pad);
    *h.finalize().as_bytes()
}

pub fn verify_quote_commitment(
    quote: &SealedBrokerQuote,
    commit_salt: &[u8; 32],
    expected_commitment: &[u8; 32],
) -> bool {
    let actual = compute_quote_commitment(quote, commit_salt);
    ct_eq_32(&actual, expected_commitment)
}

/// Seals a `BrokeredDealIntent` using `ML-KEM-768`, `ChaCha20-Poly1305` AEAD (detached tag with
/// domain-separated derived 256-bit key + 96-bit nonce), and `ML-DSA-65`.
pub fn seal_broker_quote(
    intent: &BrokeredDealIntent,
    auctioneer_ek: &EncapsulationKey768,
    broker_sk: &ExpandedSigningKey<MlDsa65>,
    kem_entropy: [u8; 32],
    issued_epoch: u64,
    flags: u32,
) -> Result<SealedBrokerQuote, BrokerError> {
    let entropy_guard = ZeroGuard(kem_entropy);
    if intent.reserved_pad != [0u8; 5] {
        return Err(BrokerError::NonZeroPadding);
    }
    if intent.intent_id == [0u8; 32] {
        return Err(BrokerError::EmptyIntentId);
    }
    if intent.broker_entity_commitment == [0u8; 32] {
        return Err(BrokerError::EmptyBrokerEntityCommitment);
    }
    if (flags & !QUOTE_ALLOWED_FLAGS_MASK) != 0 {
        return Err(BrokerError::InvalidFlags);
    }
    if (flags & QUOTE_FLAG_SEALED_RFQ) == 0 {
        return Err(BrokerError::MissingRequiredFlags);
    }
    if issued_epoch > intent.expiry_epoch {
        return Err(BrokerError::QuoteIssuedAfterExpiry {
            issued_epoch,
            expiry_epoch: intent.expiry_epoch,
        });
    }

    let broker_vk = broker_sk.verifying_key();
    let kem_seed = B32::from(entropy_guard.0);
    let (kem_ct, shared) = auctioneer_ek.encapsulate_deterministic(&kem_seed);
    let mut ss_guard = ZeroGuard([0u8; 32]);
    ss_guard.0.copy_from_slice(shared.as_slice());

    let mut quote = SealedBrokerQuote {
        kem_ct: [0u8; ML_KEM_768_CT_LEN],
        encrypted_payload: [0u8; BROKERED_DEAL_INTENT_LEN],
        broker_pk_digest: hash_broker_vk(&broker_vk),
        intent_id: intent.intent_id,
        aead_tag: [0u8; 16],
        nonce: intent.nonce,
        issued_epoch,
        flags,
        quote_sig: [0u8; ML_DSA_65_SIG_LEN],
        reserved_pad: [0u8; 79],
    };
    quote.kem_ct.copy_from_slice(kem_ct.as_slice());

    let aad_digest = compute_aad_digest(&quote);
    let (aead_key, aead_nonce) = derive_aead_key_and_nonce(&ss_guard.0, &aad_digest);
    let cipher = ChaCha20Poly1305::new_from_slice(&aead_key.0)
        .map_err(|_| BrokerError::AeadEncryptionFailed)?;
    let mut buf = ZeroGuard(intent.to_bytes());
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&aead_nonce.0), &aad_digest, &mut buf.0)
        .map_err(|_| BrokerError::AeadEncryptionFailed)?;
    quote.encrypted_payload.copy_from_slice(&buf.0);
    quote.aead_tag.copy_from_slice(tag.as_slice());

    let sig_digest = compute_sig_digest(&aad_digest, &quote.encrypted_payload, &quote.aead_tag);
    let sig = broker_sk
        .sign_deterministic(&sig_digest, BROKER_QUOTE_MLDSA_CTX)
        .map_err(|_| BrokerError::SigningFailed)?;
    quote.quote_sig.copy_from_slice(sig.encode().as_slice());
    Ok(quote)
}

/// Verifies `broker_vk`, `ML-DSA-65` signature, mandatory `QUOTE_FLAG_SEALED_RFQ`, decapsulates
/// `ML-KEM-768`, authenticates/decrypts via `ChaCha20-Poly1305`, and enforces `issued_epoch <= expiry_epoch`.
pub fn unseal_broker_quote(
    quote: &SealedBrokerQuote,
    auctioneer_dk: &DecapsulationKey768,
    broker_vk: &MlDsaVerifyingKey<MlDsa65>,
    now_epoch: u64,
) -> Result<BrokeredDealIntent, BrokerError> {
    if quote.reserved_pad != [0u8; 79] {
        return Err(BrokerError::NonZeroPadding);
    }
    if quote.intent_id == [0u8; 32] {
        return Err(BrokerError::EmptyIntentId);
    }
    if (quote.flags & !QUOTE_ALLOWED_FLAGS_MASK) != 0 {
        return Err(BrokerError::InvalidFlags);
    }
    if (quote.flags & QUOTE_FLAG_SEALED_RFQ) == 0 {
        return Err(BrokerError::MissingRequiredFlags);
    }
    if now_epoch < quote.issued_epoch {
        return Err(BrokerError::QuoteFromFutureEpoch {
            issued_epoch: quote.issued_epoch,
            now_epoch,
        });
    }
    let expected_vk_digest = hash_broker_vk(broker_vk);
    if !ct_eq_32(&expected_vk_digest, &quote.broker_pk_digest) {
        return Err(BrokerError::BrokerKeyMismatch);
    }
    let aad_digest = compute_aad_digest(quote);
    let sig_digest = compute_sig_digest(&aad_digest, &quote.encrypted_payload, &quote.aead_tag);
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(quote.quote_sig.as_slice())
        .map_err(|_| BrokerError::InvalidMlDsaSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
        .ok_or(BrokerError::InvalidMlDsaSignature)?;
    if !broker_vk.verify_with_context(&sig_digest, BROKER_QUOTE_MLDSA_CTX, &sig) {
        return Err(BrokerError::InvalidMlDsaSignature);
    }

    let kem_ct = Ciphertext::<MlKem768>::try_from(quote.kem_ct.as_slice())
        .map_err(|_| BrokerError::InvalidKemCiphertext)?;
    let shared = auctioneer_dk.decapsulate(&kem_ct);
    let mut ss_guard = ZeroGuard([0u8; 32]);
    ss_guard.0.copy_from_slice(shared.as_slice());

    let (aead_key, aead_nonce) = derive_aead_key_and_nonce(&ss_guard.0, &aad_digest);
    let cipher = ChaCha20Poly1305::new_from_slice(&aead_key.0)
        .map_err(|_| BrokerError::AeadDecryptionFailed)?;
    let mut pt_guard = ZeroGuard(quote.encrypted_payload);
    cipher
        .decrypt_in_place_detached(
            Nonce::from_slice(&aead_nonce.0),
            &aad_digest,
            &mut pt_guard.0,
            Tag::from_slice(&quote.aead_tag),
        )
        .map_err(|_| BrokerError::AeadDecryptionFailed)?;

    let intent = BrokeredDealIntent::from_bytes(&pt_guard.0);
    if intent.reserved_pad != [0u8; 5] {
        return Err(BrokerError::NonZeroPadding);
    }
    if intent.broker_entity_commitment == [0u8; 32] {
        return Err(BrokerError::EmptyBrokerEntityCommitment);
    }
    if !ct_eq_32(&intent.intent_id, &quote.intent_id) || intent.nonce != quote.nonce {
        return Err(BrokerError::IntentEnvelopeMismatch);
    }
    if quote.issued_epoch > intent.expiry_epoch {
        return Err(BrokerError::QuoteIssuedAfterExpiry {
            issued_epoch: quote.issued_epoch,
            expiry_epoch: intent.expiry_epoch,
        });
    }
    Ok(intent)
}
