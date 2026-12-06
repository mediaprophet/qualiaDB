//! Live CRY-02 PQ Handshake Initiator & Responder state machines with
//! hybrid `ML-KEM-768 + X25519` key exchange, length-delimited transcripts,
//! mutual QECP-87 proofs, forbidden 0-RTT, and epoch key ratcheting.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::fsm::{application_data_allowed, qlink_domain, qsession_domain, transition};
use super::wire::{
    HandshakeInitiatorShare, HandshakeProof, HandshakeResponderShare, HANDSHAKE_PROOF_CONTEXT,
};
use crate::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hybrid_kem::reject_weak_x25519_point;
use crate::crypto::network::kem::{self, MlKem768Secret};
use crate::crypto::network::qecp::{
    sign_qecp87, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
};
use crate::crypto::network::transcript::Transcript;
use crate::crypto::network::types::{
    AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_TAG_LEN, ML_KEM_768_PK_LEN, X25519_LEN,
};
use crate::crypto::network::x25519::X25519Secret;
use crate::net::qdnf::crypto::finished::{finished_mac, verify_finished};
use crate::net::qdnf::crypto::handshake::{reject_reflected_share, HandshakeState};
use crate::net::qdnf::crypto::schedule::{derive_handshake_keys, derive_traffic_update};
use crate::net::qdnf::types::StrongDigest;

/// Traffic frame overhead: `epoch(8) || seq(8) || tag(16) = 32` bytes.
const TRAFFIC_FRAME_OVERHEAD: usize = 8 + 8 + AEAD_TAG_LEN;

#[derive(Zeroize, ZeroizeOnDrop)]
struct TrafficKeys {
    i2r: [u8; AEAD_KEY_LEN],
    r2i: [u8; AEAD_KEY_LEN],
    epoch: u64,
    tx_seq: u64,
    rx_seq: u64,
}

impl TrafficKeys {
    fn new(i2r: [u8; AEAD_KEY_LEN], r2i: [u8; AEAD_KEY_LEN]) -> Self {
        Self {
            i2r,
            r2i,
            epoch: 1,
            tx_seq: 0,
            rx_seq: 0,
        }
    }

    fn nonce(epoch: u64, seq: u64, is_i2r: bool) -> [u8; AEAD_NONCE_LEN] {
        let mut n = [0u8; AEAD_NONCE_LEN];
        let ep_lo = (epoch as u32) ^ if is_i2r { 0 } else { 0x8000_0000 };
        n[0..4].copy_from_slice(&ep_lo.to_be_bytes());
        n[4..12].copy_from_slice(&seq.to_be_bytes());
        n
    }

    fn seal(&mut self, is_i2r: bool, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let seq = self.tx_seq;
        self.tx_seq = seq.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        let key = if is_i2r { &self.i2r } else { &self.r2i };
        let nonce = Self::nonce(self.epoch, seq, is_i2r);

        let mut frame = Vec::with_capacity(TRAFFIC_FRAME_OVERHEAD + plaintext.len());
        frame.extend_from_slice(&self.epoch.to_be_bytes());
        frame.extend_from_slice(&seq.to_be_bytes());
        frame.extend_from_slice(plaintext);

        let mut full_aad = Vec::with_capacity(16 + aad.len());
        full_aad.extend_from_slice(&frame[..16]);
        full_aad.extend_from_slice(aad);

        let mut tag = [0u8; AEAD_TAG_LEN];
        encrypt_in_place(key, &nonce, &full_aad, &mut frame[16..], &mut tag)?;
        frame.extend_from_slice(&tag);
        Ok(frame)
    }

