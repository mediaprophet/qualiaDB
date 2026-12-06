//! RFC 9180 PQ-HPKE KeySchedule, streaming ContextS/ContextR, and Base/Auth operations.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use sha3::{Digest, Sha3_256};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::kdf_aead::{aead_open, aead_seal, labeled_expand, labeled_extract, suite_id};
use super::types::{
    HpkeAead, HpkeKdf, HpkeKem, HpkeMode, HpkePublicKey, HpkeSecretInner, HpkeSecretKey,
};
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::hybrid_kem::{
    reject_all_zero_secret, reject_weak_x25519_point, xwing_decapsulate, xwing_encapsulate,
    XWingCiphertext, XWingPublicKey,
};
use crate::crypto::network::kem::{
    self, MlKemCiphertext, MlKemPublicKey, MlKemVariant,
};
use crate::crypto::network::x25519::X25519Secret;

const AUTH_COMBINER_DOMAIN: &[u8] = b"qualia:hpke-pq:auth-combiner:v1";

/// RFC 9180 §5.2 stateful HPKE encryption context (zeroized on drop).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct HpkeContext {
    #[zeroize(skip)]
    kdf: HpkeKdf,
    #[zeroize(skip)]
    aead: HpkeAead,
    #[zeroize(skip)]
    suite_id: [u8; 10],
    key: [u8; 32],
    base_nonce: [u8; 12],
    exporter_secret: Vec<u8>,
    seq: u64,
}

impl fmt::Debug for HpkeContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HpkeContext")
            .field("kdf", &self.kdf)
            .field("aead", &self.aead)
            .field("seq", &self.seq)
            .field("keys", &"[REDACTED]")
            .finish()
    }
}

impl HpkeContext {
    fn key_schedule(
        mode: HpkeMode,
        kem: HpkeKem,
        kdf: HpkeKdf,
        aead: HpkeAead,
        shared_secret: &[u8; 32],
        info: &[u8],
    ) -> Result<Self, CryptoError> {
        let sid = suite_id(kem, kdf, aead);
        let psk_id_hash = labeled_extract(kdf, &sid, b"", b"psk_id_hash", b"");
        let info_hash = labeled_extract(kdf, &sid, b"", b"info_hash", info);

        let mut ks_context = Vec::with_capacity(1 + psk_id_hash.len() + info_hash.len());
        ks_context.push(mode as u8);
        ks_context.extend_from_slice(&psk_id_hash);
        ks_context.extend_from_slice(&info_hash);

        let secret = labeled_extract(kdf, &sid, shared_secret, b"secret", b"");
        let key_vec = labeled_expand(kdf, &sid, &secret, b"key", &ks_context, aead.n_k())?;
        let nonce_vec =
            labeled_expand(kdf, &sid, &secret, b"base_nonce", &ks_context, aead.n_n())?;
        let exporter = labeled_expand(kdf, &sid, &secret, b"exp", &ks_context, kdf.n_h())?;

        let mut key = [0u8; 32];
        key.copy_from_slice(&key_vec);
        let mut base_nonce = [0u8; 12];
        base_nonce.copy_from_slice(&nonce_vec);

        Ok(Self {
            kdf,
            aead,
            suite_id: sid,
            key,
            base_nonce,
            exporter_secret: exporter.to_vec(),
            seq: 0,
        })
    }

    fn compute_nonce(&self) -> [u8; 12] {
        let mut nonce = self.base_nonce;
        let seq_be = self.seq.to_be_bytes();
        // RFC 9180 §5.2: XOR I2OSP(seq, Nn) (12-byte big-endian) with base_nonce.
        for i in 0..8 {
            nonce[4 + i] ^= seq_be[i];
        }
        nonce
    }

    /// RFC 9180 `ContextS.Seal(aad, pt)`. Advances `seq` only on success.
    pub fn seal(&mut self, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let next_seq = self.seq.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        let nonce = self.compute_nonce();
        let ct = aead_seal(self.aead, &self.key, &nonce, aad, plaintext)?;
        self.seq = next_seq;
        Ok(ct)
    }

    /// RFC 9180 `ContextR.Open(aad, ct)`. Per RFC 9180 §5.2, does NOT advance `seq` on failed open.
    pub fn open(&mut self, aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let next_seq = self.seq.checked_add(1).ok_or(CryptoError::BudgetExhausted)?;
        let nonce = self.compute_nonce();
        let pt = aead_open(self.aead, &self.key, &nonce, aad, ciphertext)?;
        self.seq = next_seq;
        Ok(pt)
    }

