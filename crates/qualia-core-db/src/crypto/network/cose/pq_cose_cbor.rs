//! Strict deterministic CBOR codec (RFC 8949 §4.2.1) and `PqCoseHpkeEnvelope`
//! extracted from `pq_cose.rs` to keep every file `< 500` lines (`AGENTS.md` §0-B).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::pq_cose::PqCoseAlg;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hpke_pq::{
    open as hpke_open, seal as hpke_seal, HpkeAead, HpkeKdf, HpkePublicKey, HpkeSecretKey,
};

pub(super) const COSE_SIGN1_TAG: u8 = 18;
const COSE_ENCRYPT0_TAG: u8 = 16;
const MAX_CBOR_ITEM_BYTES: usize = 256 * 1024;
const COSE_CTX_SIGNATURE1: &str = "Signature1";
const COSE_CTX_HPKE: &[u8] = b"qualia:cose-hpke:v1";

pub(super) fn cbor_put_head(out: &mut Vec<u8>, major: u8, val: u64) {
    let m = major << 5;
    if val < 24 {
        out.push(m | (val as u8));
    } else if val <= u8::MAX as u64 {
        out.push(m | 24);
        out.push(val as u8);
    } else if val <= u16::MAX as u64 {
        out.push(m | 25);
        out.extend_from_slice(&(val as u16).to_be_bytes());
    } else if val <= u32::MAX as u64 {
        out.push(m | 26);
        out.extend_from_slice(&(val as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend_from_slice(&val.to_be_bytes());
    }
}

pub(super) fn cbor_put_i64(out: &mut Vec<u8>, v: i64) {
    if v >= 0 {
        cbor_put_head(out, 0, v as u64);
    } else {
        cbor_put_head(out, 1, (-1 - v) as u64);
    }
}

pub(super) fn cbor_put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    cbor_put_head(out, 2, b.len() as u64);
    out.extend_from_slice(b);
}

pub(super) fn cbor_put_text(out: &mut Vec<u8>, s: &str) {
    cbor_put_head(out, 3, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

pub(super) struct StrictReader<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> StrictReader<'a> {
    pub(super) fn new(src: &'a [u8]) -> Self {
        Self { src, pos: 0 }
    }

    fn read_head(&mut self) -> Result<(u8, u64), CryptoError> {
        let first = *self.src.get(self.pos).ok_or(CryptoError::Truncated)?;
        self.pos += 1;
        let major = first >> 5;
        let info = first & 0x1F;
        let val = match info {
            0..=23 => info as u64,
            24 => {
                let b = *self.src.get(self.pos).ok_or(CryptoError::Truncated)?;
                self.pos += 1;
                if b < 24 {
                    return Err(CryptoError::Malformed);
                }
                b as u64
            }
            25 => {
                let slice = self.src.get(self.pos..self.pos + 2).ok_or(CryptoError::Truncated)?;
                self.pos += 2;
                let v = u16::from_be_bytes(slice.try_into().unwrap());
                if v <= u8::MAX as u16 {
                    return Err(CryptoError::Malformed);
                }
                v as u64
            }
            26 => {
                let slice = self.src.get(self.pos..self.pos + 4).ok_or(CryptoError::Truncated)?;
                self.pos += 4;
                let v = u32::from_be_bytes(slice.try_into().unwrap());
                if v <= u16::MAX as u32 {
                    return Err(CryptoError::Malformed);
                }
                v as u64
            }
            27 => {
                let slice = self.src.get(self.pos..self.pos + 8).ok_or(CryptoError::Truncated)?;
                self.pos += 8;
                let v = u64::from_be_bytes(slice.try_into().unwrap());
                if v <= u32::MAX as u64 {
                    return Err(CryptoError::Malformed);
                }
                v
            }
            _ => return Err(CryptoError::Malformed),
        };
        Ok((major, val))
    }

    pub(super) fn expect_tag(&mut self, expected: u64) -> Result<(), CryptoError> {
        let (major, val) = self.read_head()?;
        if major != 6 || val != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(())
    }

    pub(super) fn expect_array(&mut self, expected: u64) -> Result<(), CryptoError> {
        let (major, val) = self.read_head()?;
        if major != 4 || val != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(())
    }

    pub(super) fn expect_map(&mut self, expected: u64) -> Result<(), CryptoError> {
        let (major, val) = self.read_head()?;
        if major != 5 || val != expected {
            return Err(CryptoError::Malformed);
        }
        Ok(())
    }

    pub(super) fn read_i64(&mut self) -> Result<i64, CryptoError> {
        let (major, val) = self.read_head()?;
        match major {
            0 => i64::try_from(val).map_err(|_| CryptoError::Malformed),
            1 => {
                let v = i64::try_from(val).map_err(|_| CryptoError::Malformed)?;
                (-1i64).checked_sub(v).ok_or(CryptoError::Malformed)
            }
            _ => Err(CryptoError::Malformed),
        }
    }

    pub(super) fn read_bytes(&mut self) -> Result<&'a [u8], CryptoError> {
        let (major, len_u64) = self.read_head()?;
        if major != 2 || len_u64 > MAX_CBOR_ITEM_BYTES as u64 {
            return Err(CryptoError::Malformed);
        }
        let len = len_u64 as usize;
        let end = self.pos.checked_add(len).ok_or(CryptoError::Malformed)?;
        let out = self.src.get(self.pos..end).ok_or(CryptoError::Truncated)?;
        self.pos = end;
        Ok(out)
    }

    pub(super) fn finish(self) -> Result<(), CryptoError> {
        if self.pos != self.src.len() {
            return Err(CryptoError::Malformed);
        }
        Ok(())
    }
}

pub(super) fn encode_protected_alg(alg: PqCoseAlg) -> Vec<u8> {
    let mut out = Vec::with_capacity(8);
    cbor_put_head(&mut out, 5, 1);
    cbor_put_i64(&mut out, 1);
    cbor_put_i64(&mut out, alg.cose_alg_id());
    out
}

pub(super) fn decode_protected_alg(protected: &[u8]) -> Result<PqCoseAlg, CryptoError> {
    let mut r = StrictReader::new(protected);
    r.expect_map(1)?;
    let key = r.read_i64()?;
    if key != 1 {
        return Err(CryptoError::Malformed);
    }
    let alg_id = r.read_i64()?;
    r.finish()?;
    PqCoseAlg::from_cose_alg_id(alg_id)
}

pub(super) fn encode_sig_structure(protected: &[u8], external_aad: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + protected.len() + external_aad.len() + payload.len());
    cbor_put_head(&mut out, 4, 4);
    cbor_put_text(&mut out, COSE_CTX_SIGNATURE1);
    cbor_put_bytes(&mut out, protected);
    cbor_put_bytes(&mut out, external_aad);
    cbor_put_bytes(&mut out, payload);
    out
}

