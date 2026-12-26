// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Out-of-band Tier-3 `ML-KEM-768` + keyed `BLAKE3` + `ML-DSA-65` statutory disclosure envelope.

use core::mem::{align_of, offset_of, size_of};
use core::sync::atomic::{compiler_fence, Ordering};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use ml_kem::kem::Decapsulate;
use ml_kem::{Ciphertext, DecapsulationKey768, EncapsulationKey768, MlKem768, B32};
use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, encode_mlkem768_ek, LeU128, ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN,
};

/// Wire magic bytes identifying a Tier-3 statutory disclosure envelope (`QDE1`).
pub const ENVELOPE_MAGIC: [u8; 4] = *b"QDE1";
/// Supported binary wire schema version.
pub const ENVELOPE_VERSION: u16 = 1;
/// Maximum encrypted disclosure plaintext length fitting zero-heap on stack.
pub const MAX_DISCLOSURE_PLAINTEXT_LEN: usize = 1_024;
/// Fixed FIPS 204 context string bound to every envelope `ML-DSA-65` signature.
pub const ENVELOPE_MLDSA_CTX: &[u8] = b"qualia-compliance/disclosure-envelope/v1";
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
    /// Returns the wire discriminant byte.
    #[inline]
    pub const fn as_u8(self) -> u8 { self as u8 }

    /// Parses a wire discriminant byte into a `DisclosureKind`.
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
    InvalidMagic,
    UnsupportedVersion,
    InvalidDisclosureKind,
    InvalidFlags,
    NonZeroPadding,
    PlaintextTooLarge,
    NonZeroTrailingCiphertext,
    InvalidEpochWindow,
    NotYetValid,
    Expired,
    RecipientKeyMismatch,
    SenderKeyMismatch,
    InvalidKemCiphertext,
    MacVerificationFailed,
    SigningFailed,
    InvalidMlDsaSignature,
    OutputBufferTooSmall,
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

/// Fixed 5,664-byte `#[repr(C, align(8))]` post-quantum Tier-3 statutory disclosure envelope.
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
    assert!(size_of::<StatutoryDisclosureEnvelope>() == 5_664);
    assert!(align_of::<StatutoryDisclosureEnvelope>() == 8);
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

#[allow(unsafe_code)]
#[inline]
fn scrub_bytes(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, uniquely borrowed mutable reference inside `bytes`;
        // `write_volatile` followed by a `SeqCst` compiler fence prevents dead-store elimination.
        unsafe { core::ptr::write_volatile(byte, 0u8); }
    }
    compiler_fence(Ordering::SeqCst);
}

struct ZeroGuard<const N: usize>([u8; N]);
impl<const N: usize> Drop for ZeroGuard<N> {
    fn drop(&mut self) { scrub_bytes(&mut self.0); }
}

fn hash_sender_vk(vk: &MlDsaVerifyingKey<MlDsa65>) -> [u8; 32] {
    let encoded = encode_mldsa65_vk(vk);
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-compliance/sender-vk/v1\0");
    hasher.update(&encoded);
    *hasher.finalize().as_bytes()
}

fn hash_recipient_ek(ek: &EncapsulationKey768) -> [u8; 32] {
    let encoded = encode_mlkem768_ek(ek);
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-compliance/recipient-ek/v1\0");
    hasher.update(&encoded);
    *hasher.finalize().as_bytes()
}

fn compute_aad_digest(env: &StatutoryDisclosureEnvelope) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/envelope-aad/v1\0");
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

fn derive_subkeys(kem_ss: &[u8; 32], aad_digest: &[u8; 32]) -> (ZeroGuard<32>, ZeroGuard<32>) {
    let mut h = blake3::Hasher::new_keyed(kem_ss);
    h.update(b"qualia-compliance/envelope-kdf/v1\0");
    h.update(aad_digest);
    let mut okm = ZeroGuard([0u8; 64]);
    h.finalize_xof().fill(&mut okm.0);
    let (mut enc, mut mac) = (ZeroGuard([0u8; 32]), ZeroGuard([0u8; 32]));
    enc.0.copy_from_slice(&okm.0[..32]);
    mac.0.copy_from_slice(&okm.0[32..]);
    (enc, mac)
}

