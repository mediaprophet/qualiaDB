// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Out-of-band Tier-3 `ML-KEM-768` + `ChaCha20-Poly1305` + `ML-DSA-65` statutory disclosure envelope.

use crate::iso3166::is_valid_jurisdiction_pair;
use chacha20poly1305::{aead::AeadInPlace, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use ml_kem::{kem::Decapsulate, Ciphertext, DecapsulationKey768, EncapsulationKey768, MlKem768, B32};
use qualia_vault::{
    ct_eq_16, ct_eq_32, encode_mldsa65_vk, encode_mlkem768_ek, LeU128, ML_DSA_65_SIG_LEN,
    ML_KEM_768_CT_LEN,
};
use zeroize::Zeroize;

/// Wire magic bytes identifying a Tier-3 statutory disclosure envelope (`QDE1`).
pub const ENVELOPE_MAGIC: [u8; 4] = *b"QDE1";
/// Supported binary wire schema version (`2` uses `ChaCha20-Poly1305` AEAD).
pub const ENVELOPE_VERSION: u16 = 2;
/// Maximum encrypted disclosure plaintext length fitting zero-heap on stack.
pub const MAX_DISCLOSURE_PLAINTEXT_LEN: usize = 1_024;
/// Fixed FIPS 204 context string bound to every envelope `ML-DSA-65` signature.
pub const ENVELOPE_MLDSA_CTX: &[u8] = b"qualia-compliance/disclosure-envelope/v2";
/// Flag enabling `PersonaFicta` transparency mode for civic grants or retired ESG lots.
pub const ENVELOPE_FLAG_TRANSPARENCY_MODE: u8 = 1 << 0;
/// Bitmask of all currently defined envelope flags.
pub const ENVELOPE_ALLOWED_FLAGS_MASK: u8 = ENVELOPE_FLAG_TRANSPARENCY_MODE;

/// Classification of an out-of-band Tier-3 statutory disclosure payload.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum DisclosureKind {
    CounterpartyCddUbo = 0x01,
    TravelRuleTransfer = 0x02,
    InstitutionalEsgRetirement = 0x03,
    RegulatoryInquiryResponse = 0x04,
}

impl DisclosureKind {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::CounterpartyCddUbo),
            0x02 => Some(Self::TravelRuleTransfer),
            0x03 => Some(Self::InstitutionalEsgRetirement),
            0x04 => Some(Self::RegulatoryInquiryResponse),
            _ => None,
        }
    }
}

/// Fail-closed errors returned when sealing, verifying, or opening a disclosure envelope.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EnvelopeError {
    InvalidMagic, UnsupportedVersion, InvalidDisclosureKind, InvalidFlags, NonZeroPadding,
    ZeroEntityCommitment, ZeroTransferAmount, InvalidJurisdictionPair, PlaintextTooLarge,
    NonZeroTrailingCiphertext, InvalidEpochWindow, NotYetValid, Expired, RecipientKeyMismatch,
    SenderKeyMismatch, InvalidKemCiphertext, EncryptionFailed, MacVerificationFailed,
    SigningFailed, InvalidMlDsaSignature, OutputBufferTooSmall,
}

/// Header metadata supplied when sealing a `StatutoryDisclosureEnvelope`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DisclosureHeaderParams {
    pub envelope_id: [u8; 32],
    pub disclosure_kind: DisclosureKind,
    pub flags: u8,
    pub sender_entity_commitment: [u8; 32],
    pub recipient_entity_commitment: [u8; 32],
    pub transfer_amount: LeU128,
    pub created_epoch: u64,
    pub expiry_epoch: u64,
    pub jurisdiction_pair: u32,
}

/// Unforgeable proof token constructed exclusively by [`open_disclosure_envelope`] after
/// verifying header validity, sender `ML-DSA-65` signature, `ML-KEM-768` decapsulation, and
/// `ChaCha20-Poly1305` AEAD tag integrity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedDisclosureCapability {
    envelope_id: [u8; 32],
    sender_entity_commitment: [u8; 32],
    recipient_entity_commitment: [u8; 32],
    transfer_amount: LeU128,
    expiry_epoch: u64,
    disclosure_kind: DisclosureKind,
}