    /// RFC 9180 `Context.Export(exporter_context, L)`.
    pub fn export(&self, exporter_context: &[u8], len: usize) -> Result<Vec<u8>, CryptoError> {
        let out = labeled_expand(
            self.kdf,
            &self.suite_id,
            &self.exporter_secret,
            b"sec",
            exporter_context,
            len,
        )?;
        Ok(out.to_vec())
    }
}

fn kem_encap(kem: HpkeKem, pk_r: &HpkePublicKey) -> Result<(Vec<u8>, Zeroizing<[u8; 32]>), CryptoError> {
    if pk_r.kem != kem {
        return Err(CryptoError::Malformed);
    }
    match kem {
        HpkeKem::XWing => {
            let pk = XWingPublicKey::from_bytes(&pk_r.pk_bytes)?;
            let (ct, ss) = xwing_encapsulate(&pk)?;
            Ok((ct.as_bytes().to_vec(), Zeroizing::new(*ss.as_bytes())))
        }
        HpkeKem::MlKem768 => {
            let pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem768, &pk_r.pk_bytes)?;
            let (ss, ct) = kem::encapsulate_for(&pk)?;
            Ok((ct.as_bytes().to_vec(), Zeroizing::new(*ss.as_bytes())))
        }
        HpkeKem::MlKem1024 => {
            let pk = MlKemPublicKey::from_slice(MlKemVariant::MlKem1024, &pk_r.pk_bytes)?;
            let (ss, ct) = kem::encapsulate_for(&pk)?;
            Ok((ct.as_bytes().to_vec(), Zeroizing::new(*ss.as_bytes())))
        }
    }
}

fn kem_decap(
    kem: HpkeKem,
    sk_r: &HpkeSecretKey,
    enc: &[u8],
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    if sk_r.kem() != kem {
        return Err(CryptoError::Malformed);
    }
    match (&sk_r.inner, kem) {
        (HpkeSecretInner::XWing(sk), HpkeKem::XWing) => {
            let ct = XWingCiphertext::from_bytes(enc)?;
            let ss = xwing_decapsulate(sk, &ct)?;
            Ok(Zeroizing::new(*ss.as_bytes()))
        }
        (HpkeSecretInner::MlKem768(sk), HpkeKem::MlKem768) => {
            let ct = MlKemCiphertext::from_slice(MlKemVariant::MlKem768, enc)?;
            let raw = match ct {
                MlKemCiphertext::MlKem768(c) => sk.decapsulate(&c)?,
                _ => return Err(CryptoError::Malformed),
            };
            Ok(Zeroizing::new(raw))
        }
        (HpkeSecretInner::MlKem1024(sk), HpkeKem::MlKem1024) => {
            let ct = MlKemCiphertext::from_slice(MlKemVariant::MlKem1024, enc)?;
            let raw = match ct {
                MlKemCiphertext::MlKem1024(c) => sk.decapsulate(&c)?,
                _ => return Err(CryptoError::Malformed),
            };
            Ok(Zeroizing::new(raw))
        }
        _ => Err(CryptoError::Malformed),
    }
}

fn combine_auth_secret(
    kem: HpkeKem,
    kem_ss: &[u8; 32],
    auth_dh_ss: &[u8; 32],
    pk_s_bytes: &[u8],
    pk_r_bytes: &[u8],
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    reject_all_zero_secret(auth_dh_ss)?;
    let mut h = Sha3_256::new();
    h.update(AUTH_COMBINER_DOMAIN);
    h.update(kem.kem_id().to_be_bytes());
    h.update(kem_ss);
    h.update(auth_dh_ss);
    h.update((pk_s_bytes.len() as u32).to_be_bytes());
    h.update(pk_s_bytes);
    h.update((pk_r_bytes.len() as u32).to_be_bytes());
    h.update(pk_r_bytes);
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(&h.finalize());
    reject_all_zero_secret(&out)?;
    Ok(out)
}

/// RFC 9180 Base mode `SetupBaseS`.
pub fn setup_sender(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    pk_r: &HpkePublicKey,
    info: &[u8],
) -> Result<(Vec<u8>, HpkeContext), CryptoError> {
    let (enc, ss) = kem_encap(kem, pk_r)?;
    let ctx = HpkeContext::key_schedule(HpkeMode::Base, kem, kdf, aead, &ss, info)?;
    Ok((enc, ctx))
}

/// RFC 9180 Base mode `SetupBaseR`.
pub fn setup_receiver(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    sk_r: &HpkeSecretKey,
    enc: &[u8],
    info: &[u8],
) -> Result<HpkeContext, CryptoError> {
    let ss = kem_decap(kem, sk_r, enc)?;
    HpkeContext::key_schedule(HpkeMode::Base, kem, kdf, aead, &ss, info)
}