fn apply_keystream(enc_key: &[u8; 32], envelope_id: &[u8; 32], src: &[u8], dst: &mut [u8]) {
    let mut h = blake3::Hasher::new_keyed(enc_key);
    h.update(b"qualia-compliance/envelope-stream/v1\0");
    h.update(envelope_id);
    h.update(&(src.len() as u16).to_le_bytes());
    let mut reader = h.finalize_xof();
    let mut ks = ZeroGuard([0u8; 64]);
    let mut offset = 0usize;
    while offset < src.len() {
        let take = core::cmp::min(ks.0.len(), src.len() - offset);
        reader.fill(&mut ks.0[..take]);
        for i in 0..take { dst[offset + i] = src[offset + i] ^ ks.0[i]; }
        offset += take;
    }
}

fn compute_mac(mac_key: &[u8; 32], aad: &[u8; 32], ct: &[u8; MAX_DISCLOSURE_PLAINTEXT_LEN]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(mac_key);
    h.update(b"qualia-compliance/envelope-mac/v1\0");
    h.update(aad);
    h.update(ct);
    *h.finalize().as_bytes()
}

fn compute_sig_digest(aad: &[u8; 32], ct: &[u8; MAX_DISCLOSURE_PLAINTEXT_LEN], mac: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-compliance/envelope-sig/v1\0");
    h.update(aad);
    h.update(ct);
    h.update(mac);
    *h.finalize().as_bytes()
}

fn validate_shape_and_window(env: &StatutoryDisclosureEnvelope, now: u64) -> Result<usize, EnvelopeError> {
    if env.magic != ENVELOPE_MAGIC { return Err(EnvelopeError::InvalidMagic); }
    if env.version != ENVELOPE_VERSION { return Err(EnvelopeError::UnsupportedVersion); }
    if DisclosureKind::from_u8(env.disclosure_kind).is_none() { return Err(EnvelopeError::InvalidDisclosureKind); }
    if (env.flags & !ENVELOPE_ALLOWED_FLAGS_MASK) != 0 { return Err(EnvelopeError::InvalidFlags); }
    if env.reserved_pad != [0u8; 2] || env._trailing_padding != [0u8; 3] { return Err(EnvelopeError::NonZeroPadding); }
    let pt_len = env.plaintext_len as usize;
    if pt_len > MAX_DISCLOSURE_PLAINTEXT_LEN { return Err(EnvelopeError::PlaintextTooLarge); }
    let mut trailing_or: u8 = 0;
    for &b in &env.ciphertext[pt_len..] { trailing_or |= b; }
    if trailing_or != 0 { return Err(EnvelopeError::NonZeroTrailingCiphertext); }
    if env.created_epoch > env.expiry_epoch { return Err(EnvelopeError::InvalidEpochWindow); }
    if now < env.created_epoch { return Err(EnvelopeError::NotYetValid); }
    if now > env.expiry_epoch { return Err(EnvelopeError::Expired); }
    Ok(pt_len)
}

fn decapsulate_and_verify_mac(
    env: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    aad_digest: &[u8; 32],
) -> Result<ZeroGuard<32>, EnvelopeError> {
    let ek_digest = hash_recipient_ek(recipient_dk.encapsulation_key());
    if !ct_eq_32(&ek_digest, &env.recipient_ek_digest) { return Err(EnvelopeError::RecipientKeyMismatch); }
    let kem_ct = Ciphertext::<MlKem768>::try_from(env.ml_kem_768_ct.as_slice())
        .map_err(|_| EnvelopeError::InvalidKemCiphertext)?;
    let shared = recipient_dk.decapsulate(&kem_ct);
    let mut ss_guard = ZeroGuard([0u8; 32]);
    ss_guard.0.copy_from_slice(shared.as_slice());
    let (enc_key, mac_key) = derive_subkeys(&ss_guard.0, aad_digest);
    let expected_mac = compute_mac(&mac_key.0, aad_digest, &env.ciphertext);
    if !ct_eq_32(&expected_mac, &env.mac_tag) { return Err(EnvelopeError::MacVerificationFailed); }
    Ok(enc_key)
}