impl VerifiedDisclosureCapability {
    #[inline] pub const fn envelope_id(&self) -> &[u8; 32] { &self.envelope_id }
    #[inline] pub const fn sender_entity_commitment(&self) -> &[u8; 32] { &self.sender_entity_commitment }
    #[inline] pub const fn recipient_entity_commitment(&self) -> &[u8; 32] { &self.recipient_entity_commitment }
    #[inline] pub const fn transfer_amount(&self) -> LeU128 { self.transfer_amount }
    #[inline] pub const fn expiry_epoch(&self) -> u64 { self.expiry_epoch }
    #[inline] pub const fn disclosure_kind(&self) -> DisclosureKind { self.disclosure_kind }

    /// Verifies that this capability authorizes `amount` to `counterparty` at `now_epoch`.
    #[inline]
    pub fn is_valid_for(&self, sender: &[u8; 32], counterparty: &[u8; 32], amount: LeU128, now_epoch: u64) -> bool {
        now_epoch <= self.expiry_epoch
            && self.transfer_amount.ge(amount)
            && ct_eq_32(&self.sender_entity_commitment, sender)
            && ct_eq_32(&self.recipient_entity_commitment, counterparty)
    }
}

/// Fixed 5,664-byte `#[repr(C, align(8))]` post-quantum Tier-3 statutory disclosure envelope.
///
/// `mac_tag[..16]` stores the `Poly1305` authentication tag; `mac_tag[16..]` must be zero.
#[repr(C, align(8))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatutoryDisclosureEnvelope {
    pub magic: [u8; 4],
    pub version: u16,
    pub disclosure_kind: u8,
    pub flags: u8,
    pub envelope_id: [u8; 32],
    pub sender_entity_commitment: [u8; 32],
    pub sender_vk_digest: [u8; 32],
    pub recipient_entity_commitment: [u8; 32],
    pub recipient_ek_digest: [u8; 32],
    pub transfer_amount: LeU128,
    pub created_epoch: u64,
    pub expiry_epoch: u64,
    pub jurisdiction_pair: u32,
    pub plaintext_len: u16,
    pub reserved_pad: [u8; 2],
    pub ml_kem_768_ct: [u8; ML_KEM_768_CT_LEN],
    pub ciphertext: [u8; MAX_DISCLOSURE_PLAINTEXT_LEN],
    pub mac_tag: [u8; 32],
    pub ml_dsa_65_sig: [u8; ML_DSA_65_SIG_LEN],
    pub _trailing_padding: [u8; 3],
}

const _: () = {
    assert!(size_of::<StatutoryDisclosureEnvelope>() == 5_664 && align_of::<StatutoryDisclosureEnvelope>() == 8);
    assert!(offset_of!(StatutoryDisclosureEnvelope, magic) == 0);
    assert!(offset_of!(StatutoryDisclosureEnvelope, version) == 4);
    assert!(offset_of!(StatutoryDisclosureEnvelope, disclosure_kind) == 6);
    assert!(offset_of!(StatutoryDisclosureEnvelope, flags) == 7);
    assert!(offset_of!(StatutoryDisclosureEnvelope, envelope_id) == 8);
    assert!(offset_of!(StatutoryDisclosureEnvelope, sender_entity_commitment) == 40);
    assert!(offset_of!(StatutoryDisclosureEnvelope, sender_vk_digest) == 72);
    assert!(offset_of!(StatutoryDisclosureEnvelope, recipient_entity_commitment) == 104);
    assert!(offset_of!(StatutoryDisclosureEnvelope, recipient_ek_digest) == 136);
    assert!(offset_of!(StatutoryDisclosureEnvelope, transfer_amount) == 168);
    assert!(offset_of!(StatutoryDisclosureEnvelope, created_epoch) == 184);
    assert!(offset_of!(StatutoryDisclosureEnvelope, expiry_epoch) == 192);
    assert!(offset_of!(StatutoryDisclosureEnvelope, jurisdiction_pair) == 200);
    assert!(offset_of!(StatutoryDisclosureEnvelope, plaintext_len) == 204);
    assert!(offset_of!(StatutoryDisclosureEnvelope, reserved_pad) == 206);
    assert!(offset_of!(StatutoryDisclosureEnvelope, ml_kem_768_ct) == 208);
    assert!(offset_of!(StatutoryDisclosureEnvelope, ciphertext) == 1_296);
    assert!(offset_of!(StatutoryDisclosureEnvelope, mac_tag) == 2_320);
    assert!(offset_of!(StatutoryDisclosureEnvelope, ml_dsa_65_sig) == 2_352);
    assert!(offset_of!(StatutoryDisclosureEnvelope, _trailing_padding) == 5_661);
};

