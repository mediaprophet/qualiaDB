//! PQ-HPKE (`X-Wing` / `ML-KEM-1024 + ChaCha20Poly1305`) Offline Child Safeguarding Capsule Sealer.
//!
//! Seals and unseals offline child safeguarding payloads bound to
//! `(epoch_id, anvil_np64_device_uuid)` AAD inside `<= 4096`-byte washproof ISO 15693 / NTAG
//! NFC garment-button framing, failing closed on oversized payloads, wrong epoch AAD,
//! wrong `Anvil NP64` device UUID, or 1-bit ciphertext tampering.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::{ct_eq_32, push_len_str, AnchorBindingError};
use crate::crypto::network::hpke_pq::{
    self, HpkeAead, HpkeKdf, HpkeKem, HpkePublicKey, HpkeSecretKey,
};

/// Maximum NFC garment-button framing capacity (4096-byte ISO 15693 / NTAG minimum).
pub const NFC_BUTTON_MAX_BYTES: usize = 4096;
/// Canonical child emergency capsule minimum size target.
pub const NFC_CAPSULE_MIN_BYTES: usize = 1800;
/// Canonical child emergency capsule target upper size.
pub const NFC_CAPSULE_MAX_BYTES: usize = 2400;
/// 8-byte wire magic header for NFC PQ-HPKE child capsules (`Q42NFC01`).
pub const NFC_FRAME_MAGIC: [u8; 8] = *b"Q42NFC01";

const NFC_FRAME_HEADER_LEN: usize = 8 + 2 + 32 + 2 + 2; // magic + kem_id + epoch_digest + enc_len + ct_len
const CAPSULE_HPKE_INFO: &[u8] = b"qualia:child-emergency-capsule:v1";

/// 128-bit hardware device UUID sourced from `Anvil NodeProfile64`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnvilNp64DeviceUuid(pub [u8; 16]);

impl AnvilNp64DeviceUuid {
    /// Rejects an all-zero `Anvil NP64` device UUID fail-closed.
    pub fn validate(&self) -> Result<(), AnchorBindingError> {
        if self.0 == [0u8; 16] {
            return Err(AnchorBindingError::InvalidInput(
                "anvil_np64_device_uuid cannot be all-zero",
            ));
        }
        Ok(())
    }
}

/// Framed `<= 4096`-byte PQ-HPKE NFC child emergency capsule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedChildCapsule {
    frame_bytes: Vec<u8>,
    kem: HpkeKem,
    epoch_digest: [u8; 32],
}

impl SealedChildCapsule {
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.frame_bytes
    }

    #[inline]
    pub fn into_bytes(self) -> Vec<u8> {
        self.frame_bytes
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.frame_bytes.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.frame_bytes.is_empty()
    }

    #[inline]
    pub fn kem(&self) -> HpkeKem {
        self.kem
    }

    #[inline]
    pub fn epoch_digest(&self) -> &[u8; 32] {
        &self.epoch_digest
    }
}

/// RFC 9180 PQ-HPKE (`X-Wing` or `ML-KEM-1024` + `ChaCha20Poly1305`) child capsule sealer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpkePqChildCapsuleSealer {
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
}

impl Default for HpkePqChildCapsuleSealer {
    fn default() -> Self {
        Self::new_xwing()
    }
}

impl HpkePqChildCapsuleSealer {
    /// IETF `X-Wing` (`ML-KEM-768 + X25519`) + `HKDF-SHA256` + `ChaCha20Poly1305`.
    pub const fn new_xwing() -> Self {
        Self {
            kem: HpkeKem::XWing,
            kdf: HpkeKdf::HkdfSha256,
            aead: HpkeAead::ChaCha20Poly1305,
        }
    }

    /// CNSA 2.0 `ML-KEM-1024` + `HKDF-SHA384` + `ChaCha20Poly1305`.
    pub const fn new_cnsa2_mlkem1024() -> Self {
        Self {
            kem: HpkeKem::MlKem1024,
            kdf: HpkeKdf::HkdfSha384,
            aead: HpkeAead::ChaCha20Poly1305,
        }
    }

