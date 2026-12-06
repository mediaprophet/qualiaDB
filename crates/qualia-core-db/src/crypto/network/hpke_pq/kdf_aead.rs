//! RFC 9180 §4 & §5.1 LabeledExtract, LabeledExpand, and AEAD primitives
//! (`HKDF-SHA256`, `HKDF-SHA384`, `AES-256-GCM`, `ChaCha20Poly1305`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use aead::{AeadInOut, KeyInit};
use aes_gcm::{Aes256Gcm, Key as AesKey, Nonce as AesNonce, Tag as AesTag};
use chacha20poly1305::{ChaCha20Poly1305, Key as ChaKey, Nonce as ChaNonce, Tag as ChaTag};
use hkdf::Hkdf;
use sha2::{Sha256, Sha384};
use zeroize::Zeroizing;

use super::types::{HpkeAead, HpkeKdf, HpkeKem};
use crate::crypto::network::errors::CryptoError;

const HPKE_VERSION_LABEL: &[u8] = b"HPKE-v1";

/// RFC 9180 `suite_id = "HPKE" || I2OSP(kem_id, 2) || I2OSP(kdf_id, 2) || I2OSP(aead_id, 2)`.
pub(crate) fn suite_id(kem: HpkeKem, kdf: HpkeKdf, aead: HpkeAead) -> [u8; 10] {
    let mut id = [0u8; 10];
    id[0..4].copy_from_slice(b"HPKE");
    id[4..6].copy_from_slice(&kem.kem_id().to_be_bytes());
    id[6..8].copy_from_slice(&kdf.kdf_id().to_be_bytes());
    id[8..10].copy_from_slice(&aead.aead_id().to_be_bytes());
    id
}

/// RFC 9180 §4 `LabeledExtract(salt, label, ikm)`.
pub(crate) fn labeled_extract(
    kdf: HpkeKdf,
    suite_id: &[u8; 10],
    salt: &[u8],
    label: &[u8],
    ikm: &[u8],
) -> Zeroizing<Vec<u8>> {
    let mut labeled_ikm =
        Zeroizing::new(Vec::with_capacity(HPKE_VERSION_LABEL.len() + 10 + label.len() + ikm.len()));
    labeled_ikm.extend_from_slice(HPKE_VERSION_LABEL);
    labeled_ikm.extend_from_slice(suite_id);
    labeled_ikm.extend_from_slice(label);
    labeled_ikm.extend_from_slice(ikm);

    let effective_salt = if salt.is_empty() { None } else { Some(salt) };
    match kdf {
        HpkeKdf::HkdfSha256 => {
            let (prk, _) = Hkdf::<Sha256>::extract(effective_salt, &labeled_ikm);
            Zeroizing::new(prk.to_vec())
        }
        HpkeKdf::HkdfSha384 => {
            let (prk, _) = Hkdf::<Sha384>::extract(effective_salt, &labeled_ikm);
            Zeroizing::new(prk.to_vec())
        }
    }
}

/// RFC 9180 §4 `LabeledExpand(prk, label, info, L)`.
pub(crate) fn labeled_expand(
    kdf: HpkeKdf,
    suite_id: &[u8; 10],
    prk: &[u8],
    label: &[u8],
    info: &[u8],
    len: usize,
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    let len_u16: u16 = len.try_into().map_err(|_| CryptoError::Range)?;
    let mut labeled_info =
        Vec::with_capacity(2 + HPKE_VERSION_LABEL.len() + 10 + label.len() + info.len());
    labeled_info.extend_from_slice(&len_u16.to_be_bytes());
    labeled_info.extend_from_slice(HPKE_VERSION_LABEL);
    labeled_info.extend_from_slice(suite_id);
    labeled_info.extend_from_slice(label);
    labeled_info.extend_from_slice(info);

    let mut out = Zeroizing::new(vec![0u8; len]);
    match kdf {
        HpkeKdf::HkdfSha256 => {
            let hk = Hkdf::<Sha256>::from_prk(prk).map_err(|_| CryptoError::CryptoFailure)?;
            hk.expand(&labeled_info, &mut out)
                .map_err(|_| CryptoError::CryptoFailure)?;
        }
        HpkeKdf::HkdfSha384 => {
            let hk = Hkdf::<Sha384>::from_prk(prk).map_err(|_| CryptoError::CryptoFailure)?;
            hk.expand(&labeled_info, &mut out)
                .map_err(|_| CryptoError::CryptoFailure)?;
        }
    }
    Ok(out)
}