struct ZeroGuard<const N: usize>([u8; N]);
impl<const N: usize> Drop for ZeroGuard<N> {
    fn drop(&mut self) { self.0.zeroize(); }
}

fn hash_sender_vk(vk: &MlDsaVerifyingKey<MlDsa65>) -> [u8; 32] {
    let encoded = encode_mldsa65_vk(vk);
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/sender-vk/v2\0");
    h.update(&encoded);
    *h.finalize().as_bytes()
}

fn hash_recipient_ek(ek: &EncapsulationKey768) -> [u8; 32] {
    let encoded = encode_mlkem768_ek(ek);
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/recipient-ek/v2\0");
    h.update(&encoded);
    *h.finalize().as_bytes()
}

fn compute_aad_digest(env: &StatutoryDisclosureEnvelope) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/envelope-aad/v2\0");
    h.update(&env.magic);
    h.update(&env.version.to_le_bytes());
    h.update(&[env.disclosure_kind, env.flags]);
    h.update(&env.envelope_id);
    h.update(&env.sender_entity_commitment);
    h.update(&env.sender_vk_digest);
    h.update(&env.recipient_entity_commitment);
    h.update(&env.recipient_ek_digest);
    h.update(&env.transfer_amount.0);
    h.update(&env.created_epoch.to_le_bytes());
    h.update(&env.expiry_epoch.to_le_bytes());
    h.update(&env.jurisdiction_pair.to_le_bytes());
    h.update(&env.plaintext_len.to_le_bytes());
    h.update(&env.reserved_pad);
    h.update(&env.ml_kem_768_ct);
    *h.finalize().as_bytes()
}

fn derive_aead_key_and_nonce(
    kem_ss: &[u8; 32], envelope_id: &[u8; 32], sender_vk_digest: &[u8; 32], aad_digest: &[u8; 32],
) -> (ZeroGuard<32>, ZeroGuard<12>) {
    let mut h = blake3::Hasher::new_keyed(kem_ss);
    h.update(b"qualia-compliance/chacha20poly1305-kdf/v2\0");
    h.update(envelope_id);
    h.update(sender_vk_digest);
    h.update(aad_digest);
    let mut okm = ZeroGuard([0u8; 44]);
    h.finalize_xof().fill(&mut okm.0);
    let (mut key, mut nonce) = (ZeroGuard([0u8; 32]), ZeroGuard([0u8; 12]));
    key.0.copy_from_slice(&okm.0[0..32]);
    nonce.0.copy_from_slice(&okm.0[32..44]);
    (key, nonce)
}

fn compute_sig_digest(aad: &[u8; 32], ct: &[u8; MAX_DISCLOSURE_PLAINTEXT_LEN], tag: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/envelope-sig/v2\0");
    h.update(aad);
    h.update(ct);
    h.update(tag);
    *h.finalize().as_bytes()
}

fn validate_header_semantics(
    sender: &[u8; 32], recipient: &[u8; 32], amount: LeU128, jurisdiction_pair: u32,
) -> Result<(), EnvelopeError> {
    if ct_eq_32(sender, &[0u8; 32]) || ct_eq_32(recipient, &[0u8; 32]) {
        return Err(EnvelopeError::ZeroEntityCommitment);
    }
    if !amount.gt(LeU128::ZERO) {
        return Err(EnvelopeError::ZeroTransferAmount);
    }
    if !is_valid_jurisdiction_pair(jurisdiction_pair) {
        return Err(EnvelopeError::InvalidJurisdictionPair);
    }
    Ok(())
}

