//! CNSA 2.0 `QECP` (`Ed25519 + ML-DSA-87`) Cryptographic Living-Person Voice & Likeness Consent Vault.
//!
//! Enforces `single_algorithm_is_enough == false` across both classical (`Ed25519`) and post-quantum
//! (`ML-DSA-87`) signatures with zero heap allocation on verification hot-paths.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::crypto::network::ed25519::verify_with_context;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::mldsa87;
use crate::crypto::network::qecp::{
    QECP_BUNDLE87_WIRE_LEN, QECP_SUITE_MLDSA87_ED25519, QECP_WIRE_MAGIC, QecpProof87,
    QecpPublicKey87, QecpSecretKey87, encode_signed_bundle87, sign_qecp87_deterministic,
};
use crate::crypto::network::types::{
    ED25519_PK_LEN, ED25519_SIG_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN,
};

use super::types::CharacterConsentClaim;

pub const VOICE_CONSENT_DOMAIN_CTX: &[u8] = b"qualia:story-bible:voice-likeness-consent:v1";
pub const VOICE_CONSENT_GRANT_WIRE_MAGIC: [u8; 8] = *b"Q42VCNS1";
pub const SIGNED_VOICE_CONSENT_WIRE_LEN: usize = 64 + QECP_BUNDLE87_WIRE_LEN;

pub const CONSENT_SCOPE_VOICE_SYNTHESIS: u32 = 1 << 0;
pub const CONSENT_SCOPE_LIKENESS_RENDER: u32 = 1 << 1;
pub const CONSENT_SCOPE_EXTERNAL_BURST: u32 = 1 << 2;

/// Zero-heap 64-byte canonical Living `NaturalPerson` Voice & Likeness Consent Grant payload.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceConsentGrant {
    pub principal_did_hash: u64,
    pub character_did_hash: u64,
    pub project_did_hash: u64,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub scope_flags: u32,
    pub depicts_living_natural_person: bool,
    pub typed_as_owl_thing_or_artifact: bool,
    pub revoked: bool,
    pub _pad: u8,
}

impl VoiceConsentGrant {
    /// Deterministic 64-byte canonical wire encoding signed by `QECP-87` (zero heap).
    pub fn encode_canonical64(&self, out: &mut [u8; 64]) {
        out[0..8].copy_from_slice(&VOICE_CONSENT_GRANT_WIRE_MAGIC);
        out[8..16].copy_from_slice(&self.principal_did_hash.to_le_bytes());
        out[16..24].copy_from_slice(&self.character_did_hash.to_le_bytes());
        out[24..32].copy_from_slice(&self.project_did_hash.to_le_bytes());
        out[32..40].copy_from_slice(&self.issued_at_unix.to_le_bytes());
        out[40..48].copy_from_slice(&self.expires_at_unix.to_le_bytes());
        out[48..52].copy_from_slice(&self.scope_flags.to_le_bytes());
        out[52] = u8::from(self.depicts_living_natural_person);
        out[53] = u8::from(self.typed_as_owl_thing_or_artifact);
        out[54] = u8::from(self.revoked);
        out[55..64].fill(0);
    }

    pub fn decode_canonical64(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != 64 || bytes[0..8] != VOICE_CONSENT_GRANT_WIRE_MAGIC {
            return Err(CryptoError::Malformed);
        }
        let u64_at = |off: usize| -> u64 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&bytes[off..off + 8]);
            u64::from_le_bytes(b)
        };
        let mut sf = [0u8; 4];
        sf.copy_from_slice(&bytes[48..52]);
        Ok(Self {
            principal_did_hash: u64_at(8),
            character_did_hash: u64_at(16),
            project_did_hash: u64_at(24),
            issued_at_unix: u64_at(32),
            expires_at_unix: u64_at(40),
            scope_flags: u32::from_le_bytes(sf),
            depicts_living_natural_person: bytes[52] != 0,
            typed_as_owl_thing_or_artifact: bytes[53] != 0,
            revoked: bytes[54] != 0,
            _pad: 0,
        })
    }
}

/// Self-describing CNSA 2.0 `Ed25519 + ML-DSA-87` signed consent vault record (`7,385` bytes wire).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedVoiceConsentVaultEntry {
    pub grant: VoiceConsentGrant,
    pub signer_pk: QecpPublicKey87,
    pub proof: QecpProof87,
}

impl SignedVoiceConsentVaultEntry {
    pub fn sign_deterministic(
        secret: &QecpSecretKey87,
        grant: VoiceConsentGrant,
    ) -> Result<Self, CryptoError> {
        let signer_pk = secret.public_key()?;
        let mut msg = [0u8; 64];
        grant.encode_canonical64(&mut msg);
        let mut proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(secret, &msg, VOICE_CONSENT_DOMAIN_CTX, &mut proof)?;
        Ok(Self {
            grant,
            signer_pk,
            proof,
        })
    }

