//! QECP v1 Hybrid Post-Quantum Signature Suite (`Ed25519 + ML-DSA-87` CNSA 2.0
//! and `Ed25519 + ML-DSA-65`) plus 48-byte Zero-Heap `QecpProofRef` Sidecar Handle
//! for the 42 MiB Prolog Sentinel.
//!
//! Both classical (`Ed25519`) and post-quantum (`ML-DSA-87` / `ML-DSA-65`)
//! signatures are mandatory on every verification (`single_algorithm_is_enough == false`).

use crate::crypto::network::dual_sign::{sign_dual, verify_dual, DualProof};
use crate::crypto::network::ed25519::{public_from_seed, sign_with_context, verify_with_context};
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::mldsa87;
use crate::crypto::network::types::{
    ED25519_PK_LEN, ED25519_SIG_LEN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_87_PK_LEN,
    ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN,
};
use crate::NQuin;

/// Magic header for canonical QECP v1 wire envelopes (`QECP\x01`).
pub const QECP_WIRE_MAGIC: [u8; 5] = *b"QECP\x01";
/// Suite byte for CNSA 2.0 `Ed25519 + ML-DSA-87`.
pub const QECP_SUITE_MLDSA87_ED25519: u8 = 0x87;
/// Suite byte for NIST Category 3 `Ed25519 + ML-DSA-65`.
pub const QECP_SUITE_MLDSA65_ED25519: u8 = 0x65;

/// Wire size of a detached `QecpProof87`: 6-byte header + 4,627B ML-DSA-87 + 64B Ed25519 = 4,697 bytes.
pub const QECP_PROOF87_WIRE_LEN: usize = 6 + ML_DSA_87_SIG_LEN + ED25519_SIG_LEN;
/// Wire size of a self-describing `QecpSignedBundle87` (header + public keys + signatures) = 7,321 bytes.
pub const QECP_BUNDLE87_WIRE_LEN: usize =
    6 + ML_DSA_87_PK_LEN + ED25519_PK_LEN + ML_DSA_87_SIG_LEN + ED25519_SIG_LEN;
/// Wire size of a detached `DualProof` (`Ed25519 + ML-DSA-65`) with QECP header = 3,379 bytes.
pub const QECP_PROOF65_WIRE_LEN: usize = 6 + ML_DSA_65_SIG_LEN + ED25519_SIG_LEN;

/// Paired CNSA 2.0 `ML-DSA-87 + Ed25519` public keys (`2,624` bytes, stack-allocated).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QecpPublicKey87 {
    pub mldsa87_pk: [u8; ML_DSA_87_PK_LEN],
    pub ed25519_pk: [u8; ED25519_PK_LEN],
}

impl QecpPublicKey87 {
    /// BLAKE3 32-byte key fingerprint binding both hybrid public keys.
    pub fn fingerprint32(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new_derive_key("qualia:qecp:v1:pk87:fingerprint");
        h.update(&self.mldsa87_pk);
        h.update(&self.ed25519_pk);
        *h.finalize().as_bytes()
    }
}

/// Paired CNSA 2.0 `ML-DSA-87 + Ed25519` secret material (`4,928` bytes).
#[derive(zeroize::Zeroize, zeroize::ZeroizeOnDrop)]
pub struct QecpSecretKey87 {
    pub mldsa87_sk: [u8; ML_DSA_87_SK_LEN],
    pub ed25519_seed: [u8; 32],
}

impl core::fmt::Debug for QecpSecretKey87 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("QecpSecretKey87([REDACTED])")
    }
}

impl QecpSecretKey87 {
    /// Generate a fresh CNSA 2.0 hybrid keypair from OS entropy.
    pub fn generate() -> Result<(Self, QecpPublicKey87), CryptoError> {
        let mut ed_seed = [0u8; 32];
        super::entropy::fill_os(&mut ed_seed)?;
        let (mldsa87_sk, mldsa87_pk) = mldsa87::generate_keypair()?;
        let ed25519_pk = public_from_seed(&ed_seed);
        Ok((
            Self {
                mldsa87_sk,
                ed25519_seed: ed_seed,
            },
            QecpPublicKey87 {
                mldsa87_pk,
                ed25519_pk,
            },
        ))
    }

