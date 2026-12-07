//! FIPS 205 `SLH-DSA` Multi-Decade Archival Root Sealer for `.qar` (`QAR\0` v1)
//! Custody Chains and *Evidence Act* Live-Call Witness Receipts.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::{is_all_zero_32, push_len_str, validate_did_qi_str, AnchorBindingError};
use crate::crypto::network::slh_dsa::{
    self, seal_archival_root, verify_archival_root, ArchivalRootProfile, ArchivalSealHeader,
    SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature,
};

/// Maximum causal `.emf` Photon-Loop round-trip latency (ms) before deepfake rejection.
pub const MAX_CAUSAL_PHOTON_LOOP_MS: f32 = 30.0;
/// Minimum required `rPPG` / PAD presentation-attack-detection score.
pub const MIN_RPPG_LIVENESS_PAD_SCORE: f64 = 0.85;

/// Four mandatory bitemporal & filesystem timestamps preserved inside `.qar` (`QAR\0` v1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitemporalTimestamps {
    pub original_created_at_unix: u64,
    pub original_modified_at_unix: u64,
    pub sanctuary_ingested_at_unix: u64,
    pub archived_superseded_at_unix: u64,
}

impl BitemporalTimestamps {
    /// Validates bitemporal chronology fail-closed.
    pub fn validate_chronology(&self) -> Result<(), AnchorBindingError> {
        if self.original_modified_at_unix < self.original_created_at_unix {
            return Err(AnchorBindingError::InvalidInput(
                "invalid chronology: original_modified_at < original_created_at",
            ));
        }
        if self.sanctuary_ingested_at_unix < self.original_created_at_unix {
            return Err(AnchorBindingError::InvalidInput(
                "invalid chronology: sanctuary_ingested_at < original_created_at",
            ));
        }
        if self.archived_superseded_at_unix < self.original_modified_at_unix
            || self.archived_superseded_at_unix < self.sanctuary_ingested_at_unix
        {
            return Err(AnchorBindingError::InvalidInput(
                "invalid chronology: archived_superseded_at precedes modification or ingestion",
            ));
        }
        Ok(())
    }
}

/// Multi-decade `.qar` physical custody chain root input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QarCustodyChainRootInput<'a> {
    pub custodian_did: &'a str,
    pub logical_artifact_id: &'a str,
    pub chain_tip_hash: [u8; 32],
    pub event_count: u64,
    pub timestamps: BitemporalTimestamps,
    pub epoch: u64,
}

/// *Evidence Act* (ss 48, 69, 146, 147, 161) `.qar` live-call witness root input
/// (strictly forbids archiving raw home video or raw audio).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QarLiveCallWitnessInput<'a> {
    pub local_did_qi: &'a str,
    pub remote_did_qi: &'a str,
    pub call_session_id: &'a str,
    pub statement_sha256: [u8; 32],
    pub photon_loop_latency_ms: f32,
    pub rppg_liveness_pad_score: f64,
    pub raw_video_archived: bool,
    pub raw_audio_archived: bool,
    pub timestamps: BitemporalTimestamps,
    pub epoch: u64,
}

/// Signed `.qar` (`QAR\0` v1) archival root seal backed by FIPS 205 `SLH-DSA`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QarArchivalRootSeal {
    pub header: ArchivalSealHeader,
    pub custodian_did: String,
    pub public_key: SlhDsaPublicKey,
    pub signature: SlhDsaSignature,
}

/// Wraps finalized `crypto::network::slh_dsa` archival root-signing profiles for `.qar` roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlhDsaArchivalRootSealer {
    profile: ArchivalRootProfile,
}

impl Default for SlhDsaArchivalRootSealer {
    fn default() -> Self {
        Self::new_cold_storage_256s()
    }
}

impl SlhDsaArchivalRootSealer {
    /// Category 5 `.qar` cold-storage profile (`SLH-DSA-SHA2-256s`).
    pub const fn new_cold_storage_256s() -> Self {
        Self {
            profile: ArchivalRootProfile::QAR_COLD_STORAGE_256S,
        }
    }

    /// Category 1 `.qar` fast-verification profile (`SLH-DSA-SHA2-128s`).
    pub const fn new_fast_verification_128s() -> Self {
        Self {
            profile: ArchivalRootProfile::QAR_FAST_VERIFICATION_128S,
        }
    }

