// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 4,736-byte `ML-KEM-768` + keyed `BLAKE3` + `ML-DSA-65` sealed RFQ quotes with volatile scrub.

use core::mem::{align_of, offset_of, size_of};
use core::sync::atomic::{compiler_fence, Ordering};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use ml_kem::kem::Decapsulate;
use ml_kem::{Ciphertext, DecapsulationKey768, EncapsulationKey768, MlKem768, B32};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN};

use crate::{BrokerError, BrokeredDealIntent, BROKERED_DEAL_INTENT_LEN};

/// `SealedBrokerQuote` flag marking a sealed commit-reveal RFQ bid.
pub const QUOTE_FLAG_SEALED_RFQ: u32 = 1 << 0;
/// Bitmask of all defined `SealedBrokerQuote` flags.
pub const QUOTE_ALLOWED_FLAGS_MASK: u32 = QUOTE_FLAG_SEALED_RFQ;

/// Fixed FIPS 204 context string bound to every `SealedBrokerQuote` `ML-DSA-65` signature.
pub const BROKER_QUOTE_MLDSA_CTX: &[u8] = b"qualia-broker/sealed-quote/v1";

const BROKER_PK_DIGEST_CTX: &[u8] = b"qualia-broker/broker-pk/v1\0";
const BROKER_QUOTE_AAD_CTX: &[u8] = b"qualia-broker/quote-aad/v1\0";
const BROKER_QUOTE_KDF_CTX: &[u8] = b"qualia-broker/quote-kdf/v1\0";
const BROKER_QUOTE_STREAM_CTX: &[u8] = b"qualia-broker/quote-stream/v1\0";
const BROKER_QUOTE_MAC_CTX: &[u8] = b"qualia-broker/quote-mac/v1\0";
const BROKER_QUOTE_SIG_CTX: &[u8] = b"qualia-broker/quote-sig/v1\0";
const BROKER_QUOTE_COMMIT_CTX: &[u8] = b"qualia-broker/rfq-commit/v1\0";

/// 4,736-byte `#[repr(C, align(8))]` post-quantum sealed broker quote with zero implicit padding.
#[repr(C, align(8))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedBrokerQuote {
    pub kem_ct: [u8; ML_KEM_768_CT_LEN],
    pub encrypted_payload: [u8; BROKERED_DEAL_INTENT_LEN],
    pub broker_pk_digest: [u8; 32],
    pub intent_id: [u8; 32],
    pub quote_mac: [u8; 32],
    pub nonce: u64,
    pub issued_epoch: u64,
    pub flags: u32,
    pub quote_sig: [u8; ML_DSA_65_SIG_LEN],
    pub reserved_pad: [u8; 95],
}

const _: () = {
    assert!(size_of::<SealedBrokerQuote>() == 4_736);
    assert!(align_of::<SealedBrokerQuote>() == 8);
    assert!(offset_of!(SealedBrokerQuote, kem_ct) == 0);
    assert!(offset_of!(SealedBrokerQuote, encrypted_payload) == 1_088);
    assert!(offset_of!(SealedBrokerQuote, broker_pk_digest) == 1_216);
    assert!(offset_of!(SealedBrokerQuote, intent_id) == 1_248);
    assert!(offset_of!(SealedBrokerQuote, quote_mac) == 1_280);
    assert!(offset_of!(SealedBrokerQuote, nonce) == 1_312);
    assert!(offset_of!(SealedBrokerQuote, issued_epoch) == 1_320);
    assert!(offset_of!(SealedBrokerQuote, flags) == 1_328);
    assert!(offset_of!(SealedBrokerQuote, quote_sig) == 1_332);
    assert!(offset_of!(SealedBrokerQuote, reserved_pad) == 4_641);
};