    fn open(&mut self, is_i2r: bool, frame: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if frame.len() < TRAFFIC_FRAME_OVERHEAD {
            return Err(CryptoError::Truncated);
        }
        let frame_epoch = u64::from_be_bytes(frame[0..8].try_into().unwrap());
        let frame_seq = u64::from_be_bytes(frame[8..16].try_into().unwrap());
        if frame_epoch != self.epoch {
            return Err(CryptoError::StaleGeneration);
        }
        if frame_seq < self.rx_seq {
            return Err(CryptoError::Replay);
        }
        let ct_end = frame.len() - AEAD_TAG_LEN;
        let mut buf = frame[16..ct_end].to_vec();
        let mut tag = [0u8; AEAD_TAG_LEN];
        tag.copy_from_slice(&frame[ct_end..]);

        let mut full_aad = Vec::with_capacity(16 + aad.len());
        full_aad.extend_from_slice(&frame[..16]);
        full_aad.extend_from_slice(aad);

        let key = if is_i2r { &self.i2r } else { &self.r2i };
        let nonce = Self::nonce(frame_epoch, frame_seq, is_i2r);
        decrypt_in_place(key, &nonce, &full_aad, &mut buf, &tag)?;
        self.rx_seq = frame_seq.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        Ok(buf)
    }

    fn ratchet(&mut self) -> Result<(), CryptoError> {
        let next_epoch = self.epoch.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        let (next_i2r, next_r2i) = derive_traffic_update(&self.i2r, &self.r2i, next_epoch)?;
        self.i2r.zeroize();
        self.r2i.zeroize();
        self.i2r = next_i2r;
        self.r2i = next_r2i;
        self.epoch = next_epoch;
        self.tx_seq = 0;
        self.rx_seq = 0;
        Ok(())
    }
}

fn build_transcript(
    init_share: &HandshakeInitiatorShare,
    resp_share: &HandshakeResponderShare,
) -> Result<Transcript, CryptoError> {
    let mut t = Transcript::new();
    t.append(b"qlink", qlink_domain())?;
    t.append(b"qsession", qsession_domain())?;
    t.append(b"ishare", &init_share.to_bytes())?;
    t.append(b"rshare", &resp_share.to_bytes())?;
    Ok(t)
}

/// Live CRY-02 PQ Handshake Initiator (`ML-KEM-768 + X25519` + mutual QECP-87).
pub struct PqHandshakeInitiator {
    state: HandshakeState,
    identity_sk: QecpSecretKey87,
    peer_identity_pk: QecpPublicKey87,
    eph_kem_sk: Option<MlKem768Secret>,
    eph_x25519_sk: Zeroizing<[u8; X25519_LEN]>,
    init_share: Option<HandshakeInitiatorShare>,
    transcript_digest: StrongDigest,
    keys: Option<TrafficKeys>,
}

impl fmt::Debug for PqHandshakeInitiator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqHandshakeInitiator")
            .field("state", &self.state)
            .field("secrets", &"[REDACTED]")
            .finish()
    }
}

impl Drop for PqHandshakeInitiator {
    fn drop(&mut self) {
        self.eph_kem_sk = None;
        self.eph_x25519_sk.zeroize();
        self.keys = None;
    }
}

impl PqHandshakeInitiator {
    /// Initializes an initiator pinned to the expected responder `peer_identity_pk`.
    pub fn new(
        identity_sk: QecpSecretKey87,
        peer_identity_pk: QecpPublicKey87,
    ) -> Result<Self, CryptoError> {
        Ok(Self {
            state: HandshakeState::Idle,
            identity_sk,
            peer_identity_pk,
            eph_kem_sk: None,
            eph_x25519_sk: Zeroizing::new([0u8; X25519_LEN]),
            init_share: None,
            transcript_digest: StrongDigest::ZERO,
            keys: None,
        })
    }

    #[inline]
    pub fn state(&self) -> HandshakeState {
        self.state
    }

    #[inline]
    pub fn transcript_digest(&self) -> StrongDigest {
        self.transcript_digest
    }

