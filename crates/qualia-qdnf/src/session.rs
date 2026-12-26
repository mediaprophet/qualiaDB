// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Mutually authenticated `ML-KEM-768` + `ML-DSA-65` QDNF session handshake.

use core::fmt;
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use ml_kem::{
    kem::Decapsulate, ml_kem_768::Ciphertext as MlKem768Ciphertext, DecapsulationKey768,
    EncapsulationKey768, Key as KemKey,
};
use qualia_vault::{
    ct_eq_32, ct_eq_slice, decode_mldsa65_vk, encode_mldsa65_vk, encode_mlkem768_ek,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_EK_LEN,
};
use zeroize::Zeroize;

/// Domain-separated KDF context for mutual-auth `ML-KEM-768` + `ML-DSA-65` session keys.
pub const QDNF_SESSION_KDF_CTX: &[u8] = b"qualia-qdnf/mlkem768-mldsa65-session/v1\0";
/// FIPS 204 context string for the initiator's transcript signature.
pub const QDNF_HANDSHAKE_INIT_CTX: &[u8] = b"qualia-qdnf/mutual-auth-init/v1";
/// FIPS 204 context string for the responder's transcript and key-confirmation signature.
pub const QDNF_HANDSHAKE_RESP_CTX: &[u8] = b"qualia-qdnf/mutual-auth-resp/v1";

/// Errors produced during mutual `ML-KEM-768` + `ML-DSA-65` session establishment.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    InvalidEncapsulationKey,
    InvalidCiphertext,
    InvalidVerifyingKey,
    UnpinnedPeer,
    SigningFailed,
    InvalidSignature,
    KeyConfirmationMismatch,
}

/// Computes the canonical 32-byte fingerprint of an encoded `ML-DSA-65` verifying key.
pub fn peer_vk_fingerprint(vk_bytes: &[u8; ML_DSA_65_PK_LEN]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/peer-id/v1\0");
    h.update(vk_bytes);
    *h.finalize().as_bytes()
}

fn hash_ek(ek_bytes: &[u8; ML_KEM_768_EK_LEN]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/ek-digest/v1\0");
    h.update(ek_bytes);
    *h.finalize().as_bytes()
}

fn hash_ctx(ctx: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/session-ctx/v1\0");
    h.update(&(ctx.len() as u64).to_le_bytes());
    h.update(ctx);
    *h.finalize().as_bytes()
}

fn compute_init_transcript(
    client_nonce: &[u8; 32],
    client_vk_fp: &[u8; 32],
    server_vk_fp: &[u8; 32],
    ek_digest: &[u8; 32],
    kem_ct: &[u8; ML_KEM_768_CT_LEN],
    ctx_digest: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/transcript-init/v1\0");
    h.update(client_nonce);
    h.update(client_vk_fp);
    h.update(server_vk_fp);
    h.update(ek_digest);
    h.update(kem_ct);
    h.update(ctx_digest);
    *h.finalize().as_bytes()
}

fn derive_pre_key(
    shared_secret: &[u8],
    kem_ct: &[u8; ML_KEM_768_CT_LEN],
    transcript_init: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(QDNF_SESSION_KDF_CTX);
    h.update(shared_secret);
    h.update(kem_ct);
    h.update(transcript_init);
    *h.finalize().as_bytes()
}

fn derive_directional_keys(
    pre_key: &[u8; 32],
    server_nonce: &[u8; 32],
    transcript_init: &[u8; 32],
) -> ([u8; 32], [u8; 32], [u8; 32], [u8; 32]) {
    let mut h = blake3::Hasher::new_keyed(pre_key);
    h.update(b"qualia-qdnf/session-expand/v1\0");
    h.update(server_nonce);
    h.update(transcript_init);
    let mut okm = [0u8; 128];
    h.finalize_xof().fill(&mut okm);
    let (mut session, mut c2s, mut s2c, mut confirm) = ([0u8; 32], [0u8; 32], [0u8; 32], [0u8; 32]);
    session.copy_from_slice(&okm[0..32]);
    c2s.copy_from_slice(&okm[32..64]);
    s2c.copy_from_slice(&okm[64..96]);
    confirm.copy_from_slice(&okm[96..128]);
    okm.zeroize();
    (session, c2s, s2c, confirm)
}

fn compute_resp_transcript(
    transcript_init: &[u8; 32],
    server_nonce: &[u8; 32],
    server_confirm_tag: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-qdnf/transcript-resp/v1\0");
    h.update(transcript_init);
    h.update(server_nonce);
    h.update(server_confirm_tag);
    *h.finalize().as_bytes()
}