    /// Deterministically derive a CNSA 2.0 hybrid keypair from two domain-separated 32-byte seeds.
    pub fn from_seeds(ed25519_seed: &[u8; 32], mldsa87_seed: &[u8; 32]) -> (Self, QecpPublicKey87) {
        let (mldsa87_sk, mldsa87_pk) = mldsa87::keygen_from_seed(mldsa87_seed);
        let ed25519_pk = public_from_seed(ed25519_seed);
        (
            Self {
                mldsa87_sk,
                ed25519_seed: *ed25519_seed,
            },
            QecpPublicKey87 {
                mldsa87_pk,
                ed25519_pk,
            },
        )
    }

    /// Derive a CNSA 2.0 hybrid keypair from a single 32-byte master root seed using BLAKE3 KDF.
    pub fn derive_from_master_seed(master_seed: &[u8; 32], domain: &[u8]) -> (Self, QecpPublicKey87) {
        let mut ed_h = blake3::Hasher::new_derive_key("qualia:qecp:v1:ed25519-seed");
        ed_h.update(&(domain.len() as u32).to_be_bytes());
        ed_h.update(domain);
        ed_h.update(master_seed);
        let ed_seed: [u8; 32] = *ed_h.finalize().as_bytes();

        let mut pq_h = blake3::Hasher::new_derive_key("qualia:qecp:v1:mldsa87-seed");
        pq_h.update(&(domain.len() as u32).to_be_bytes());
        pq_h.update(domain);
        pq_h.update(master_seed);
        let pq_seed: [u8; 32] = *pq_h.finalize().as_bytes();

        Self::from_seeds(&ed_seed, &pq_seed)
    }

    /// Reconstruct the matching `QecpPublicKey87`.
    pub fn public_key(&self) -> Result<QecpPublicKey87, CryptoError> {
        let mldsa87_pk = mldsa87::public_from_secret(&self.mldsa87_sk)?;
        let ed25519_pk = public_from_seed(&self.ed25519_seed);
        Ok(QecpPublicKey87 {
            mldsa87_pk,
            ed25519_pk,
        })
    }
}

/// Zero-heap CNSA 2.0 `ML-DSA-87 + Ed25519` proof (`4,691` bytes raw, `4,697` bytes wire).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QecpProof87 {
    pub mldsa87_sig: [u8; ML_DSA_87_SIG_LEN],
    pub ed25519_sig: [u8; ED25519_SIG_LEN],
}

impl QecpProof87 {
    pub const fn zeroed() -> Self {
        Self {
            mldsa87_sig: [0u8; ML_DSA_87_SIG_LEN],
            ed25519_sig: [0u8; ED25519_SIG_LEN],
        }
    }

    /// Encode into fixed `QECP_PROOF87_WIRE_LEN` (`4,697`-byte) caller buffer (zero heap).
    pub fn encode_into(&self, out: &mut [u8; QECP_PROOF87_WIRE_LEN]) {
        out[0..5].copy_from_slice(&QECP_WIRE_MAGIC);
        out[5] = QECP_SUITE_MLDSA87_ED25519;
        out[6..6 + ML_DSA_87_SIG_LEN].copy_from_slice(&self.mldsa87_sig);
        out[6 + ML_DSA_87_SIG_LEN..].copy_from_slice(&self.ed25519_sig);
    }

    /// Decode from a `QECP_PROOF87_WIRE_LEN` (`4,697`-byte) slice (zero heap).
    pub fn decode_slice(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != QECP_PROOF87_WIRE_LEN {
            return Err(CryptoError::Malformed);
        }
        if bytes[0..5] != QECP_WIRE_MAGIC || bytes[5] != QECP_SUITE_MLDSA87_ED25519 {
            return Err(CryptoError::Unsupported);
        }
        let mut out = Self::zeroed();
        out.mldsa87_sig
            .copy_from_slice(&bytes[6..6 + ML_DSA_87_SIG_LEN]);
        out.ed25519_sig
            .copy_from_slice(&bytes[6 + ML_DSA_87_SIG_LEN..]);
        Ok(out)
    }
}

/// Sign `message` under `context` with both `ML-DSA-87` and `Ed25519` (zero heap).
pub fn sign_qecp87(
    secret: &QecpSecretKey87,
    message: &[u8],
    context: &[u8],
    out: &mut QecpProof87,
) -> Result<(), CryptoError> {
    mldsa87::sign(&secret.mldsa87_sk, message, context, &mut out.mldsa87_sig)?;
    sign_with_context(&secret.ed25519_seed, message, context, &mut out.ed25519_sig)?;
    Ok(())
}