/// Post-Quantum `COSE-HPKE` single-recipient encrypted envelope (`X-Wing`, `ML-KEM-768`, `ML-KEM-1024`).
pub struct PqCoseHpkeEnvelope;

impl PqCoseHpkeEnvelope {
    /// Derives a deterministic HPKE recipient keypair for a `CoseHpke*` algorithm.
    pub fn keygen_from_seed(
        alg: PqCoseAlg,
        seed: &[u8; 32],
    ) -> Result<(HpkeSecretKey, HpkePublicKey), CryptoError> {
        let kem = alg.hpke_kem()?;
        kem.derive_keypair_from_seed(seed)
    }

    /// Seals `plaintext` with `external_aad` under `alg` into a tagged CBOR `COSE-HPKE` envelope.
    pub fn seal(
        alg: PqCoseAlg,
        pk_r: &HpkePublicKey,
        plaintext: &[u8],
        external_aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let kem = alg.hpke_kem()?;
        let protected = encode_protected_alg(alg);
        let mut hpke_aad = Vec::with_capacity(protected.len() + external_aad.len() + 4);
        hpke_aad.extend_from_slice(&(protected.len() as u32).to_be_bytes());
        hpke_aad.extend_from_slice(&protected);
        hpke_aad.extend_from_slice(external_aad);

        let (enc, ct) = hpke_seal(
            kem,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            pk_r,
            COSE_CTX_HPKE,
            &hpke_aad,
            plaintext,
        )?;

        let mut env = Vec::with_capacity(16 + protected.len() + enc.len() + ct.len());
        cbor_put_head(&mut env, 6, COSE_ENCRYPT0_TAG as u64);
        cbor_put_head(&mut env, 4, 3);
        cbor_put_bytes(&mut env, &protected);
        cbor_put_bytes(&mut env, &enc);
        cbor_put_bytes(&mut env, &ct);
        Ok(env)
    }

    /// Parses and decrypts a `COSE-HPKE` envelope fail-closed.
    pub fn open(
        envelope: &[u8],
        sk_r: &HpkeSecretKey,
        external_aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let mut r = StrictReader::new(envelope);
        r.expect_tag(COSE_ENCRYPT0_TAG as u64)?;
        r.expect_array(3)?;
        let protected = r.read_bytes()?;
        let enc = r.read_bytes()?;
        let ct = r.read_bytes()?;
        r.finish()?;

        let alg = decode_protected_alg(protected)?;
        let kem = alg.hpke_kem()?;
        let mut hpke_aad = Vec::with_capacity(protected.len() + external_aad.len() + 4);
        hpke_aad.extend_from_slice(&(protected.len() as u32).to_be_bytes());
        hpke_aad.extend_from_slice(&protected);
        hpke_aad.extend_from_slice(external_aad);

        hpke_open(
            kem,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            sk_r,
            enc,
            COSE_CTX_HPKE,
            &hpke_aad,
            ct,
        )
    }
}