#[allow(unsafe_code)]
#[inline]
fn scrub_secret_bytes(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, uniquely borrowed reference within `bytes`;
        // volatile zero-writes followed by a `SeqCst` compiler fence prevent dead-store elimination.
        unsafe {
            core::ptr::write_volatile(byte, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

struct ZeroGuard<const N: usize>([u8; N]);

impl<const N: usize> Drop for ZeroGuard<N> {
    fn drop(&mut self) {
        scrub_secret_bytes(&mut self.0);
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

fn derive_subkeys(kem_ss: &[u8; 32], aad_digest: &[u8; 32]) -> (ZeroGuard<32>, ZeroGuard<32>) {
    let mut h = blake3::Hasher::new_keyed(kem_ss);
    h.update(BROKER_QUOTE_KDF_CTX);
    h.update(aad_digest);
    let mut okm = ZeroGuard([0u8; 64]);
    h.finalize_xof().fill(&mut okm.0);
    let mut enc = ZeroGuard([0u8; 32]);
    let mut mac = ZeroGuard([0u8; 32]);
    enc.0.copy_from_slice(&okm.0[..32]);
    mac.0.copy_from_slice(&okm.0[32..]);
    (enc, mac)
}

fn xor_keystream(
    enc_key: &[u8; 32],
    intent_id: &[u8; 32],
    nonce: u64,
    src: &[u8; BROKERED_DEAL_INTENT_LEN],
) -> [u8; BROKERED_DEAL_INTENT_LEN] {
    let mut h = blake3::Hasher::new_keyed(enc_key);
    h.update(BROKER_QUOTE_STREAM_CTX);
    h.update(intent_id);
    h.update(&nonce.to_le_bytes());
    let mut ks = ZeroGuard([0u8; BROKERED_DEAL_INTENT_LEN]);
    h.finalize_xof().fill(&mut ks.0);
    let mut out = [0u8; BROKERED_DEAL_INTENT_LEN];
    for i in 0..BROKERED_DEAL_INTENT_LEN {
        out[i] = src[i] ^ ks.0[i];
    }
    out
}

fn compute_quote_mac(
    mac_key: &[u8; 32],
    aad_digest: &[u8; 32],
    encrypted_payload: &[u8; BROKERED_DEAL_INTENT_LEN],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(mac_key);
    h.update(BROKER_QUOTE_MAC_CTX);
    h.update(aad_digest);
    h.update(encrypted_payload);
    *h.finalize().as_bytes()
}

fn compute_sig_digest(
    aad_digest: &[u8; 32],
    encrypted_payload: &[u8; BROKERED_DEAL_INTENT_LEN],
    quote_mac: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BROKER_QUOTE_SIG_CTX);
    h.update(aad_digest);
    h.update(encrypted_payload);
    h.update(quote_mac);
    *h.finalize().as_bytes()
}

/// Computes the blind commit-phase `BLAKE3` commitment bound to a `SealedBrokerQuote` and salt.
pub fn compute_quote_commitment(quote: &SealedBrokerQuote, commit_salt: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BROKER_QUOTE_COMMIT_CTX);
    h.update(commit_salt);
    h.update(&quote.kem_ct);
    h.update(&quote.encrypted_payload);
    h.update(&quote.broker_pk_digest);
    h.update(&quote.intent_id);
    h.update(&quote.quote_mac);
    h.update(&quote.nonce.to_le_bytes());
    h.update(&quote.issued_epoch.to_le_bytes());
    h.update(&quote.flags.to_le_bytes());
    h.update(&quote.quote_sig);
    h.update(&quote.reserved_pad);
    *h.finalize().as_bytes()
}

/// Constant-time check verifying a revealed `SealedBrokerQuote` against its commit-phase digest.
pub fn verify_quote_commitment(
    quote: &SealedBrokerQuote,
    commit_salt: &[u8; 32],
    expected_commitment: &[u8; 32],
) -> bool {
    let actual = compute_quote_commitment(quote, commit_salt);
    ct_eq_32(&actual, expected_commitment)
}

/// Seals a `BrokeredDealIntent` with `ML-KEM-768`, keyed `BLAKE3` keystream/MAC, and `ML-DSA-65`.
///
/// Callers must pass fresh uniform CSPRNG bytes in `kem_entropy` for every quote.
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
    if (flags & !QUOTE_ALLOWED_FLAGS_MASK) != 0 {
        return Err(BrokerError::InvalidFlags);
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
        quote_mac: [0u8; 32],
        nonce: intent.nonce,
        issued_epoch,
        flags,
        quote_sig: [0u8; ML_DSA_65_SIG_LEN],
        reserved_pad: [0u8; 95],
    };
    quote.kem_ct.copy_from_slice(kem_ct.as_slice());

    let aad_digest = compute_aad_digest(&quote);
    let (enc_key, mac_key) = derive_subkeys(&ss_guard.0, &aad_digest);
    let plaintext = ZeroGuard(intent.to_bytes());
    quote.encrypted_payload = xor_keystream(&enc_key.0, &quote.intent_id, quote.nonce, &plaintext.0);
    quote.quote_mac = compute_quote_mac(&mac_key.0, &aad_digest, &quote.encrypted_payload);

    let sig_digest = compute_sig_digest(&aad_digest, &quote.encrypted_payload, &quote.quote_mac);
    let sig = broker_sk
        .sign_deterministic(&sig_digest, BROKER_QUOTE_MLDSA_CTX)
        .map_err(|_| BrokerError::SigningFailed)?;
    quote.quote_sig.copy_from_slice(sig.encode().as_slice());
    Ok(quote)
}

/// Verifies `broker_vk` against `broker_pk_digest`, checks `ML-DSA-65` signature, decapsulates the
/// `ML-KEM-768` shared secret (volatile-scrubbed on return), verifies MAC, and decrypts the intent.
pub fn unseal_broker_quote(
    quote: &SealedBrokerQuote,
    auctioneer_dk: &DecapsulationKey768,
    broker_vk: &MlDsaVerifyingKey<MlDsa65>,
    now_epoch: u64,
) -> Result<BrokeredDealIntent, BrokerError> {
    if quote.reserved_pad != [0u8; 95] {
        return Err(BrokerError::NonZeroPadding);
    }
    if (quote.flags & !QUOTE_ALLOWED_FLAGS_MASK) != 0 {
        return Err(BrokerError::InvalidFlags);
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
    let sig_digest = compute_sig_digest(&aad_digest, &quote.encrypted_payload, &quote.quote_mac);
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

    let (enc_key, mac_key) = derive_subkeys(&ss_guard.0, &aad_digest);
    let expected_mac = compute_quote_mac(&mac_key.0, &aad_digest, &quote.encrypted_payload);
    if !ct_eq_32(&expected_mac, &quote.quote_mac) {
        return Err(BrokerError::MacVerificationFailed);
    }

    let pt_guard = ZeroGuard(xor_keystream(
        &enc_key.0,
        &quote.intent_id,
        quote.nonce,
        &quote.encrypted_payload,
    ));
    let intent = BrokeredDealIntent::from_bytes(&pt_guard.0);
    if intent.reserved_pad != [0u8; 5] {
        return Err(BrokerError::NonZeroPadding);
    }
    if !ct_eq_32(&intent.intent_id, &quote.intent_id) || intent.nonce != quote.nonce {
        return Err(BrokerError::IntentEnvelopeMismatch);
    }
    Ok(intent)
}