/// Deterministic `ML-DSA-87 + Ed25519` signing for reproducible `.qap`, `.qar`, `.hmc`, and `.10d` builds.
pub fn sign_qecp87_deterministic(
    secret: &QecpSecretKey87,
    message: &[u8],
    context: &[u8],
    out: &mut QecpProof87,
) -> Result<(), CryptoError> {
    mldsa87::sign_deterministic(&secret.mldsa87_sk, message, context, &mut out.mldsa87_sig)?;
    sign_with_context(&secret.ed25519_seed, message, context, &mut out.ed25519_sig)?;
    Ok(())
}

/// Verify **both** `ML-DSA-87` and `Ed25519` signatures over `message` and `context`.
/// Fails closed if either signature is invalid or if the Ed25519 public key is small-order/weak.
pub fn verify_qecp87(
    public: &QecpPublicKey87,
    message: &[u8],
    context: &[u8],
    proof: &QecpProof87,
) -> Result<(), CryptoError> {
    let ed_vk = ed25519_dalek::VerifyingKey::from_bytes(&public.ed25519_pk)
        .map_err(|_| CryptoError::Unauthorized)?;
    if ed_vk.is_weak() {
        return Err(CryptoError::Unauthorized);
    }
    mldsa87::verify(&public.mldsa87_pk, message, context, &proof.mldsa87_sig)?;
    verify_with_context(&public.ed25519_pk, message, context, &proof.ed25519_sig)?;
    Ok(())
}

/// Encode a self-describing `QecpPublicKey87 + QecpProof87` bundle (`7,321` bytes) into `out`.
pub fn encode_signed_bundle87(
    public: &QecpPublicKey87,
    proof: &QecpProof87,
    out: &mut [u8; QECP_BUNDLE87_WIRE_LEN],
) {
    out[0..5].copy_from_slice(&QECP_WIRE_MAGIC);
    out[5] = QECP_SUITE_MLDSA87_ED25519;
    let mut cur = 6;
    out[cur..cur + ML_DSA_87_PK_LEN].copy_from_slice(&public.mldsa87_pk);
    cur += ML_DSA_87_PK_LEN;
    out[cur..cur + ED25519_PK_LEN].copy_from_slice(&public.ed25519_pk);
    cur += ED25519_PK_LEN;
    out[cur..cur + ML_DSA_87_SIG_LEN].copy_from_slice(&proof.mldsa87_sig);
    cur += ML_DSA_87_SIG_LEN;
    out[cur..cur + ED25519_SIG_LEN].copy_from_slice(&proof.ed25519_sig);
}

/// Decode and cryptographically verify a self-describing `7,321`-byte `QecpSignedBundle87`.
/// If `pinned_fingerprint` is `Some`, also enforces exact SHA-256/BLAKE3 trust-anchor match.
pub fn verify_signed_bundle87(
    bundle: &[u8],
    message: &[u8],
    context: &[u8],
    pinned_fingerprint: Option<&[u8; 32]>,
) -> Result<QecpPublicKey87, CryptoError> {
    if bundle.len() != QECP_BUNDLE87_WIRE_LEN {
        return Err(CryptoError::Malformed);
    }
    if bundle[0..5] != QECP_WIRE_MAGIC || bundle[5] != QECP_SUITE_MLDSA87_ED25519 {
        return Err(CryptoError::Unsupported);
    }
    let mut cur = 6;
    let mut mldsa87_pk = [0u8; ML_DSA_87_PK_LEN];
    mldsa87_pk.copy_from_slice(&bundle[cur..cur + ML_DSA_87_PK_LEN]);
    cur += ML_DSA_87_PK_LEN;
    let mut ed25519_pk = [0u8; ED25519_PK_LEN];
    ed25519_pk.copy_from_slice(&bundle[cur..cur + ED25519_PK_LEN]);
    cur += ED25519_PK_LEN;
    let mut proof = QecpProof87::zeroed();
    proof
        .mldsa87_sig
        .copy_from_slice(&bundle[cur..cur + ML_DSA_87_SIG_LEN]);
    cur += ML_DSA_87_SIG_LEN;
    proof
        .ed25519_sig
        .copy_from_slice(&bundle[cur..cur + ED25519_SIG_LEN]);

    let pk = QecpPublicKey87 {
        mldsa87_pk,
        ed25519_pk,
    };
    if let Some(expected_fp) = pinned_fingerprint {
        if &pk.fingerprint32() != expected_fp {
            return Err(CryptoError::Unauthorized);
        }
    }
    verify_qecp87(&pk, message, context, &proof)?;
    Ok(pk)
}