fn validate_shape_and_window(env: &StatutoryDisclosureEnvelope, now: u64) -> Result<usize, EnvelopeError> {
    if env.magic != ENVELOPE_MAGIC { return Err(EnvelopeError::InvalidMagic); }
    if env.version != ENVELOPE_VERSION { return Err(EnvelopeError::UnsupportedVersion); }
    if DisclosureKind::from_u8(env.disclosure_kind).is_none() { return Err(EnvelopeError::InvalidDisclosureKind); }
    if (env.flags & !ENVELOPE_ALLOWED_FLAGS_MASK) != 0 { return Err(EnvelopeError::InvalidFlags); }
    if env.reserved_pad != [0u8; 2] || env._trailing_padding != [0u8; 3] { return Err(EnvelopeError::NonZeroPadding); }
    let mut tag_tail = [0u8; 16];
    tag_tail.copy_from_slice(&env.mac_tag[16..]);
    if !ct_eq_16(&tag_tail, &[0u8; 16]) { return Err(EnvelopeError::NonZeroPadding); }
    validate_header_semantics(&env.sender_entity_commitment, &env.recipient_entity_commitment, env.transfer_amount, env.jurisdiction_pair)?;
    let pt_len = env.plaintext_len as usize;
    if pt_len > MAX_DISCLOSURE_PLAINTEXT_LEN { return Err(EnvelopeError::PlaintextTooLarge); }
    let mut trailing_or = 0u8;
    for &b in &env.ciphertext[pt_len..] { trailing_or |= b; }
    if trailing_or != 0 { return Err(EnvelopeError::NonZeroTrailingCiphertext); }
    if env.created_epoch > env.expiry_epoch { return Err(EnvelopeError::InvalidEpochWindow); }
    if now < env.created_epoch { return Err(EnvelopeError::NotYetValid); }
    if now > env.expiry_epoch { return Err(EnvelopeError::Expired); }
    Ok(pt_len)
}

fn decapsulate_and_decrypt(
    env: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    aad_digest: &[u8; 32],
    pt_len: usize,
    out_plaintext: &mut [u8],
) -> Result<(), EnvelopeError> {
    let ek_digest = hash_recipient_ek(recipient_dk.encapsulation_key());
    if !ct_eq_32(&ek_digest, &env.recipient_ek_digest) { return Err(EnvelopeError::RecipientKeyMismatch); }
    let kem_ct = Ciphertext::<MlKem768>::try_from(env.ml_kem_768_ct.as_slice())
        .map_err(|_| EnvelopeError::InvalidKemCiphertext)?;
    let shared = recipient_dk.decapsulate(&kem_ct);
    let mut ss_guard = ZeroGuard([0u8; 32]);
    ss_guard.0.copy_from_slice(shared.as_slice());
    let (enc_key, nonce) = derive_aead_key_and_nonce(&ss_guard.0, &env.envelope_id, &env.sender_vk_digest, aad_digest);
    if out_plaintext.len() < pt_len { return Err(EnvelopeError::OutputBufferTooSmall); }
    out_plaintext[..pt_len].copy_from_slice(&env.ciphertext[..pt_len]);
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&enc_key.0));
    let res = cipher.decrypt_in_place_detached(
        Nonce::from_slice(&nonce.0),
        aad_digest,
        &mut out_plaintext[..pt_len],
        Tag::from_slice(&env.mac_tag[..16]),
    );
    if res.is_err() {
        out_plaintext[..pt_len].zeroize();
        return Err(EnvelopeError::MacVerificationFailed);
    }
    Ok(())
}

/// Seals a statutory disclosure payload using `ML-KEM-768`, `ChaCha20-Poly1305`, and `ML-DSA-65`.
pub fn seal_disclosure_envelope(
    params: &DisclosureHeaderParams,
    plaintext: &[u8],
    recipient_ek: &EncapsulationKey768,
    sender_sk: &ExpandedSigningKey<MlDsa65>,
    kem_entropy: [u8; 32],
) -> Result<StatutoryDisclosureEnvelope, EnvelopeError> {
    let entropy_guard = ZeroGuard(kem_entropy);
    if plaintext.len() > MAX_DISCLOSURE_PLAINTEXT_LEN { return Err(EnvelopeError::PlaintextTooLarge); }
    if (params.flags & !ENVELOPE_ALLOWED_FLAGS_MASK) != 0 { return Err(EnvelopeError::InvalidFlags); }
    if params.created_epoch > params.expiry_epoch { return Err(EnvelopeError::InvalidEpochWindow); }
    validate_header_semantics(&params.sender_entity_commitment, &params.recipient_entity_commitment, params.transfer_amount, params.jurisdiction_pair)?;
    let sender_vk = sender_sk.verifying_key();
    let kem_seed = B32::from(entropy_guard.0);
    let (kem_ct, shared) = recipient_ek.encapsulate_deterministic(&kem_seed);
    let mut ss_guard = ZeroGuard([0u8; 32]);
    ss_guard.0.copy_from_slice(shared.as_slice());
    let mut env = StatutoryDisclosureEnvelope {
        magic: ENVELOPE_MAGIC, version: ENVELOPE_VERSION,
        disclosure_kind: params.disclosure_kind.as_u8(), flags: params.flags,
        envelope_id: params.envelope_id,
        sender_entity_commitment: params.sender_entity_commitment,
        sender_vk_digest: hash_sender_vk(&sender_vk),
        recipient_entity_commitment: params.recipient_entity_commitment,
        recipient_ek_digest: hash_recipient_ek(recipient_ek),
        transfer_amount: params.transfer_amount,
        created_epoch: params.created_epoch, expiry_epoch: params.expiry_epoch,
        jurisdiction_pair: params.jurisdiction_pair,
        plaintext_len: plaintext.len() as u16, reserved_pad: [0u8; 2],
        ml_kem_768_ct: [0u8; ML_KEM_768_CT_LEN],
        ciphertext: [0u8; MAX_DISCLOSURE_PLAINTEXT_LEN],
        mac_tag: [0u8; 32], ml_dsa_65_sig: [0u8; ML_DSA_65_SIG_LEN],
        _trailing_padding: [0u8; 3],
    };
    env.ml_kem_768_ct.copy_from_slice(kem_ct.as_slice());
    let aad_digest = compute_aad_digest(&env);
    let (enc_key, nonce) = derive_aead_key_and_nonce(&ss_guard.0, &env.envelope_id, &env.sender_vk_digest, &aad_digest);
    env.ciphertext[..plaintext.len()].copy_from_slice(plaintext);
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&enc_key.0));
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&nonce.0), &aad_digest, &mut env.ciphertext[..plaintext.len()])
        .map_err(|_| EnvelopeError::EncryptionFailed)?;
    env.mac_tag[..16].copy_from_slice(tag.as_slice());
    let sig_digest = compute_sig_digest(&aad_digest, &env.ciphertext, &env.mac_tag);
    let sig = sender_sk.sign_deterministic(&sig_digest, ENVELOPE_MLDSA_CTX).map_err(|_| EnvelopeError::SigningFailed)?;
    env.ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(env)
}