    #[inline]
    pub const fn kem(&self) -> HpkeKem {
        self.kem
    }

    /// Derives a deterministic short-lived epoch keypair from a non-zero 32-byte seed.
    pub fn derive_epoch_keypair(
        &self,
        seed: &[u8; 32],
    ) -> Result<(HpkeSecretKey, HpkePublicKey), AnchorBindingError> {
        if *seed == [0u8; 32] {
            return Err(AnchorBindingError::InvalidSeed);
        }
        Ok(hpke_pq::keygen_from_seed(self.kem, seed)?)
    }

    /// Generates a fresh random short-lived epoch keypair from OS entropy.
    pub fn generate_epoch_keypair(
        &self,
    ) -> Result<(HpkeSecretKey, HpkePublicKey), AnchorBindingError> {
        Ok(self.kem.generate_keypair()?)
    }

    /// Computes canonical AAD binding `(epoch_id, anvil_np64_device_uuid)`.
    pub fn build_aad(
        epoch_id: &str,
        anvil_np64_device_uuid: &AnvilNp64DeviceUuid,
    ) -> Result<Vec<u8>, AnchorBindingError> {
        if epoch_id.trim().is_empty() {
            return Err(AnchorBindingError::InvalidInput("epoch_id cannot be empty"));
        }
        anvil_np64_device_uuid.validate()?;
        let mut aad = Vec::with_capacity(48 + epoch_id.len());
        aad.extend_from_slice(b"QUALIA-NFC-CHILD-AAD-V1\0");
        push_len_str(&mut aad, epoch_id);
        aad.extend_from_slice(&anvil_np64_device_uuid.0);
        Ok(aad)
    }

    /// Maximum plaintext bytes that fit inside the `4096`-byte NFC garment-button frame.
    pub const fn max_plaintext_bytes(&self) -> usize {
        NFC_BUTTON_MAX_BYTES - NFC_FRAME_HEADER_LEN - self.kem.n_enc() - self.aead.n_t()
    }

    /// Seals an offline child safeguarding payload into a `<= 4096`-byte NFC frame bound to
    /// `(epoch_id, anvil_np64_device_uuid)` AAD.
    pub fn seal_capsule(
        &self,
        recipient_pk: &HpkePublicKey,
        epoch_id: &str,
        anvil_np64_device_uuid: &AnvilNp64DeviceUuid,
        plaintext: &[u8],
    ) -> Result<SealedChildCapsule, AnchorBindingError> {
        if recipient_pk.kem() != self.kem {
            return Err(AnchorBindingError::InvalidInput(
                "recipient HPKE public key KEM mismatch",
            ));
        }
        if plaintext.is_empty() {
            return Err(AnchorBindingError::InvalidInput(
                "child safeguarding payload cannot be empty",
            ));
        }
        let aad = Self::build_aad(epoch_id, anvil_np64_device_uuid)?;
        let projected_size = NFC_FRAME_HEADER_LEN
            .checked_add(self.kem.n_enc())
            .and_then(|n| n.checked_add(plaintext.len()))
            .and_then(|n| n.checked_add(self.aead.n_t()))
            .ok_or(AnchorBindingError::PayloadTooLarge {
                size: usize::MAX,
                max: NFC_BUTTON_MAX_BYTES,
            })?;
        if projected_size > NFC_BUTTON_MAX_BYTES {
            return Err(AnchorBindingError::PayloadTooLarge {
                size: projected_size,
                max: NFC_BUTTON_MAX_BYTES,
            });
        }

        let (enc, ct) = hpke_pq::seal(
            self.kem,
            self.kdf,
            self.aead,
            recipient_pk,
            CAPSULE_HPKE_INFO,
            &aad,
            plaintext,
        )?;

        let total_len = NFC_FRAME_HEADER_LEN + enc.len() + ct.len();
        if total_len > NFC_BUTTON_MAX_BYTES {
            return Err(AnchorBindingError::PayloadTooLarge {
                size: total_len,
                max: NFC_BUTTON_MAX_BYTES,
            });
        }

        let epoch_digest = compute_epoch_digest(epoch_id);
        let mut frame = Vec::with_capacity(total_len);
        frame.extend_from_slice(&NFC_FRAME_MAGIC);
        frame.extend_from_slice(&self.kem.kem_id().to_be_bytes());
        frame.extend_from_slice(&epoch_digest);
        frame.extend_from_slice(&(enc.len() as u16).to_be_bytes());
        frame.extend_from_slice(&(ct.len() as u16).to_be_bytes());
        frame.extend_from_slice(&enc);
        frame.extend_from_slice(&ct);

        Ok(SealedChildCapsule {
            frame_bytes: frame,
            kem: self.kem,
            epoch_digest,
        })
    }

