// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Anonymous shared-issuer session delegations, unlinkable ephemeral Schnorr presentations,
//! and post-quantum ZKBoo RLN opening proofs.

use crate::CarriageError;
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_qdnf::{AttentionProof, QdnfCarriageMicroTick};
use qualia_vault::{
    compute_rln_session_c0_anchor, ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk,
    sign_schnorr_raw, verify_rln_zk_proof_for_session, verify_schnorr_xonly_raw, RlnShare,
    RlnZkLinearProof, SchnorrSigningKey, SchnorrVerifyingKey, M31_PRIME, ML_DSA_65_PK_LEN,
    ML_DSA_65_SIG_LEN,
};

/// FIPS 204 context for shared Fiduciary/Sanctuary Issuer anonymous session delegations.
pub const ATTENTION_SESSION_CTX: &[u8] = b"qualia-carriage/sanctuary-issuer-session/v3";
/// Domain context for per-tick ephemeral Schnorr attention presentations.
pub const ATTENTION_PRESENTATION_CTX: &[u8] = b"qualia-carriage/natural-person-attention/v3";
/// Domain context for proof-of-possession over the session ephemeral Schnorr verifying key.
pub const EPHEMERAL_POP_CTX: &[u8] = b"qualia-carriage/ephemeral-pop/v3\0";

/// Post-quantum ZKBoo RLN opening proof bound to a micro-tick (zero plaintext `a0`, `a1`, or salt).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RlnOpeningProof {
    /// 219-round `GF(M31_PRIME)` + `BLAKE3` 3-party ZKBoo proof binding `(c0, c1, session, slot, x, y)`.
    pub zk_proof: RlnZkLinearProof,
}

impl RlnOpeningProof {
    /// Zero-initialized placeholder for in-place proof generation.
    pub const EMPTY: Self = Self { zk_proof: RlnZkLinearProof::EMPTY };
}

impl Default for RlnOpeningProof {
    fn default() -> Self {
        Self::EMPTY
    }
}

/// Unlinkable per-tick presentation authenticated solely by the session-bound ephemeral Schnorr
/// key and a post-quantum ZKBoo RLN opening (never carries any per-person key or static salt).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BlindedAttentionPresentation {
    /// BIP-340 Schnorr signature from the session-bound ephemeral key.
    pub ephemeral_session_schnorr_sig: [u8; 64],
    /// Fresh per-tick blinding nonce bound into the presentation digest.
    pub tick_blinding_nonce: [u8; 32],
    /// Post-quantum ZKBoo RLN opening proof.
    pub opening: RlnOpeningProof,
}

impl BlindedAttentionPresentation {
    /// Zero-initialized placeholder for in-place signing without large stack copies.
    pub const EMPTY: Self = Self {
        ephemeral_session_schnorr_sig: [0u8; 64],
        tick_blinding_nonce: [0u8; 32],
        opening: RlnOpeningProof::EMPTY,
    };
}

impl Default for BlindedAttentionPresentation {
    fn default() -> Self {
        Self::EMPTY
    }
}

/// Anonymous session delegation credential signed by the shared Fiduciary/Sanctuary Issuer.
///
/// The issuer verifying key is shared across all natural persons, so zero per-person verifying
/// key bytes appear on the wire and `session_c0_anchor` is cryptographically unlinkable across
/// distinct `session_id` values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionAttentionPresentation {
    pub issuer_vk_bytes: [u8; ML_DSA_65_PK_LEN],
    pub presentation_sig: [u8; ML_DSA_65_SIG_LEN],
    pub session_blinding_nonce: [u8; 32],
    pub session_c0_anchor: [u8; 32],
    pub ephemeral_session_schnorr_vk: [u8; 32],
    pub ephemeral_key_pop_sig: [u8; 64],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
}

/// Computes the pinned digest for a shared Fiduciary/Sanctuary Issuer `ML-DSA-65` verifying key.
pub fn issuer_vk_digest(vk_bytes: &[u8; ML_DSA_65_PK_LEN]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-carriage/sanctuary-issuer-vk/v1\0");
    h.update(vk_bytes);
    *h.finalize().as_bytes()
}