fn verify_mldsa_sig(
    vk: &MlDsaVerifyingKey<MlDsa65>,
    msg: &[u8; 32],
    ctx: &[u8],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
) -> Result<(), SessionError> {
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| SessionError::InvalidSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(SessionError::InvalidSignature)?;
    if vk.verify_with_context(msg, ctx, &sig) {
        Ok(())
    } else {
        Err(SessionError::InvalidSignature)
    }
}

/// First handshake flight: encapsulated `ML-KEM-768` ciphertext signed by client `ML-DSA-65`.
#[derive(Clone, PartialEq, Eq)]
pub struct MlKemMutualClientHello {
    pub client_nonce: [u8; 32],
    pub client_mldsa_vk: [u8; ML_DSA_65_PK_LEN],
    pub kem_ciphertext: [u8; ML_KEM_768_CT_LEN],
    pub context_digest: [u8; 32],
    pub client_sig: [u8; ML_DSA_65_SIG_LEN],
}

/// Second handshake flight: server nonce, key-confirmation tag, and `ML-DSA-65` transcript signature.
#[derive(Clone, PartialEq, Eq)]
pub struct MlKemMutualServerAuth {
    pub server_nonce: [u8; 32],
    pub server_mldsa_vk: [u8; ML_DSA_65_PK_LEN],
    pub server_confirm_tag: [u8; 32],
    pub server_sig: [u8; ML_DSA_65_SIG_LEN],
}

/// Ephemeral client-side handshake state holding zeroized-on-drop pre-confirmation key material.
pub struct PendingClientHandshake {
    pre_key: [u8; 32],
    transcript_init: [u8; 32],
    expected_server_vk: [u8; ML_DSA_65_PK_LEN],
}

impl Drop for PendingClientHandshake {
    fn drop(&mut self) {
        self.pre_key.zeroize();
        self.transcript_init.zeroize();
    }
}

/// Mutually authenticated session keys derived from `ML-KEM-768` + `ML-DSA-65` handshake.
#[derive(Clone, PartialEq, Eq)]
pub struct EstablishedSessionKeys {
    pub session_key: [u8; 32],
    pub tx_key: [u8; 32],
    pub rx_key: [u8; 32],
    pub transcript_hash: [u8; 32],
}

impl fmt::Debug for EstablishedSessionKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EstablishedSessionKeys")
            .field("transcript_hash", &self.transcript_hash)
            .finish_non_exhaustive()
    }
}

impl Drop for EstablishedSessionKeys {
    fn drop(&mut self) {
        self.session_key.zeroize();
        self.tx_key.zeroize();
        self.rx_key.zeroize();
    }
}

/// Initiates a mutually authenticated `ML-KEM-768` + `ML-DSA-65` handshake to a pinned server identity.
pub fn client_initiate_mutual_session(
    server_ek_bytes: &[u8; ML_KEM_768_EK_LEN],
    expected_server_vk_bytes: &[u8; ML_DSA_65_PK_LEN],
    client_sk: &ExpandedSigningKey<MlDsa65>,
    client_nonce: [u8; 32],
    kem_entropy_32: &[u8; 32],
    ctx: &[u8],
) -> Result<(MlKemMutualClientHello, PendingClientHandshake), SessionError> {
    let _ = decode_mldsa65_vk(expected_server_vk_bytes).map_err(|_| SessionError::InvalidVerifyingKey)?;
    let ek_arr = KemKey::<EncapsulationKey768>::try_from(server_ek_bytes.as_slice())
        .map_err(|_| SessionError::InvalidEncapsulationKey)?;
    let ek = EncapsulationKey768::new(&ek_arr).map_err(|_| SessionError::InvalidEncapsulationKey)?;
    let mut entropy = *kem_entropy_32;
    let (ct, ss) = ek.encapsulate_deterministic(&entropy.into());
    entropy.zeroize();
    let mut kem_ciphertext = [0u8; ML_KEM_768_CT_LEN];
    kem_ciphertext.copy_from_slice(ct.as_slice());

    let client_mldsa_vk = encode_mldsa65_vk(&client_sk.verifying_key());
    let ctx_digest = hash_ctx(ctx);
    let transcript_init = compute_init_transcript(
        &client_nonce,
        &peer_vk_fingerprint(&client_mldsa_vk),
        &peer_vk_fingerprint(expected_server_vk_bytes),
        &hash_ek(server_ek_bytes),
        &kem_ciphertext,
        &ctx_digest,
    );
    let sig = client_sk
        .sign_deterministic(&transcript_init, QDNF_HANDSHAKE_INIT_CTX)
        .map_err(|_| SessionError::SigningFailed)?;
    let mut client_sig = [0u8; ML_DSA_65_SIG_LEN];
    client_sig.copy_from_slice(sig.encode().as_slice());
    let mut ss_buf = [0u8; 32];
    ss_buf.copy_from_slice(ss.as_slice());
    let pre_key = derive_pre_key(&ss_buf, &kem_ciphertext, &transcript_init);
    ss_buf.zeroize();
    Ok((
        MlKemMutualClientHello { client_nonce, client_mldsa_vk, kem_ciphertext, context_digest: ctx_digest, client_sig },
        PendingClientHandshake { pre_key, transcript_init, expected_server_vk: *expected_server_vk_bytes },
    ))
}