/// AEAD seal (`ct || tag`) for RFC 9180 `AES-256-GCM` or `ChaCha20Poly1305`.
pub(crate) fn aead_seal(
    aead: HpkeAead,
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut out = Vec::with_capacity(plaintext.len() + 16);
    out.extend_from_slice(plaintext);
    match aead {
        HpkeAead::Aes256Gcm => {
            let cipher = Aes256Gcm::new(
                &AesKey::<Aes256Gcm>::try_from(key.as_slice())
                    .map_err(|_| CryptoError::CryptoFailure)?,
            );
            let tag = cipher
                .encrypt_inout_detached(
                    &AesNonce::try_from(nonce.as_slice())
                        .map_err(|_| CryptoError::CryptoFailure)?,
                    aad,
                    out.as_mut_slice().into(),
                )
                .map_err(|_| CryptoError::CryptoFailure)?;
            out.extend_from_slice(tag.as_slice());
        }
        HpkeAead::ChaCha20Poly1305 => {
            let cipher = ChaCha20Poly1305::new(
                &ChaKey::try_from(key.as_slice()).map_err(|_| CryptoError::CryptoFailure)?,
            );
            let tag = cipher
                .encrypt_inout_detached(
                    &ChaNonce::try_from(nonce.as_slice())
                        .map_err(|_| CryptoError::CryptoFailure)?,
                    aad,
                    out.as_mut_slice().into(),
                )
                .map_err(|_| CryptoError::CryptoFailure)?;
            out.extend_from_slice(tag.as_slice());
        }
    }
    Ok(out)
}

/// AEAD open (`ct || tag`) failing closed on truncation or authentication mismatch.
pub(crate) fn aead_open(
    aead: HpkeAead,
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if ciphertext.len() < 16 {
        return Err(CryptoError::Truncated);
    }
    let split = ciphertext.len() - 16;
    let mut buf = ciphertext[..split].to_vec();
    let tag_bytes = &ciphertext[split..];
    match aead {
        HpkeAead::Aes256Gcm => {
            let cipher = Aes256Gcm::new(
                &AesKey::<Aes256Gcm>::try_from(key.as_slice())
                    .map_err(|_| CryptoError::CryptoFailure)?,
            );
            let tag = AesTag::try_from(tag_bytes).map_err(|_| CryptoError::CryptoFailure)?;
            cipher
                .decrypt_inout_detached(
                    &AesNonce::try_from(nonce.as_slice())
                        .map_err(|_| CryptoError::CryptoFailure)?,
                    aad,
                    buf.as_mut_slice().into(),
                    &tag,
                )
                .map_err(|_| CryptoError::CryptoFailure)?;
        }
        HpkeAead::ChaCha20Poly1305 => {
            let cipher = ChaCha20Poly1305::new(
                &ChaKey::try_from(key.as_slice()).map_err(|_| CryptoError::CryptoFailure)?,
            );
            let tag = ChaTag::try_from(tag_bytes).map_err(|_| CryptoError::CryptoFailure)?;
            cipher
                .decrypt_inout_detached(
                    &ChaNonce::try_from(nonce.as_slice())
                        .map_err(|_| CryptoError::CryptoFailure)?,
                    aad,
                    buf.as_mut_slice().into(),
                    &tag,
                )
                .map_err(|_| CryptoError::CryptoFailure)?;
        }
    }
    Ok(buf)
}