pub(crate) fn attention_pres_digest(
    tick: &QdnfCarriageMicroTick,
    proof: &AttentionProof,
    opening: &RlnOpeningProof,
    tick_blinding_nonce: &[u8; 32],
) -> [u8; 32] {
    let zk = &opening.zk_proof;
    let mut h = blake3::Hasher::new();
    h.update(ATTENTION_PRESENTATION_CTX);
    h.update(&tick.envelope_session_id);
    h.update(&tick.cumulative_micro_units.to_le_bytes());
    h.update(&tick.sequence_nonce.to_le_bytes());
    h.update(&[tick.unit_kind, tick.flags]);
    h.update(&proof.rln_epoch_slot.to_le_bytes());
    h.update(&proof.rln_x_m31.to_le_bytes());
    h.update(&proof.rln_y_m31.to_le_bytes());
    h.update(&proof.dwell_duration_secs.to_le_bytes());
    h.update(&proof.artifact_digest);
    h.update(&proof.issued_epoch.to_le_bytes());
    h.update(&proof.expiry_epoch.to_le_bytes());
    // challenge_digest binds all 219 round view commitments, outputs, and public inputs.
    h.update(&zk.c0);
    h.update(&zk.c1);
    h.update(&zk.challenge_digest);
    h.update(tick_blinding_nonce);
    *h.finalize().as_bytes()
}

pub(crate) fn session_pres_digest(
    session_id: &[u8; 32],
    session_blinding_nonce: &[u8; 32],
    session_c0_anchor: &[u8; 32],
    ephemeral_session_schnorr_vk: &[u8; 32],
    issued: u64,
    expiry: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-carriage/session-presentation-digest/v3\0");
    h.update(session_id);
    h.update(session_blinding_nonce);
    h.update(session_c0_anchor);
    h.update(ephemeral_session_schnorr_vk);
    h.update(&issued.to_le_bytes());
    h.update(&expiry.to_le_bytes());
    *h.finalize().as_bytes()
}

pub(crate) fn ephemeral_pop_digest(session_digest: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(EPHEMERAL_POP_CTX);
    h.update(session_digest);
    *h.finalize().as_bytes()
}

pub(crate) fn verify_mldsa_issuer_presentation(
    pinned_issuer_digest: &[u8; 32],
    issuer_vk_bytes: &[u8; ML_DSA_65_PK_LEN],
    msg: &[u8; 32],
    ctx: &[u8],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
) -> Result<(), CarriageError> {
    if !ct_eq_32(&issuer_vk_digest(issuer_vk_bytes), pinned_issuer_digest) {
        return Err(CarriageError::UnpinnedIssuerKey);
    }
    let vk =
        decode_mldsa65_vk(issuer_vk_bytes).map_err(|_| CarriageError::InvalidPresentationSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| CarriageError::InvalidPresentationSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc)
        .ok_or(CarriageError::InvalidPresentationSignature)?;
    if vk.verify_with_context(msg, ctx, &sig) {
        Ok(())
    } else {
        Err(CarriageError::InvalidPresentationSignature)
    }
}

pub(crate) fn verify_ephemeral_pop(
    ephemeral_vk_bytes: &[u8; 32],
    session_digest: &[u8; 32],
    pop_sig: &[u8; 64],
) -> Result<(), CarriageError> {
    let pop_msg = ephemeral_pop_digest(session_digest);
    if verify_schnorr_xonly_raw(ephemeral_vk_bytes, &pop_msg, pop_sig) {
        Ok(())
    } else {
        Err(CarriageError::InvalidPresentationSignature)
    }
}

pub(crate) fn verify_ephemeral_schnorr_presentation(
    ephemeral_vk_bytes: &[u8; 32],
    tick: &QdnfCarriageMicroTick,
    proof: &AttentionProof,
    presentation: &BlindedAttentionPresentation,
) -> Result<(), CarriageError> {
    let digest = attention_pres_digest(
        tick,
        proof,
        &presentation.opening,
        &presentation.tick_blinding_nonce,
    );
    if verify_schnorr_xonly_raw(
        ephemeral_vk_bytes,
        &digest,
        &presentation.ephemeral_session_schnorr_sig,
    ) {
        Ok(())
    } else {
        Err(CarriageError::InvalidPresentationSignature)
    }
}

pub(crate) fn verify_rln_opening_bound(
    session_id: &[u8; 32],
    pinned_c0_anchor: &[u8; 32],
    share: &RlnShare,
    opening: &RlnOpeningProof,
) -> Result<(), CarriageError> {
    if !ct_eq_32(&opening.zk_proof.c0, pinned_c0_anchor) {
        return Err(CarriageError::RlnAnchorMismatch);
    }
    if !verify_rln_zk_proof_for_session(&opening.zk_proof, share, pinned_c0_anchor, session_id) {
        return Err(CarriageError::RlnCommitmentInvalid);
    }
    Ok(())
}