    #[inline]
    pub const fn profile(&self) -> ArchivalRootProfile {
        self.profile
    }

    /// Deterministically derives an archival `SLH-DSA` keypair from a non-zero 32-byte seed.
    pub fn keygen_from_seed(
        &self,
        seed: &[u8; 32],
    ) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), AnchorBindingError> {
        if is_all_zero_32(seed) {
            return Err(AnchorBindingError::InvalidSeed);
        }
        Ok(self.profile.keygen_from_seed(seed)?)
    }

    /// Generates a fresh archival `SLH-DSA` keypair from OS entropy.
    pub fn generate_keypair(&self) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), AnchorBindingError> {
        Ok(slh_dsa::keygen(self.profile.variant())?)
    }

    /// Computes and seals a `.qar` (`QAR\0` v1) custody-chain root with `SLH-DSA`.
    pub fn seal_custody_chain_root(
        &self,
        sk: &SlhDsaSecretKey,
        input: &QarCustodyChainRootInput<'_>,
    ) -> Result<QarArchivalRootSeal, AnchorBindingError> {
        let root_digest = custody_chain_root_digest(input)?;
        self.seal_raw_qar_root(sk, input.custodian_did, input.epoch, root_digest)
    }

    /// Verifies a `.qar` custody-chain root seal fail-closed against `input` and optional pinned `pk`.
    pub fn verify_custody_chain_root(
        &self,
        seal: &QarArchivalRootSeal,
        input: &QarCustodyChainRootInput<'_>,
        expected_pk: Option<&SlhDsaPublicKey>,
    ) -> Result<(), AnchorBindingError> {
        let expected_digest = custody_chain_root_digest(input)?;
        if seal.custodian_did != input.custodian_did {
            return Err(AnchorBindingError::SignerMismatch);
        }
        self.verify_raw_qar_root(seal, input.epoch, expected_digest, expected_pk)
    }

    /// Computes and seals an *Evidence Act* `.qar` live-call witness root with `SLH-DSA`,
    /// rejecting raw video/audio archival and sub-threshold liveness fail-closed.
    pub fn seal_live_call_witness_root(
        &self,
        sk: &SlhDsaSecretKey,
        input: &QarLiveCallWitnessInput<'_>,
    ) -> Result<QarArchivalRootSeal, AnchorBindingError> {
        let root_digest = live_call_witness_root_digest(input)?;
        self.seal_raw_qar_root(sk, input.local_did_qi, input.epoch, root_digest)
    }

    /// Verifies an *Evidence Act* `.qar` live-call witness root seal fail-closed.
    pub fn verify_live_call_witness_root(
        &self,
        seal: &QarArchivalRootSeal,
        input: &QarLiveCallWitnessInput<'_>,
        expected_pk: Option<&SlhDsaPublicKey>,
    ) -> Result<(), AnchorBindingError> {
        let expected_digest = live_call_witness_root_digest(input)?;
        if seal.custodian_did != input.local_did_qi {
            return Err(AnchorBindingError::SignerMismatch);
        }
        self.verify_raw_qar_root(seal, input.epoch, expected_digest, expected_pk)
    }

    fn seal_raw_qar_root(
        &self,
        sk: &SlhDsaSecretKey,
        custodian_did: &str,
        epoch: u64,
        root_digest: [u8; 32],
    ) -> Result<QarArchivalRootSeal, AnchorBindingError> {
        if sk.variant() != self.profile.variant() {
            return Err(AnchorBindingError::MalformedFrame(
                "SLH-DSA secret key variant does not match archival profile",
            ));
        }
        if self.profile.expected_magic() != *b"QAR\0" {
            return Err(AnchorBindingError::MalformedFrame(
                "archival profile magic must be QAR\\0",
            ));
        }
        let header = ArchivalSealHeader::new(self.profile, epoch, root_digest);
        let signature = seal_archival_root(sk, &header)?;
        let public_key = sk.public_key();
        Ok(QarArchivalRootSeal {
            header,
            custodian_did: custodian_did.to_string(),
            public_key,
            signature,
        })
    }

    fn verify_raw_qar_root(
        &self,
        seal: &QarArchivalRootSeal,
        expected_epoch: u64,
        expected_root_digest: [u8; 32],
        expected_pk: Option<&SlhDsaPublicKey>,
    ) -> Result<(), AnchorBindingError> {
        if seal.header.profile != self.profile || seal.header.magic != *b"QAR\0" {
            return Err(AnchorBindingError::MalformedFrame(
                "QAR\\0 archival profile or magic mismatch",
            ));
        }
        if seal.header.epoch != expected_epoch {
            return Err(AnchorBindingError::EpochMismatch);
        }
        if !super::ct_eq_32(&seal.header.root_digest, &expected_root_digest) {
            return Err(AnchorBindingError::CommitmentMismatch);
        }
        if let Some(pin) = expected_pk {
            if &seal.public_key != pin {
                return Err(AnchorBindingError::SignerMismatch);
            }
        }
        verify_archival_root(&seal.public_key, &seal.header, &seal.signature)?;
        Ok(())
    }
}