    /// Generates ephemeral `ML-KEM-768 + X25519` share and advances `Idle -> Reachability -> SharesExchanged`.
    pub fn build_initiator_share(&mut self) -> Result<HandshakeInitiatorShare, CryptoError> {
        let s1 = transition(self.state, HandshakeState::Reachability)?;
        let (ml_sk, ml_pk) = MlKem768Secret::generate()?;
        let mut x_sk = Zeroizing::new([0u8; X25519_LEN]);
        fill_os(&mut x_sk[..])?;
        let x_pk = X25519Secret::from_bytes(*x_sk).public();
        reject_weak_x25519_point(&x_pk)?;

        let share = HandshakeInitiatorShare {
            ml_kem_pk: ml_pk,
            x25519_pk: x_pk,
        };
        let s2 = transition(s1, HandshakeState::SharesExchanged)?;
        self.state = s2;
        self.eph_kem_sk = Some(ml_sk);
        self.eph_x25519_sk = x_sk;
        self.init_share = Some(share.clone());
        Ok(share)
    }

    /// Processes framed responder share bytes and proof; fails closed on downgrade or forgery.
    pub fn process_responder_wire_and_prove(
        &mut self,
        resp_wire: &[u8],
        resp_proof: &HandshakeProof,
    ) -> Result<HandshakeProof, CryptoError> {
        let resp_share = HandshakeResponderShare::from_bytes(resp_wire)?;
        self.process_responder_share_and_prove(&resp_share, resp_proof)
    }

    /// Processes responder share and raw proof bytes; fails closed on stripped/forged proof.
    pub fn process_responder_and_proof_bytes(
        &mut self,
        resp_share: &HandshakeResponderShare,
        resp_proof_bytes: &[u8],
    ) -> Result<HandshakeProof, CryptoError> {
        let resp_proof = HandshakeProof::from_bytes(resp_proof_bytes)?;
        self.process_responder_share_and_prove(resp_share, &resp_proof)
    }

    /// Decapsulates hybrid share, verifies responder's QECP-87 proof over the length-delimited
    /// transcript, computes initiator's QECP-87 proof, and advances to `Finished`.
    pub fn process_responder_share_and_prove(
        &mut self,
        resp_share: &HandshakeResponderShare,
        resp_proof: &HandshakeProof,
    ) -> Result<HandshakeProof, CryptoError> {
        let s_keys = transition(self.state, HandshakeState::HandshakeKeys)?;
        let init_share = self.init_share.as_ref().ok_or(CryptoError::Malformed)?;
        let ml_sk = self.eph_kem_sk.as_ref().ok_or(CryptoError::Malformed)?;

        reject_weak_x25519_point(&resp_share.x25519_pk)?;
        reject_reflected_share(&init_share.x25519_pk, &resp_share.x25519_pk)?;

        let ml_ss = Zeroizing::new(ml_sk.decapsulate(&resp_share.ml_kem_ct)?);
        let dh_ss = Zeroizing::new(
            X25519Secret::from_bytes(*self.eph_x25519_sk).diffie_hellman(&resp_share.x25519_pk)?,
        );

        let transcript = build_transcript(init_share, resp_share)?;
        let derived = derive_handshake_keys(&ml_ss, &dh_ss, &transcript)?;
        let s_proofs = transition(s_keys, HandshakeState::Proofs)?;

        // Fail closed on invalid responder QECP-87 dual proof.
        verify_qecp87(
            &self.peer_identity_pk,
            &derived.transcript_digest.0,
            HANDSHAKE_PROOF_CONTEXT,
            &resp_proof.qecp,
        )?;

        // Bind directional Finished MAC confirmation internally before signing initiator proof.
        let r2i_fin = finished_mac(&derived.responder_to_initiator, &derived.transcript_digest, false)?;
        verify_finished(
            &derived.responder_to_initiator,
            &derived.transcript_digest,
            false,
            &r2i_fin,
        )?;

        let mut init_qecp = QecpProof87::zeroed();
        sign_qecp87(
            &self.identity_sk,
            &derived.transcript_digest.0,
            HANDSHAKE_PROOF_CONTEXT,
            &mut init_qecp,
        )?;

        let s_finished = transition(s_proofs, HandshakeState::Finished)?;
        self.state = s_finished;
        self.transcript_digest = derived.transcript_digest;
        self.keys = Some(TrafficKeys::new(
            derived.initiator_to_responder,
            derived.responder_to_initiator,
        ));
        // Scrub ephemeral secrets once handshake keys are established.
        self.eph_kem_sk = None;
        self.eph_x25519_sk.zeroize();

        Ok(HandshakeProof { qecp: init_qecp })
    }