    /// Encode into fixed `7,385`-byte caller buffer (64B canonical grant + 7,321B `QecpSignedBundle87`).
    pub fn encode_into(&self, out: &mut [u8; SIGNED_VOICE_CONSENT_WIRE_LEN]) {
        let mut grant_buf = [0u8; 64];
        self.grant.encode_canonical64(&mut grant_buf);
        out[0..64].copy_from_slice(&grant_buf);
        let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
        encode_signed_bundle87(&self.signer_pk, &self.proof, &mut bundle);
        out[64..].copy_from_slice(&bundle);
    }

    pub fn decode_slice(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != SIGNED_VOICE_CONSENT_WIRE_LEN {
            return Err(CryptoError::Malformed);
        }
        let grant = VoiceConsentGrant::decode_canonical64(&bytes[0..64])?;
        let bundle = &bytes[64..];
        if bundle[0..5] != QECP_WIRE_MAGIC || bundle[5] != QECP_SUITE_MLDSA87_ED25519 {
            return Err(CryptoError::Unsupported);
        }
        let mut cur = 6usize;
        let mut mldsa87_pk = [0u8; ML_DSA_87_PK_LEN];
        mldsa87_pk.copy_from_slice(&bundle[cur..cur + ML_DSA_87_PK_LEN]);
        cur += ML_DSA_87_PK_LEN;
        let mut ed25519_pk = [0u8; ED25519_PK_LEN];
        ed25519_pk.copy_from_slice(&bundle[cur..cur + ED25519_PK_LEN]);
        cur += ED25519_PK_LEN;
        let mut mldsa87_sig = [0u8; ML_DSA_87_SIG_LEN];
        mldsa87_sig.copy_from_slice(&bundle[cur..cur + ML_DSA_87_SIG_LEN]);
        cur += ML_DSA_87_SIG_LEN;
        let mut ed25519_sig = [0u8; ED25519_SIG_LEN];
        ed25519_sig.copy_from_slice(&bundle[cur..cur + ED25519_SIG_LEN]);

        Ok(Self {
            grant,
            signer_pk: QecpPublicKey87 {
                mldsa87_pk,
                ed25519_pk,
            },
            proof: QecpProof87 {
                mldsa87_sig,
                ed25519_sig,
            },
        })
    }

    /// Zero-heap cryptographic verification producing a verified `CharacterConsentClaim` for
    /// `audit_story_bible_zero_heap`. Both `Ed25519` and `ML-DSA-87` are verified independently so
    /// single-algorithm forgery or downgrade fails closed (`MissingOrSingleAlgoQecpVoiceConsent`).
    pub fn verify_to_consent_claim_zero_heap(
        &self,
        now_unix: u64,
        required_scope_flags: u32,
        pinned_pk_fingerprint: Option<&[u8; 32]>,
    ) -> CharacterConsentClaim {
        let mut msg = [0u8; 64];
        self.grant.encode_canonical64(&mut msg);

        let anchor_ok = match pinned_pk_fingerprint {
            Some(expected_fp) => {
                use subtle::ConstantTimeEq;
                let actual_fp = self.signer_pk.fingerprint32();
                bool::from(actual_fp.ct_eq(expected_fp))
            }
            None => true,
        };

        let ed_weak = ed25519_dalek::VerifyingKey::from_bytes(&self.signer_pk.ed25519_pk)
            .map(|vk| vk.is_weak())
            .unwrap_or(true);

        let ed_ok = anchor_ok
            && !ed_weak
            && verify_with_context(
                &self.signer_pk.ed25519_pk,
                &msg,
                VOICE_CONSENT_DOMAIN_CTX,
                &self.proof.ed25519_sig,
            )
            .is_ok();

        let pq_ok = anchor_ok
            && mldsa87::verify(
                &self.signer_pk.mldsa87_pk,
                &msg,
                VOICE_CONSENT_DOMAIN_CTX,
                &self.proof.mldsa87_sig,
            )
            .is_ok();

        let expired = self.grant.expires_at_unix > 0 && now_unix > self.grant.expires_at_unix;
        let scope_missing = (self.grant.scope_flags & required_scope_flags) != required_scope_flags;

        CharacterConsentClaim {
            character_did_hash: self.grant.character_did_hash,
            consent_scope_project_did_hash: self.grant.project_did_hash,
            depicts_living_natural_person: self.grant.depicts_living_natural_person,
            typed_as_owl_thing_or_artifact: self.grant.typed_as_owl_thing_or_artifact,
            qecp_ed25519_verified: ed_ok,
            qecp_ml_dsa_87_verified: pq_ok,
            consent_revoked: self.grant.revoked || expired || scope_missing,
            _pad: [0; 3],
        }
    }
}