/// Server-side acceptance verifying pinned client `ML-DSA-65` transcript signature before decapsulating.
pub fn server_accept_mutual_session(
    server_dk: &DecapsulationKey768,
    server_sk: &ExpandedSigningKey<MlDsa65>,
    pinned_client_vks: &[[u8; ML_DSA_65_PK_LEN]],
    hello: &MlKemMutualClientHello,
    server_nonce: [u8; 32],
    ctx: &[u8],
) -> Result<(MlKemMutualServerAuth, EstablishedSessionKeys), SessionError> {
    let mut matched = false;
    for candidate in pinned_client_vks {
        matched |= ct_eq_slice(candidate, &hello.client_mldsa_vk);
    }
    if !matched {
        return Err(SessionError::UnpinnedPeer);
    }
    let ctx_digest = hash_ctx(ctx);
    if !ct_eq_32(&ctx_digest, &hello.context_digest) {
        return Err(SessionError::InvalidSignature);
    }
    let client_vk = decode_mldsa65_vk(&hello.client_mldsa_vk).map_err(|_| SessionError::InvalidVerifyingKey)?;
    let server_mldsa_vk = encode_mldsa65_vk(&server_sk.verifying_key());
    let ek_bytes = encode_mlkem768_ek(server_dk.encapsulation_key());
    let transcript_init = compute_init_transcript(
        &hello.client_nonce,
        &peer_vk_fingerprint(&hello.client_mldsa_vk),
        &peer_vk_fingerprint(&server_mldsa_vk),
        &hash_ek(&ek_bytes),
        &hello.kem_ciphertext,
        &ctx_digest,
    );
    verify_mldsa_sig(&client_vk, &transcript_init, QDNF_HANDSHAKE_INIT_CTX, &hello.client_sig)?;

    let ct = MlKem768Ciphertext::try_from(hello.kem_ciphertext.as_slice())
        .map_err(|_| SessionError::InvalidCiphertext)?;
    let ss = server_dk.decapsulate(&ct);
    let mut ss_buf = [0u8; 32];
    ss_buf.copy_from_slice(ss.as_slice());
    let mut pre_key = derive_pre_key(&ss_buf, &hello.kem_ciphertext, &transcript_init);
    ss_buf.zeroize();
    let (session_key, c2s, s2c, confirm) = derive_directional_keys(&pre_key, &server_nonce, &transcript_init);
    pre_key.zeroize();
    let transcript_resp = compute_resp_transcript(&transcript_init, &server_nonce, &confirm);
    let sig = server_sk
        .sign_deterministic(&transcript_resp, QDNF_HANDSHAKE_RESP_CTX)
        .map_err(|_| SessionError::SigningFailed)?;
    let mut server_sig = [0u8; ML_DSA_65_SIG_LEN];
    server_sig.copy_from_slice(sig.encode().as_slice());
    Ok((
        MlKemMutualServerAuth { server_nonce, server_mldsa_vk, server_confirm_tag: confirm, server_sig },
        EstablishedSessionKeys { session_key, tx_key: s2c, rx_key: c2s, transcript_hash: transcript_resp },
    ))
}

/// Client-side finalization verifying pinned server `ML-DSA-65` signature and key-confirmation tag.
pub fn client_finalize_mutual_session(
    pending: PendingClientHandshake,
    server_auth: &MlKemMutualServerAuth,
) -> Result<EstablishedSessionKeys, SessionError> {
    if !ct_eq_slice(&server_auth.server_mldsa_vk, &pending.expected_server_vk) {
        return Err(SessionError::UnpinnedPeer);
    }
    let server_vk = decode_mldsa65_vk(&pending.expected_server_vk).map_err(|_| SessionError::InvalidVerifyingKey)?;
    let (session_key, c2s, s2c, confirm) =
        derive_directional_keys(&pending.pre_key, &server_auth.server_nonce, &pending.transcript_init);
    if !ct_eq_32(&confirm, &server_auth.server_confirm_tag) {
        return Err(SessionError::KeyConfirmationMismatch);
    }
    let transcript_resp = compute_resp_transcript(&pending.transcript_init, &server_auth.server_nonce, &confirm);
    verify_mldsa_sig(&server_vk, &transcript_resp, QDNF_HANDSHAKE_RESP_CTX, &server_auth.server_sig)?;
    Ok(EstablishedSessionKeys { session_key, tx_key: c2s, rx_key: s2c, transcript_hash: transcript_resp })
}