fn custody_chain_root_digest(
    input: &QarCustodyChainRootInput<'_>,
) -> Result<[u8; 32], AnchorBindingError> {
    validate_did_qi_str(input.custodian_did)?;
    if input.logical_artifact_id.trim().is_empty() || input.event_count == 0 {
        return Err(AnchorBindingError::InvalidInput(
            "logical_artifact_id and event_count must be non-empty",
        ));
    }
    if is_all_zero_32(&input.chain_tip_hash) {
        return Err(AnchorBindingError::InvalidInput(
            "chain_tip_hash cannot be all-zero",
        ));
    }
    input.timestamps.validate_chronology()?;
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, input.custodian_did);
    push_len_str(&mut buf, input.logical_artifact_id);
    buf.extend_from_slice(&input.chain_tip_hash);
    buf.extend_from_slice(&input.event_count.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.original_created_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.original_modified_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.sanctuary_ingested_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.archived_superseded_at_unix.to_be_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:qar:custody-chain-root:v1");
    h.update(&buf);
    Ok(*h.finalize().as_bytes())
}

fn live_call_witness_root_digest(
    input: &QarLiveCallWitnessInput<'_>,
) -> Result<[u8; 32], AnchorBindingError> {
    validate_did_qi_str(input.local_did_qi)?;
    validate_did_qi_str(input.remote_did_qi)?;
    if input.call_session_id.trim().is_empty() {
        return Err(AnchorBindingError::InvalidInput(
            "call_session_id cannot be empty",
        ));
    }
    if input.raw_video_archived || input.raw_audio_archived {
        return Err(AnchorBindingError::Unauthorized(
            "raw home video/audio must never be archived in .qar witness receipts",
        ));
    }
    if is_all_zero_32(&input.statement_sha256) {
        return Err(AnchorBindingError::InvalidInput(
            "statement_sha256 cannot be all-zero",
        ));
    }
    if !input.photon_loop_latency_ms.is_finite()
        || input.photon_loop_latency_ms <= 0.0
        || input.photon_loop_latency_ms >= MAX_CAUSAL_PHOTON_LOOP_MS
    {
        return Err(AnchorBindingError::Unauthorized(
            "live-call photon loop latency failed causal <30 ms gate",
        ));
    }
    if !input.rppg_liveness_pad_score.is_finite()
        || input.rppg_liveness_pad_score < MIN_RPPG_LIVENESS_PAD_SCORE
    {
        return Err(AnchorBindingError::Unauthorized(
            "live-call rPPG PAD score below minimum liveness threshold",
        ));
    }
    input.timestamps.validate_chronology()?;
    let mut buf = Vec::with_capacity(256);
    push_len_str(&mut buf, input.local_did_qi);
    push_len_str(&mut buf, input.remote_did_qi);
    push_len_str(&mut buf, input.call_session_id);
    buf.extend_from_slice(&input.statement_sha256);
    buf.extend_from_slice(&input.photon_loop_latency_ms.to_bits().to_be_bytes());
    buf.extend_from_slice(&input.rppg_liveness_pad_score.to_bits().to_be_bytes());
    buf.extend_from_slice(&input.timestamps.original_created_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.original_modified_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.sanctuary_ingested_at_unix.to_be_bytes());
    buf.extend_from_slice(&input.timestamps.archived_superseded_at_unix.to_be_bytes());
    let mut h = blake3::Hasher::new_derive_key("qualia:qar:live-call-witness-root:v1");
    h.update(&buf);
    Ok(*h.finalize().as_bytes())
}