/// Verifies layout, semantic headers, padding, epoch window, key digest, and `ChaCha20-Poly1305` tag.
pub fn verify_mac_with_dk(
    envelope: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    now_epoch: u64,
) -> Result<(), EnvelopeError> {
    let pt_len = validate_shape_and_window(envelope, now_epoch)?;
    let aad_digest = compute_aad_digest(envelope);
    let mut scratch = ZeroGuard([0u8; MAX_DISCLOSURE_PLAINTEXT_LEN]);
    decapsulate_and_decrypt(envelope, recipient_dk, &aad_digest, pt_len, &mut scratch.0)
}

/// Verifies sender key digest and `ML-DSA-65` signature before decapsulating `ML-KEM-768`,
/// authenticating/decrypting with `ChaCha20-Poly1305`, and minting a [`VerifiedDisclosureCapability`].
pub fn open_disclosure_envelope(
    envelope: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    sender_vk: &MlDsaVerifyingKey<MlDsa65>,
    now_epoch: u64,
    out_plaintext: &mut [u8],
) -> Result<(usize, VerifiedDisclosureCapability), EnvelopeError> {
    let pt_len = validate_shape_and_window(envelope, now_epoch)?;
    let vk_digest = hash_sender_vk(sender_vk);
    if !ct_eq_32(&vk_digest, &envelope.sender_vk_digest) { return Err(EnvelopeError::SenderKeyMismatch); }
    let aad_digest = compute_aad_digest(envelope);
    let sig_digest = compute_sig_digest(&aad_digest, &envelope.ciphertext, &envelope.mac_tag);
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(envelope.ml_dsa_65_sig.as_slice())
        .map_err(|_| EnvelopeError::InvalidMlDsaSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(EnvelopeError::InvalidMlDsaSignature)?;
    if !sender_vk.verify_with_context(&sig_digest, ENVELOPE_MLDSA_CTX, &sig) {
        return Err(EnvelopeError::InvalidMlDsaSignature);
    }
    decapsulate_and_decrypt(envelope, recipient_dk, &aad_digest, pt_len, out_plaintext)?;
    let kind = DisclosureKind::from_u8(envelope.disclosure_kind).ok_or(EnvelopeError::InvalidDisclosureKind)?;
    let cap = VerifiedDisclosureCapability {
        envelope_id: envelope.envelope_id,
        sender_entity_commitment: envelope.sender_entity_commitment,
        recipient_entity_commitment: envelope.recipient_entity_commitment,
        transfer_amount: envelope.transfer_amount,
        expiry_epoch: envelope.expiry_epoch,
        disclosure_kind: kind,
    };
    Ok((pt_len, cap))
}