/// Signs `out.ephemeral_session_schnorr_sig` in place over `(tick, proof, out.opening, nonce)`.
pub fn sign_attention_presentation_into(
    ephemeral_schnorr_sk: &SchnorrSigningKey,
    tick: &QdnfCarriageMicroTick,
    proof: &AttentionProof,
    tick_blinding_nonce: [u8; 32],
    out: &mut BlindedAttentionPresentation,
) -> Result<(), CarriageError> {
    let digest = attention_pres_digest(tick, proof, &out.opening, &tick_blinding_nonce);
    let mut aux_h = blake3::Hasher::new();
    aux_h.update(b"qualia-carriage/attention-schnorr-aux/v1\0");
    aux_h.update(&digest);
    aux_h.update(&tick_blinding_nonce);
    let aux_rand = *aux_h.finalize().as_bytes();
    out.ephemeral_session_schnorr_sig = sign_schnorr_raw(ephemeral_schnorr_sk, &digest, &aux_rand)
        .ok_or(CarriageError::SigningFailed)?;
    out.tick_blinding_nonce = tick_blinding_nonce;
    Ok(())
}

/// Signs an unlinkable per-tick presentation with the session-bound ephemeral Schnorr key.
pub fn sign_attention_presentation(
    ephemeral_schnorr_sk: &SchnorrSigningKey,
    tick: &QdnfCarriageMicroTick,
    proof: &AttentionProof,
    opening: RlnOpeningProof,
    tick_blinding_nonce: [u8; 32],
) -> Result<BlindedAttentionPresentation, CarriageError> {
    let mut out = BlindedAttentionPresentation {
        ephemeral_session_schnorr_sig: [0u8; 64],
        tick_blinding_nonce,
        opening,
    };
    sign_attention_presentation_into(ephemeral_schnorr_sk, tick, proof, tick_blinding_nonce, &mut out)?;
    Ok(out)
}

/// Client-prepared blinded session commitment request (contains zero `rln_slash_key`,
/// `entity_blinding_salt`, or `ephemeral_schnorr_sk` material; safe to send to the issuer).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SessionCommitmentRequest {
    pub session_blinding_nonce: [u8; 32],
    pub session_c0_anchor: [u8; 32],
    pub ephemeral_session_schnorr_vk: [u8; 32],
    pub ephemeral_key_pop_sig: [u8; 64],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
}

/// Client-side preparation producing a blinded [`SessionCommitmentRequest`] with an ephemeral
/// Schnorr proof-of-possession and explicit caller-supplied `session_blinding_nonce`.
/// Zero RLN secret material (`rln_slash_key`, `entity_blinding_salt`) leaves the client.
#[allow(clippy::too_many_arguments)]
pub fn prepare_session_commitment_with_nonce(
    rln_slash_key: u32,
    entity_blinding_salt: &[u8; 32],
    session_id: &[u8; 32],
    ephemeral_schnorr_sk: &SchnorrSigningKey,
    session_blinding_nonce: [u8; 32],
    issued_epoch: u64,
    expiry_epoch: u64,
) -> Result<SessionCommitmentRequest, CarriageError> {
    if rln_slash_key == 0 || rln_slash_key >= M31_PRIME {
        return Err(CarriageError::InvalidRlnSlashKey);
    }
    if issued_epoch > expiry_epoch {
        return Err(CarriageError::InvalidEpochWindow);
    }
    if ct_eq_32(&session_blinding_nonce, &[0u8; 32]) {
        return Err(CarriageError::InvalidPresentationSignature);
    }
    let mut ephemeral_session_schnorr_vk = [0u8; 32];
    ephemeral_session_schnorr_vk
        .copy_from_slice(ephemeral_schnorr_sk.verifying_key().to_bytes().as_slice());
    if SchnorrVerifyingKey::from_bytes(&ephemeral_session_schnorr_vk).is_err() {
        return Err(CarriageError::InvalidPresentationSignature);
    }
    let session_c0_anchor =
        compute_rln_session_c0_anchor(rln_slash_key, entity_blinding_salt, session_id)
            .ok_or(CarriageError::InvalidRlnSlashKey)?;
    let digest = session_pres_digest(
        session_id,
        &session_blinding_nonce,
        &session_c0_anchor,
        &ephemeral_session_schnorr_vk,
        issued_epoch,
        expiry_epoch,
    );
    let pop_msg = ephemeral_pop_digest(&digest);
    let mut pop_aux_h = blake3::Hasher::new();
    pop_aux_h.update(b"qualia-carriage/ephemeral-pop-aux/v3\0");
    pop_aux_h.update(&pop_msg);
    pop_aux_h.update(&session_blinding_nonce);
    let pop_aux = *pop_aux_h.finalize().as_bytes();
    let ephemeral_key_pop_sig = sign_schnorr_raw(ephemeral_schnorr_sk, &pop_msg, &pop_aux)
        .ok_or(CarriageError::SigningFailed)?;
    Ok(SessionCommitmentRequest {
        session_blinding_nonce,
        session_c0_anchor,
        ephemeral_session_schnorr_vk,
        ephemeral_key_pop_sig,
        issued_epoch,
        expiry_epoch,
    })
}

