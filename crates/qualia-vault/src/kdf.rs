// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Compartmentalized `SHAKE-256` multi-branch key derivation and post-quantum key constructors.

use k256::schnorr::SigningKey as SchnorrSigningKey;
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use ml_kem::kem::KeyExport;
use ml_kem::{DecapsulationKey768, EncapsulationKey768};
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;
use zeroize::Zeroize;

use crate::abi::{M31_PRIME, ML_DSA_65_PK_LEN, ML_KEM_768_EK_LEN};
use crate::voucher::encode_mldsa65_vk;

const KDF_PREFIX: &[u8] = b"qualia-vault/shake256-kdf/v1\0";
const KDF_KIND_RAW: u8 = 0x00;
const KDF_KIND_SCHNORR: u8 = 0x01;
const KDF_KIND_MLDSA65: u8 = 0x02;
const KDF_KIND_MLKEM768: u8 = 0x03;
const KDF_KIND_RLN_SLASH: u8 = 0x04;

/// Errors returned by compartmentalized `SHAKE-256` key derivation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KdfError {
    /// Domain separation tag exceeded the 255-byte length-prefix ceiling.
    DomainTooLong {
        /// Observed byte length of `domain`.
        len: usize,
    },
    /// Rejection sampling exhausted the 32-bit counter without yielding a valid key element.
    SamplingExhausted,
}

/// Functional compartmentalization branches for pairwise-unlinkable address derivation.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VaultBranch {
    /// Sub-cent QDNF carriage and CPC/CPM media metering.
    CarriageAndMedia = 0,
    /// Regional mutual credit clearing.
    MutualCredit = 1,
    /// Commercial contracts and licensing obligations.
    CommercialContracts = 2,
    /// ESG disclosures, stewardship, and commons allocations.
    EsgsAndCommons = 3,
    /// Statutory fiscal escrow and treaty withholding sub-vaults.
    StatutoryFiscalEscrow = 4,
}

impl VaultBranch {
    /// Returns the branch discriminant byte (`0..=4`).
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Parses a branch discriminant byte (`0..=4`).
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::CarriageAndMedia),
            1 => Some(Self::MutualCredit),
            2 => Some(Self::CommercialContracts),
            3 => Some(Self::EsgsAndCommons),
            4 => Some(Self::StatutoryFiscalEscrow),
            _ => None,
        }
    }
}

/// Root 256-bit vault seed generating unlinkable keys across isolated `VaultBranch` sub-trees.
#[derive(Clone)]
pub struct VaultMasterSeed([u8; 32]);

impl Drop for VaultMasterSeed {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl VaultMasterSeed {
    /// Wraps a 32-byte master seed value.
    #[inline]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    fn derive_typed_bytes<const N: usize>(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        kind: u8,
        domain: &[u8],
        counter: u32,
    ) -> Result<[u8; N], KdfError> {
        if domain.len() > 255 {
            return Err(KdfError::DomainTooLong { len: domain.len() });
        }
        let mut hasher = Shake256::default();
        hasher.update(KDF_PREFIX);
        hasher.update(&self.0);
        hasher.update(&[branch.as_u8(), kind]);
        hasher.update(&sub_index.to_le_bytes());
        hasher.update(&counter.to_le_bytes());
        hasher.update(&[domain.len() as u8]);
        hasher.update(domain);
        let mut reader = hasher.finalize_xof();
        let mut out = [0u8; N];
        reader.read(&mut out);
        Ok(out)
    }