/// Seals a statutory disclosure payload using `ML-KEM-768`, keyed `BLAKE3` KDF/stream/MAC, and `ML-DSA-65`.
///
/// Callers must supply fresh uniform CSPRNG randomness in `kem_entropy` for every sealed envelope.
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
    let (enc_key, mac_key) = derive_subkeys(&ss_guard.0, &aad_digest);
    apply_keystream(&enc_key.0, &env.envelope_id, plaintext, &mut env.ciphertext[..plaintext.len()]);
    env.mac_tag = compute_mac(&mac_key.0, &aad_digest, &env.ciphertext);
    let sig_digest = compute_sig_digest(&aad_digest, &env.ciphertext, &env.mac_tag);
    let sig = sender_sk.sign_deterministic(&sig_digest, ENVELOPE_MLDSA_CTX)
        .map_err(|_| EnvelopeError::SigningFailed)?;
    env.ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(env)
}

/// Verifies layout, zero padding/trailing bytes, epoch window, key digest, and keyed `BLAKE3` MAC.
pub fn verify_mac_with_dk(
    envelope: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    now_epoch: u64,
) -> Result<(), EnvelopeError> {
    let _ = validate_shape_and_window(envelope, now_epoch)?;
    let aad_digest = compute_aad_digest(envelope);
    let _ = decapsulate_and_verify_mac(envelope, recipient_dk, &aad_digest)?;
    Ok(())
}

/// Verifies sender key digest and `ML-DSA-65` signature before decapsulating `ML-KEM-768`,
/// verifying keyed `BLAKE3` MAC, and decrypting into `out_plaintext`.
pub fn open_disclosure_envelope(
    envelope: &StatutoryDisclosureEnvelope,
    recipient_dk: &DecapsulationKey768,
    sender_vk: &MlDsaVerifyingKey<MlDsa65>,
    now_epoch: u64,
    out_plaintext: &mut [u8],
) -> Result<usize, EnvelopeError> {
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
    let enc_key = decapsulate_and_verify_mac(envelope, recipient_dk, &aad_digest)?;
    if out_plaintext.len() < pt_len { return Err(EnvelopeError::OutputBufferTooSmall); }
    apply_keystream(&enc_key.0, &envelope.envelope_id, &envelope.ciphertext[..pt_len], &mut out_plaintext[..pt_len]);
    Ok(pt_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn open_verifies_sender_and_signature_before_decapsulate() {
        let sender_seed = VaultMasterSeed::from_bytes([0x41u8; 32]);
        let recip_seed = VaultMasterSeed::from_bytes([0x42u8; 32]);
        let wrong_seed = VaultMasterSeed::from_bytes([0x43u8; 32]);
        let (s_sk, s_vk) = sender_seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (_, other_vk) = wrong_seed.derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, 1, b"tx");
        let (_, r_ek) = recip_seed.derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let (wrong_dk, _) = wrong_seed.derive_mlkem768_keypair(VaultBranch::StatutoryFiscalEscrow, 2, b"rx");
        let params = DisclosureHeaderParams {
            envelope_id: [0x51u8; 32], disclosure_kind: DisclosureKind::TravelRuleTransfer,
            flags: 0, sender_entity_commitment: [0x52u8; 32],
            recipient_entity_commitment: [0x53u8; 32], transfer_amount: LeU128::from_u64(5_000),
            created_epoch: 100, expiry_epoch: 200, jurisdiction_pair: (36 << 16) | 840,
        };
        let env = seal_disclosure_envelope(&params, b"verify-first", &r_ek, &s_sk, [0x54u8; 32]).unwrap();
        let mut out = [0u8; 32];
        assert_eq!(open_disclosure_envelope(&env, &wrong_dk, &other_vk, 150, &mut out), Err(EnvelopeError::SenderKeyMismatch));
        let mut bad_sig = env.clone();
        bad_sig.ml_dsa_65_sig[0] ^= 0x01;
        assert_eq!(open_disclosure_envelope(&bad_sig, &wrong_dk, &s_vk, 150, &mut out), Err(EnvelopeError::InvalidMlDsaSignature));
        let mut bad_kem = env;
        bad_kem.ml_kem_768_ct[0] ^= 0x01;
        assert_eq!(open_disclosure_envelope(&bad_kem, &wrong_dk, &s_vk, 150, &mut out), Err(EnvelopeError::InvalidMlDsaSignature));
    }
}