    /// Transitions `Finished -> Traffic`. Forbidden before mutual proof verification.
    pub fn complete_traffic(&mut self) -> Result<(), CryptoError> {
        self.state = transition(self.state, HandshakeState::Traffic)?;
        Ok(())
    }

    /// Encrypts application traffic (strictly forbidden before `Traffic`; 0-RTT fails closed).
    pub fn seal_traffic(&mut self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Downgrade);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.seal(true, plaintext, aad)
    }

    /// Decrypts peer traffic in `Traffic` state.
    pub fn open_traffic(&mut self, frame: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Downgrade);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.open(false, frame, aad)
    }

    /// Advances both directional traffic keys to the next epoch and scrubs old keys.
    pub fn ratchet(&mut self) -> Result<(), CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Unauthorized);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.ratchet()
    }
}

/// Live CRY-02 PQ Handshake Responder (`ML-KEM-768 + X25519` + mutual QECP-87).
pub struct PqHandshakeResponder {
    state: HandshakeState,
    identity_sk: QecpSecretKey87,
    peer_identity_pk: QecpPublicKey87,
    transcript_digest: StrongDigest,
    keys: Option<TrafficKeys>,
}

impl fmt::Debug for PqHandshakeResponder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqHandshakeResponder")
            .field("state", &self.state)
            .field("secrets", &"[REDACTED]")
            .finish()
    }
}

impl Drop for PqHandshakeResponder {
    fn drop(&mut self) {
        self.keys = None;
    }
}

impl PqHandshakeResponder {
    /// Initializes a responder pinned to the expected initiator `peer_identity_pk`.
    pub fn new(
        identity_sk: QecpSecretKey87,
        peer_identity_pk: QecpPublicKey87,
    ) -> Result<Self, CryptoError> {
        Ok(Self {
            state: HandshakeState::Idle,
            identity_sk,
            peer_identity_pk,
            transcript_digest: StrongDigest::ZERO,
            keys: None,
        })
    }

    #[inline]
    pub fn state(&self) -> HandshakeState {
        self.state
    }

    #[inline]
    pub fn transcript_digest(&self) -> StrongDigest {
        self.transcript_digest
    }

    /// Parses framed initiator wire bytes (rejecting classical downgrade) and responds.
    pub fn accept_initiator_wire_and_respond(
        &mut self,
        init_wire: &[u8],
    ) -> Result<(HandshakeResponderShare, HandshakeProof), CryptoError> {
        let init_share = HandshakeInitiatorShare::from_bytes(init_wire)?;
        self.accept_initiator_and_respond(&init_share)
    }