    /// Derives `N` deterministic `SHAKE-256` bytes scoped by `(branch, sub_index, domain)`.
    ///
    /// Returns [`KdfError::DomainTooLong`] when `domain.len() > 255`.
    pub fn derive_bytes<const N: usize>(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> Result<[u8; N], KdfError> {
        self.derive_typed_bytes::<N>(branch, sub_index, KDF_KIND_RAW, domain, 0)
    }

    /// Fallibly derives a BIP-340 `secp256k1` Schnorr signing key via `SHAKE-256` rejection sampling.
    pub fn try_derive_schnorr_key(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> Result<SchnorrSigningKey, KdfError> {
        let mut counter = 0u32;
        loop {
            let mut candidate = self.derive_typed_bytes::<32>(
                branch,
                sub_index,
                KDF_KIND_SCHNORR,
                domain,
                counter,
            )?;
            let parsed = SchnorrSigningKey::from_bytes(&candidate);
            candidate.zeroize();
            if let Ok(sk) = parsed {
                return Ok(sk);
            }
            counter = counter.checked_add(1).ok_or(KdfError::SamplingExhausted)?;
        }
    }

    /// Derives a BIP-340 `secp256k1` Schnorr signing key using rejection sampling over `SHAKE-256`.
    ///
    /// # Panics
    /// Panics if `domain.len() > 255` or sampling is exhausted; prefer [`Self::try_derive_schnorr_key`].
    pub fn derive_schnorr_key(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> SchnorrSigningKey {
        self.try_derive_schnorr_key(branch, sub_index, domain)
            .expect("Schnorr key derivation failed")
    }

    /// Fallibly derives a deterministic NIST FIPS 204 `ML-DSA-65` signing and verifying keypair.
    pub fn try_derive_mldsa65_keypair(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> Result<(ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>), KdfError> {
        let mut seed =
            self.derive_typed_bytes::<32>(branch, sub_index, KDF_KIND_MLDSA65, domain, 0)?;
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        seed.zeroize();
        let vk = sk.verifying_key().clone();
        Ok((sk, vk))
    }

    /// Derives a deterministic NIST FIPS 204 `ML-DSA-65` expanded signing and verifying keypair.
    ///
    /// # Panics
    /// Panics if `domain.len() > 255`; prefer [`Self::try_derive_mldsa65_keypair`].
    pub fn derive_mldsa65_keypair(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
        self.try_derive_mldsa65_keypair(branch, sub_index, domain)
            .expect("ML-DSA-65 keypair derivation failed")
    }

    /// Fallibly derives a deterministic NIST FIPS 203 `ML-KEM-768` keypair.
    pub fn try_derive_mlkem768_keypair(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> Result<(DecapsulationKey768, EncapsulationKey768), KdfError> {
        let mut seed =
            self.derive_typed_bytes::<64>(branch, sub_index, KDF_KIND_MLKEM768, domain, 0)?;
        let dk = DecapsulationKey768::from_seed(seed.into());
        seed.zeroize();
        let ek = dk.encapsulation_key().clone();
        Ok((dk, ek))
    }

    /// Derives a deterministic NIST FIPS 203 `ML-KEM-768` decapsulation and encapsulation keypair.
    ///
    /// # Panics
    /// Panics if `domain.len() > 255`; prefer [`Self::try_derive_mlkem768_keypair`].
    pub fn derive_mlkem768_keypair(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> (DecapsulationKey768, EncapsulationKey768) {
        self.try_derive_mlkem768_keypair(branch, sub_index, domain)
            .expect("ML-KEM-768 keypair derivation failed")
    }

    /// Derives a non-zero uniform `M31` RLN slashing secret key in `1..M31_PRIME`.
    ///
    /// Returns [`KdfError::DomainTooLong`] when `domain.len() > 255` or
    /// [`KdfError::SamplingExhausted`] if the counter overflows.
    pub fn derive_rln_slash_key(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
    ) -> Result<u32, KdfError> {
        let mut counter = 0u32;
        loop {
            let mut raw = self.derive_typed_bytes::<4>(
                branch,
                sub_index,
                KDF_KIND_RLN_SLASH,
                domain,
                counter,
            )?;
            let candidate = u32::from_le_bytes(raw) & M31_PRIME;
            raw.zeroize();
            if candidate > 0 && candidate < M31_PRIME {
                return Ok(candidate);
            }
            counter = counter.checked_add(1).ok_or(KdfError::SamplingExhausted)?;
        }
    }

    /// Fallibly computes a blinded entity commitment binding both `ML-DSA-65` and `secp256k1`
    /// BIP-340 Schnorr verifying keys.
    pub fn try_entity_commitment(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
        blinding_salt: &[u8; 32],
    ) -> Result<[u8; 32], KdfError> {
        let (_m_sk, m_vk) = self.try_derive_mldsa65_keypair(branch, sub_index, domain)?;
        let s_sk = self.try_derive_schnorr_key(branch, sub_index, domain)?;
        let pk_bytes = encode_mldsa65_vk(&m_vk);
        let mut schnorr_vk_bytes = [0u8; 32];
        schnorr_vk_bytes.copy_from_slice(s_sk.verifying_key().to_bytes().as_slice());
        Ok(entity_commitment_from_vk_bytes(
            &pk_bytes,
            &schnorr_vk_bytes,
            blinding_salt,
        ))
    }

    /// Computes a blinded entity commitment binding both `ML-DSA-65` and `secp256k1` Schnorr
    /// verifying keys (never hashing the raw secret seed).
    ///
    /// # Panics
    /// Panics if `domain.len() > 255`; prefer [`Self::try_entity_commitment`].
    pub fn entity_commitment(
        &self,
        branch: VaultBranch,
        sub_index: u64,
        domain: &[u8],
        blinding_salt: &[u8; 32],
    ) -> [u8; 32] {
        self.try_entity_commitment(branch, sub_index, domain, blinding_salt)
            .expect("entity commitment derivation failed")
    }
}

/// Computes a blinded hybrid entity commitment directly from encoded `ML-DSA-65` and BIP-340
/// `secp256k1` Schnorr verifying key bytes.
pub fn entity_commitment_from_vk_bytes(
    pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    schnorr_vk_bytes: &[u8; 32],
    blinding_salt: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-vault/entity-commitment/hybrid-v2\0");
    hasher.update(blinding_salt);
    hasher.update(pk_bytes);
    hasher.update(schnorr_vk_bytes);
    *hasher.finalize().as_bytes()
}

/// Encodes an `ML-KEM-768` encapsulation key into its canonical 1,184-byte wire representation.
pub fn encode_mlkem768_ek(ek: &EncapsulationKey768) -> [u8; ML_KEM_768_EK_LEN] {
    let encoded = KeyExport::to_bytes(ek);
    let mut out = [0u8; ML_KEM_768_EK_LEN];
    out.copy_from_slice(encoded.as_slice());
    out
}