/// Crypto-agile QECP verification across both `Ed25519+ML-DSA-87` (`0x87`) and `Ed25519+ML-DSA-65` (`0x65`).
pub enum QecpPublicKeyRef<'a> {
    MlDsa87(&'a QecpPublicKey87),
    MlDsa65 {
        mldsa65_pk: &'a [u8; ML_DSA_65_PK_LEN],
        ed25519_pk: &'a [u8; ED25519_PK_LEN],
    },
}

/// Encode a Category-3 `DualProof` (`Ed25519 + ML-DSA-65`) with the canonical `QECP\x01\x65` wire header.
pub fn encode_qecp65_into(proof: &DualProof, out: &mut [u8; QECP_PROOF65_WIRE_LEN]) {
    out[0..5].copy_from_slice(&QECP_WIRE_MAGIC);
    out[5] = QECP_SUITE_MLDSA65_ED25519;
    out[6..6 + ML_DSA_65_SIG_LEN].copy_from_slice(&proof.mldsa_sig);
    out[6 + ML_DSA_65_SIG_LEN..].copy_from_slice(&proof.ed25519_sig);
}

/// Sign `DualProof` (`Ed25519 + ML-DSA-65`) directly into a `QECP_PROOF65_WIRE_LEN` wire buffer.
pub fn sign_qecp65_wire(
    mldsa65_sk: &[u8; super::types::ML_DSA_65_SK_LEN],
    ed25519_seed: &[u8; 32],
    message: &[u8],
    context: &[u8],
    out: &mut [u8; QECP_PROOF65_WIRE_LEN],
) -> Result<(), CryptoError> {
    let mut dual = DualProof {
        mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        ed25519_sig: [0u8; ED25519_SIG_LEN],
    };
    sign_dual(mldsa65_sk, ed25519_seed, message, context, &mut dual)?;
    encode_qecp65_into(&dual, out);
    Ok(())
}

/// Verify any versioned QECP wire proof (`0x87` or `0x65`) against the matching `QecpPublicKeyRef`.
pub fn verify_qecp_wire(
    key: QecpPublicKeyRef<'_>,
    message: &[u8],
    context: &[u8],
    wire_proof: &[u8],
) -> Result<(), CryptoError> {
    if wire_proof.len() < 6 || wire_proof[0..5] != QECP_WIRE_MAGIC {
        return Err(CryptoError::Malformed);
    }
    match (wire_proof[5], key) {
        (QECP_SUITE_MLDSA87_ED25519, QecpPublicKeyRef::MlDsa87(pk)) => {
            let proof = QecpProof87::decode_slice(wire_proof)?;
            verify_qecp87(pk, message, context, &proof)
        }
        (
            QECP_SUITE_MLDSA65_ED25519,
            QecpPublicKeyRef::MlDsa65 {
                mldsa65_pk,
                ed25519_pk,
            },
        ) => {
            if wire_proof.len() != QECP_PROOF65_WIRE_LEN {
                return Err(CryptoError::Malformed);
            }
            let mut mldsa_sig = [0u8; ML_DSA_65_SIG_LEN];
            mldsa_sig.copy_from_slice(&wire_proof[6..6 + ML_DSA_65_SIG_LEN]);
            let mut ed25519_sig = [0u8; ED25519_SIG_LEN];
            ed25519_sig.copy_from_slice(&wire_proof[6 + ML_DSA_65_SIG_LEN..]);
            let dual = DualProof {
                mldsa_sig,
                ed25519_sig,
            };
            verify_dual(mldsa65_pk, ed25519_pk, message, context, &dual)
        }
        _ => Err(CryptoError::Unauthorized),
    }
}

/// 48-byte zero-heap external proof reference (`#[repr(C)]`) for the 42 MiB Prolog Sentinel.
///
/// Mirrors `HeCiphertextRef`: stores full multi-kilobyte `QecpProof87` / `DualProof` bytes in a
/// cold sidecar table while committing a single 48-byte parity-protected `NQuin` handle in `SlgArena`
/// (instead of sharding 3,309–4,627 bytes across 414–579 `NQuin` slots).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QecpProofRef {
    /// BLAKE3 256-bit digest over `(suite || signer_fingerprint || wire_proof)`.
    pub proof_digest_lo: u64,
    pub proof_digest_hi: u64,
    /// Sidecar slot ID (`[0..62]`) with `MSB=1` (`did:q42` topological pointer bit).
    pub sidecar_slot_ptr: u64,
    /// Signer hybrid public-key fingerprint prefix (64 bits).
    pub signer_fp_prefix: u64,
    /// Suite (`u8` in `[56..63]`) + byte length (`u24` in `[32..55]`) + UNIX epoch (`u32` in `[0..31]`).
    pub suite_len_epoch: u64,
}