    /// Encapsulates to initiator share, binds length-delimited transcript into QLink/QSession keys,
    /// produces responder QECP-87 proof, and advances `Idle -> ... -> Proofs`.
    pub fn accept_initiator_and_respond(
        &mut self,
        init_share: &HandshakeInitiatorShare,
    ) -> Result<(HandshakeResponderShare, HandshakeProof), CryptoError> {
        let s1 = transition(self.state, HandshakeState::Reachability)?;
        reject_weak_x25519_point(&init_share.x25519_pk)?;
        let mut init_ml_pk = [0u8; ML_KEM_768_PK_LEN];
        init_ml_pk.copy_from_slice(&init_share.ml_kem_pk);

        let (ml_ss_raw, ml_ct) = kem::encapsulate(&init_ml_pk)?;
        let ml_ss = Zeroizing::new(ml_ss_raw);

        let mut x_sk = Zeroizing::new([0u8; X25519_LEN]);
        fill_os(&mut x_sk[..])?;
        let x_sec = X25519Secret::from_bytes(*x_sk);
        let x_pk = x_sec.public();
        reject_weak_x25519_point(&x_pk)?;
        reject_reflected_share(&init_share.x25519_pk, &x_pk)?;
        let dh_ss = Zeroizing::new(x_sec.diffie_hellman(&init_share.x25519_pk)?);

        let resp_share = HandshakeResponderShare {
            ml_kem_ct: ml_ct,
            x25519_pk: x_pk,
        };
        let s2 = transition(s1, HandshakeState::SharesExchanged)?;
        let transcript = build_transcript(init_share, &resp_share)?;
        let derived = derive_handshake_keys(&ml_ss, &dh_ss, &transcript)?;
        let s3 = transition(s2, HandshakeState::HandshakeKeys)?;

        let mut resp_qecp = QecpProof87::zeroed();
        sign_qecp87(
            &self.identity_sk,
            &derived.transcript_digest.0,
            HANDSHAKE_PROOF_CONTEXT,
            &mut resp_qecp,
        )?;
        let s4 = transition(s3, HandshakeState::Proofs)?;

        self.state = s4;
        self.transcript_digest = derived.transcript_digest;
        self.keys = Some(TrafficKeys::new(
            derived.initiator_to_responder,
            derived.responder_to_initiator,
        ));
        Ok((resp_share, HandshakeProof { qecp: resp_qecp }))
    }

    /// Verifies initiator raw proof wire bytes and transitions `Proofs -> Finished`.
    pub fn verify_initiator_proof_bytes_and_finish(
        &mut self,
        init_proof_bytes: &[u8],
    ) -> Result<(), CryptoError> {
        let proof = HandshakeProof::from_bytes(init_proof_bytes)?;
        self.verify_initiator_proof_and_finish(&proof)
    }

    /// Verifies initiator QECP-87 proof against transcript digest and transitions `Proofs -> Finished`.
    pub fn verify_initiator_proof_and_finish(
        &mut self,
        init_proof: &HandshakeProof,
    ) -> Result<(), CryptoError> {
        let next = transition(self.state, HandshakeState::Finished)?;
        verify_qecp87(
            &self.peer_identity_pk,
            &self.transcript_digest.0,
            HANDSHAKE_PROOF_CONTEXT,
            &init_proof.qecp,
        )?;
        let keys = self.keys.as_ref().ok_or(CryptoError::Unauthorized)?;
        let i2r_fin = finished_mac(&keys.i2r, &self.transcript_digest, true)?;
        verify_finished(&keys.i2r, &self.transcript_digest, true, &i2r_fin)?;
        self.state = next;
        Ok(())
    }

    /// Transitions `Finished -> Traffic`.
    pub fn complete_traffic(&mut self) -> Result<(), CryptoError> {
        self.state = transition(self.state, HandshakeState::Traffic)?;
        Ok(())
    }

    /// Encrypts responder-to-initiator traffic in `Traffic` state.
    pub fn seal_traffic(&mut self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Downgrade);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.seal(false, plaintext, aad)
    }

    /// Decrypts initiator-to-responder traffic in `Traffic` state.
    pub fn open_traffic(&mut self, frame: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Downgrade);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.open(true, frame, aad)
    }

    /// Advances traffic keys to the next epoch and scrubs old keys.
    pub fn ratchet(&mut self) -> Result<(), CryptoError> {
        if !application_data_allowed(self.state) {
            return Err(CryptoError::Unauthorized);
        }
        let keys = self.keys.as_mut().ok_or(CryptoError::Unauthorized)?;
        keys.ratchet()
    }
}