/// RFC 9180 Auth mode `SetupAuthS` binding sender secret `sk_s` to recipient `pk_r`.
pub fn setup_sender_auth(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    pk_r: &HpkePublicKey,
    sk_s: &HpkeSecretKey,
    info: &[u8],
) -> Result<(Vec<u8>, HpkeContext), CryptoError> {
    if sk_s.kem() != kem || pk_r.kem != kem {
        return Err(CryptoError::Malformed);
    }
    let auth_sk_s = sk_s.auth_dh_sk.ok_or(CryptoError::Unsupported)?;
    let auth_pk_r = pk_r.auth_dh_pk.ok_or(CryptoError::Unsupported)?;
    reject_weak_x25519_point(&auth_pk_r)?;

    let (enc, kem_ss) = kem_encap(kem, pk_r)?;
    let auth_dh_ss = Zeroizing::new(X25519Secret::from_bytes(auth_sk_s).diffie_hellman(&auth_pk_r)?);
    let combined = combine_auth_secret(kem, &kem_ss, &auth_dh_ss, &sk_s.pk_bytes, &pk_r.pk_bytes)?;
    let ctx = HpkeContext::key_schedule(HpkeMode::Auth, kem, kdf, aead, &combined, info)?;
    Ok((enc, ctx))
}

/// RFC 9180 Auth mode `SetupAuthR` authenticating sender `pk_s` against recipient `sk_r`.
pub fn setup_receiver_auth(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    sk_r: &HpkeSecretKey,
    pk_s: &HpkePublicKey,
    enc: &[u8],
    info: &[u8],
) -> Result<HpkeContext, CryptoError> {
    if sk_r.kem() != kem || pk_s.kem != kem {
        return Err(CryptoError::Malformed);
    }
    let auth_sk_r = sk_r.auth_dh_sk.ok_or(CryptoError::Unsupported)?;
    let auth_pk_s = pk_s.auth_dh_pk.ok_or(CryptoError::Unsupported)?;
    reject_weak_x25519_point(&auth_pk_s)?;

    let kem_ss = kem_decap(kem, sk_r, enc)?;
    let auth_dh_ss = Zeroizing::new(X25519Secret::from_bytes(auth_sk_r).diffie_hellman(&auth_pk_s)?);
    let combined = combine_auth_secret(kem, &kem_ss, &auth_dh_ss, &pk_s.pk_bytes, &sk_r.pk_bytes)?;
    HpkeContext::key_schedule(HpkeMode::Auth, kem, kdf, aead, &combined, info)
}

/// Single-shot RFC 9180 Base mode `SealBase`.
pub fn seal(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    pk_r: &HpkePublicKey,
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let (enc, mut ctx) = setup_sender(kem, kdf, aead, pk_r, info)?;
    let ct = ctx.seal(aad, plaintext)?;
    Ok((enc, ct))
}

/// Single-shot RFC 9180 Base mode `OpenBase`.
#[allow(clippy::too_many_arguments)]
pub fn open(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    sk_r: &HpkeSecretKey,
    enc: &[u8],
    info: &[u8],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut ctx = setup_receiver(kem, kdf, aead, sk_r, enc, info)?;
    ctx.open(aad, ciphertext)
}

/// Single-shot RFC 9180 Auth mode `SealAuth`.
#[allow(clippy::too_many_arguments)]
pub fn seal_auth(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    pk_r: &HpkePublicKey,
    sk_s: &HpkeSecretKey,
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let (enc, mut ctx) = setup_sender_auth(kem, kdf, aead, pk_r, sk_s, info)?;
    let ct = ctx.seal(aad, plaintext)?;
    Ok((enc, ct))
}

/// Single-shot RFC 9180 Auth mode `OpenAuth`.
#[allow(clippy::too_many_arguments)]
pub fn open_auth(
    kem: HpkeKem,
    kdf: HpkeKdf,
    aead: HpkeAead,
    sk_r: &HpkeSecretKey,
    pk_s: &HpkePublicKey,
    enc: &[u8],
    info: &[u8],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut ctx = setup_receiver_auth(kem, kdf, aead, sk_r, pk_s, enc, info)?;
    ctx.open(aad, ciphertext)
}

/// Convenience helper deriving an HPKE keypair from a 32-byte seed.
pub fn keygen_from_seed(
    kem: HpkeKem,
    seed: &[u8; 32],
) -> Result<(HpkeSecretKey, HpkePublicKey), CryptoError> {
    kem.derive_keypair_from_seed(seed)
}