    /// Unseals a framed NFC child emergency capsule, failing closed on oversized frame,
    /// wrong epoch, wrong `Anvil NP64` device UUID AAD, or tampered `enc`/ciphertext.
    pub fn unseal_capsule(
        &self,
        recipient_sk: &HpkeSecretKey,
        epoch_id: &str,
        anvil_np64_device_uuid: &AnvilNp64DeviceUuid,
        sealed_frame: &[u8],
    ) -> Result<Vec<u8>, AnchorBindingError> {
        if sealed_frame.len() > NFC_BUTTON_MAX_BYTES {
            return Err(AnchorBindingError::PayloadTooLarge {
                size: sealed_frame.len(),
                max: NFC_BUTTON_MAX_BYTES,
            });
        }
        if sealed_frame.len() < NFC_FRAME_HEADER_LEN {
            return Err(AnchorBindingError::MalformedFrame("truncated capsule frame"));
        }
        if sealed_frame[0..8] != NFC_FRAME_MAGIC {
            return Err(AnchorBindingError::MalformedFrame("invalid NFC capsule magic"));
        }
        let kem_id = u16::from_be_bytes([sealed_frame[8], sealed_frame[9]]);
        let frame_kem = HpkeKem::from_kem_id(kem_id)?;
        if frame_kem != self.kem || recipient_sk.kem() != self.kem {
            return Err(AnchorBindingError::MalformedFrame(
                "HPKE KEM suite mismatch",
            ));
        }

        let aad = Self::build_aad(epoch_id, anvil_np64_device_uuid)?;
        let expected_epoch_digest = compute_epoch_digest(epoch_id);
        let actual_epoch_digest: [u8; 32] = sealed_frame[10..42].try_into().unwrap();
        if !ct_eq_32(&expected_epoch_digest, &actual_epoch_digest) {
            return Err(AnchorBindingError::EpochMismatch);
        }

        let enc_len = u16::from_be_bytes([sealed_frame[42], sealed_frame[43]]) as usize;
        let ct_len = u16::from_be_bytes([sealed_frame[44], sealed_frame[45]]) as usize;
        if enc_len != self.kem.n_enc() || ct_len < self.aead.n_t() {
            return Err(AnchorBindingError::MalformedFrame(
                "invalid encapsulated key or ciphertext length",
            ));
        }
        let expected_total = NFC_FRAME_HEADER_LEN + enc_len + ct_len;
        if sealed_frame.len() != expected_total {
            return Err(AnchorBindingError::MalformedFrame(
                "frame byte length mismatch",
            ));
        }

        let enc = &sealed_frame[NFC_FRAME_HEADER_LEN..NFC_FRAME_HEADER_LEN + enc_len];
        let ct = &sealed_frame[NFC_FRAME_HEADER_LEN + enc_len..];
        Ok(hpke_pq::open(
            self.kem,
            self.kdf,
            self.aead,
            recipient_sk,
            enc,
            CAPSULE_HPKE_INFO,
            &aad,
            ct,
        )?)
    }
}

fn compute_epoch_digest(epoch_id: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key("qualia:nfc-capsule:epoch:v1");
    h.update(epoch_id.as_bytes());
    *h.finalize().as_bytes()
}