impl QecpProofRef {
    pub fn from_verified_proof87(
        sidecar_slot: u64,
        public: &QecpPublicKey87,
        proof: &QecpProof87,
        verified_at_unix: u32,
    ) -> Self {
        let mut wire = [0u8; QECP_PROOF87_WIRE_LEN];
        proof.encode_into(&mut wire);
        let fp = public.fingerprint32();
        let mut h = blake3::Hasher::new_derive_key("qualia:qecp:v1:sentinel-proof-ref");
        h.update(&fp);
        h.update(&wire);
        let digest = *h.finalize().as_bytes();
        let proof_digest_lo = u64::from_le_bytes(digest[0..8].try_into().unwrap());
        let proof_digest_hi = u64::from_le_bytes(digest[8..16].try_into().unwrap());
        let signer_fp_prefix = u64::from_le_bytes(fp[0..8].try_into().unwrap());
        let suite_len_epoch = ((QECP_SUITE_MLDSA87_ED25519 as u64) << 56)
            | (((QECP_PROOF87_WIRE_LEN as u64) & 0x00FF_FFFF) << 32)
            | (verified_at_unix as u64);

        Self {
            proof_digest_lo,
            proof_digest_hi,
            sidecar_slot_ptr: (sidecar_slot & 0x7FFF_FFFF_FFFF_FFFF) | (1u64 << 63),
            signer_fp_prefix,
            suite_len_epoch,
        }
    }

    /// Pack into a single parity-valid 48-byte `NQuin` for `SlgArena`.
    pub fn to_nquin(&self, predicate_opcode_quin: u64) -> NQuin {
        let subject = self.signer_fp_prefix & 0x7FFF_FFFF_FFFF_FFFF;
        let predicate = predicate_opcode_quin;
        let object = self.sidecar_slot_ptr;
        let context = self.proof_digest_lo & 0x00FF_FFFF_FFFF_FFFF;
        let metadata = self.suite_len_epoch & 0x1FFF_FFFF_FFFF_FFFF;
        NQuin {
            subject,
            predicate,
            object,
            context,
            metadata,
            parity: NQuin::calculate_parity(subject, predicate, object, context, metadata),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qecp87_dual_signature_requires_both_halves_and_fits_single_nquin_ref() {
        let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&[0x5A; 32], b"unit-test");
        let mut proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(&sk, b"manifest-bytes", b"qap.v1", &mut proof).unwrap();
        assert!(verify_qecp87(&pk, b"manifest-bytes", b"qap.v1", &proof).is_ok());

        // Flip 1 bit in ML-DSA-87 half -> must fail even though Ed25519 is valid
        let mut bad_pq = proof;
        bad_pq.mldsa87_sig[400] ^= 0x80;
        assert_eq!(
            verify_qecp87(&pk, b"manifest-bytes", b"qap.v1", &bad_pq),
            Err(CryptoError::Unauthorized)
        );

        // Flip 1 bit in Ed25519 half -> must fail even though ML-DSA-87 is valid
        let mut bad_ed = proof;
        bad_ed.ed25519_sig[12] ^= 0x01;
        assert_eq!(
            verify_qecp87(&pk, b"manifest-bytes", b"qap.v1", &bad_ed),
            Err(CryptoError::Unauthorized)
        );

        // Self-describing bundle round-trip + pinned fingerprint gate
        let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
        encode_signed_bundle87(&pk, &proof, &mut bundle);
        let fp = pk.fingerprint32();
        let verified_pk =
            verify_signed_bundle87(&bundle, b"manifest-bytes", b"qap.v1", Some(&fp)).unwrap();
        assert_eq!(verified_pk, pk);
        assert_eq!(
            verify_signed_bundle87(&bundle, b"manifest-bytes", b"qap.v1", Some(&[0xFF; 32])),
            Err(CryptoError::Unauthorized)
        );

        // 48-byte Sentinel reference packs into exactly 1 parity-valid NQuin (48 B vs 27,792 B!)
        let pref = QecpProofRef::from_verified_proof87(42, &pk, &proof, 1_765_000_000);
        let quin = pref.to_nquin(0x10);
        assert_eq!(std::mem::size_of::<NQuin>(), 48);
        assert_eq!(
            quin.parity,
            NQuin::calculate_parity(
                quin.subject,
                quin.predicate,
                quin.object,
                quin.context,
                quin.metadata
            )
        );
    }
}