/// Client-side helper deriving an unlinkable non-zero `session_blinding_nonce` locally and
/// returning a blinded [`SessionCommitmentRequest`]. Zero `rln_slash_key` or
/// `entity_blinding_salt` ever leaves the client.
#[allow(clippy::too_many_arguments)]
pub fn prepare_session_commitment(
    rln_slash_key: u32,
    entity_blinding_salt: &[u8; 32],
    session_id: &[u8; 32],
    ephemeral_schnorr_sk: &SchnorrSigningKey,
    issued_epoch: u64,
    expiry_epoch: u64,
) -> Result<SessionCommitmentRequest, CarriageError> {
    let mut nh = blake3::Hasher::new();
    nh.update(b"qualia-carriage/session-blinding-nonce/v3\0");
    nh.update(entity_blinding_salt);
    nh.update(session_id);
    nh.update(ephemeral_schnorr_sk.verifying_key().to_bytes().as_slice());
    nh.update(&issued_epoch.to_le_bytes());
    nh.update(&expiry_epoch.to_le_bytes());
    let mut nonce = *nh.finalize().as_bytes();
    if ct_eq_32(&nonce, &[0u8; 32]) { nonce[0] = 1; }
    prepare_session_commitment_with_nonce(
        rln_slash_key,
        entity_blinding_salt,
        session_id,
        ephemeral_schnorr_sk,
        nonce,
        issued_epoch,
        expiry_epoch,
    )
}

/// Issuer-side delegation signing strictly over a blinded [`SessionCommitmentRequest`].
/// Verifies `req.ephemeral_key_pop_sig` before signing with `issuer_sk`; never receives
/// `rln_slash_key`, `entity_blinding_salt`, or `ephemeral_schnorr_sk`.
pub fn issue_session_delegation(
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    session_id: &[u8; 32],
    req: &SessionCommitmentRequest,
) -> Result<SessionAttentionPresentation, CarriageError> {
    if req.issued_epoch > req.expiry_epoch {
        return Err(CarriageError::InvalidEpochWindow);
    }
    if ct_eq_32(&req.session_blinding_nonce, &[0u8; 32])
        || ct_eq_32(&req.session_c0_anchor, &[0u8; 32])
    {
        return Err(CarriageError::InvalidPresentationSignature);
    }
    if SchnorrVerifyingKey::from_bytes(&req.ephemeral_session_schnorr_vk).is_err() {
        return Err(CarriageError::InvalidPresentationSignature);
    }
    let digest = session_pres_digest(
        session_id,
        &req.session_blinding_nonce,
        &req.session_c0_anchor,
        &req.ephemeral_session_schnorr_vk,
        req.issued_epoch,
        req.expiry_epoch,
    );
    verify_ephemeral_pop(&req.ephemeral_session_schnorr_vk, &digest, &req.ephemeral_key_pop_sig)?;
    let issuer_vk_bytes = encode_mldsa65_vk(&issuer_sk.verifying_key());
    let sig = issuer_sk
        .sign_deterministic(&digest, ATTENTION_SESSION_CTX)
        .map_err(|_| CarriageError::SigningFailed)?;
    let mut presentation_sig = [0u8; ML_DSA_65_SIG_LEN];
    presentation_sig.copy_from_slice(sig.encode().as_slice());
    Ok(SessionAttentionPresentation {
        issuer_vk_bytes,
        presentation_sig,
        session_blinding_nonce: req.session_blinding_nonce,
        session_c0_anchor: req.session_c0_anchor,
        ephemeral_session_schnorr_vk: req.ephemeral_session_schnorr_vk,
        ephemeral_key_pop_sig: req.ephemeral_key_pop_sig,
        issued_epoch: req.issued_epoch,
        expiry_epoch: req.expiry_epoch,
    })
}
