//! Archival root-signing profiles for `.qar` cold-storage archives and `.q42`
//! long-term evidentiary seals using deterministic FIPS 205 SLH-DSA.

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::super::errors::CryptoError;
use super::keys::{
    keygen, keygen_with_seeds, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature,
};
use super::ops::{sign_deterministic, verify};
use super::variant::SlhDsaVariant;

const ARCHIVAL_CANONICAL_PREFIX: &[u8] = b"QUALIA-ARCHIVAL-ROOT-V1";

/// Explicit archival root-signing profile binding container magic, FIPS 205
/// parameter set, and domain-separation context (`<= 255` bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArchivalRootProfile {
    variant: SlhDsaVariant,
    magic: [u8; 4],
    context: &'static [u8],
    tag: u8,
}

impl ArchivalRootProfile {
    /// Category 5 `.qar` cold-storage archive profile (`SLH-DSA-SHA2-256s`).
    pub const QAR_COLD_STORAGE_256S: Self = Self {
        variant: SlhDsaVariant::Sha2_256s,
        magic: *b"QAR\0",
        context: b"qualia:qar:cold-storage:v1",
        tag: 1,
    };

    /// Category 5 `.q42` long-term evidentiary seal profile (`SLH-DSA-SHA2-256s`).
    pub const Q42_EVIDENTIARY_SEAL_256S: Self = Self {
        variant: SlhDsaVariant::Sha2_256s,
        magic: *b"Q42\0",
        context: b"qualia:q42:evidentiary-seal:v1",
        tag: 2,
    };

    /// Category 5 `.q42` SHAKE evidentiary seal profile (`SLH-DSA-SHAKE-256s`).
    pub const Q42_EVIDENTIARY_SEAL_SHAKE_256S: Self = Self {
        variant: SlhDsaVariant::Shake256s,
        magic: *b"Q42\0",
        context: b"qualia:q42:evidentiary-seal-shake:v1",
        tag: 3,
    };

    /// Category 1 `.qar` fast-verification archive profile (`SLH-DSA-SHA2-128s`).
    pub const QAR_FAST_VERIFICATION_128S: Self = Self {
        variant: SlhDsaVariant::Sha2_128s,
        magic: *b"QAR\0",
        context: b"qualia:qar:fast-verify:v1",
        tag: 4,
    };

    /// Constructs a profile bound to a specific FIPS 205 `variant`.
    pub const fn new(variant: SlhDsaVariant) -> Self {
        match variant {
            SlhDsaVariant::Sha2_256s => Self::QAR_COLD_STORAGE_256S,
            SlhDsaVariant::Shake256s => Self::Q42_EVIDENTIARY_SEAL_SHAKE_256S,
            SlhDsaVariant::Sha2_128s => Self::QAR_FAST_VERIFICATION_128S,
            other => Self {
                variant: other,
                magic: *b"QAR\0",
                context: b"qualia:archival:root:v1",
                tag: 5,
            },
        }
    }

    /// Returns the Category 5 `.qar` cold-storage profile (`SLH-DSA-SHA2-256s`).
    pub const fn qar_cold_storage_256s() -> Self {
        Self::QAR_COLD_STORAGE_256S
    }

    /// Returns the Category 5 `.q42` evidentiary seal profile (`SLH-DSA-SHA2-256s`).
    pub const fn q42_evidentiary_seal_256s() -> Self {
        Self::Q42_EVIDENTIARY_SEAL_256S
    }

    /// Returns the Category 1 `.qar` fast-verification profile (`SLH-DSA-SHA2-128s`).
    pub const fn qar_fast_verification_128s() -> Self {
        Self::QAR_FAST_VERIFICATION_128S
    }

    /// Underlying FIPS 205 parameter set.
    pub const fn variant(&self) -> SlhDsaVariant {
        self.variant
    }

    /// Expected 4-byte container magic (`QAR\0` or `Q42\0`).
    pub const fn expected_magic(&self) -> [u8; 4] {
        self.magic
    }

    /// Domain-separation context string (`<= 255` bytes).
    pub const fn default_context(&self) -> &'static [u8] {
        self.context
    }

    /// Profile identifier tag bound into canonical root headers.
    pub const fn profile_tag(&self) -> u8 {
        self.tag
    }

    /// Deterministically derives an archival keypair for this profile from a 32-byte seed.
    pub fn keygen_from_seed(
        &self,
        seed: &[u8; 32],
    ) -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
        let n = self.variant.n();
        let derive_into = |label: &[u8], out: &mut [u8; 32]| {
            let mut h = Sha256::new();
            h.update(b"qualia:slh-archival:keygen:v1");
            h.update([self.tag]);
            h.update(self.variant.name().as_bytes());
            h.update(label);
            h.update(seed);
            out.copy_from_slice(&h.finalize());
        };
        let mut sk_seed = Zeroizing::new([0u8; 32]);
        let mut sk_prf = Zeroizing::new([0u8; 32]);
        let mut pk_seed = [0u8; 32];
        derive_into(b":sk_seed", &mut sk_seed);
        derive_into(b":sk_prf", &mut sk_prf);
        derive_into(b":pk_seed", &mut pk_seed);
        keygen_with_seeds(self.variant, &sk_seed[..n], &sk_prf[..n], &pk_seed[..n])
    }

    /// Generates a fresh default archival keypair (`SLH-DSA-SHA2-256s`).
    pub fn generate_keypair() -> Result<(SlhDsaSecretKey, SlhDsaPublicKey), CryptoError> {
        keygen(Self::QAR_COLD_STORAGE_256S.variant)
    }

    /// Deterministically signs `message` under default `.qar` archival profile (`SLH-DSA-SHA2-256s`).
    pub fn sign(
        sk: &SlhDsaSecretKey,
        message: &[u8],
        ctx: &[u8],
    ) -> Result<SlhDsaSignature, CryptoError> {
        sign_deterministic(Self::QAR_COLD_STORAGE_256S.variant, sk, message, ctx)
    }

    /// Verifies a signature produced by [`Self::sign`] fail-closed.
    pub fn verify(
        pk: &SlhDsaPublicKey,
        message: &[u8],
        ctx: &[u8],
        sig: &SlhDsaSignature,
    ) -> Result<(), CryptoError> {
        verify(Self::QAR_COLD_STORAGE_256S.variant, pk, message, ctx, sig)
    }

    /// Seals an [`ArchivalSealHeader`] deterministically using this profile.
    pub fn seal_header(
        &self,
        sk: &SlhDsaSecretKey,
        header: &ArchivalSealHeader,
    ) -> Result<SlhDsaSignature, CryptoError> {
        if &header.profile != self {
            return Err(CryptoError::Malformed);
        }
        seal_archival_root(sk, header)
    }

    /// Verifies an [`ArchivalSealHeader`] signature using this profile fail-closed.
    pub fn verify_header(
        &self,
        pk: &SlhDsaPublicKey,
        header: &ArchivalSealHeader,
        sig: &SlhDsaSignature,
    ) -> Result<(), CryptoError> {
        if &header.profile != self {
            return Err(CryptoError::Malformed);
        }
        verify_archival_root(pk, header, sig)
    }
}

/// Canonical container header sealed by an [`ArchivalRootProfile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchivalSealHeader {
    pub magic: [u8; 4],
    pub profile: ArchivalRootProfile,
    pub epoch: u64,
    pub root_digest: [u8; 32],
}

impl ArchivalSealHeader {
    /// Creates a header with the expected container magic for `profile`.
    pub const fn new(
        profile: ArchivalRootProfile,
        epoch: u64,
        root_digest: [u8; 32],
    ) -> Self {
        Self {
            magic: profile.expected_magic(),
            profile,
            epoch,
            root_digest,
        }
    }

    /// Canonical length-delimited byte encoding bound into the SLH-DSA signature.
    pub fn canonical_message(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(ARCHIVAL_CANONICAL_PREFIX.len() + 4 + 1 + 2 + 8 + 32);
        out.extend_from_slice(ARCHIVAL_CANONICAL_PREFIX);
        out.extend_from_slice(&self.magic);
        out.push(self.profile.profile_tag());
        out.extend_from_slice(&self.profile.variant().algorithm_spec().algorithm.to_be_bytes());
        out.extend_from_slice(&self.epoch.to_be_bytes());
        out.extend_from_slice(&self.root_digest);
        out
    }
}

/// Deterministically seals an [`ArchivalSealHeader`] for `.qar` or `.q42` custody.
pub fn seal_archival_root(
    sk: &SlhDsaSecretKey,
    header: &ArchivalSealHeader,
) -> Result<SlhDsaSignature, CryptoError> {
    if header.magic != header.profile.expected_magic() {
        return Err(CryptoError::Malformed);
    }
    let msg = header.canonical_message();
    sign_deterministic(
        header.profile.variant(),
        sk,
        &msg,
        header.profile.default_context(),
    )
}

/// Verifies an [`ArchivalSealHeader`] signature fail-closed on variant, magic,
/// profile context, epoch, or root digest mismatch.
pub fn verify_archival_root(
    pk: &SlhDsaPublicKey,
    header: &ArchivalSealHeader,
    sig: &SlhDsaSignature,
) -> Result<(), CryptoError> {
    if header.magic != header.profile.expected_magic() {
        return Err(CryptoError::Malformed);
    }
    let msg = header.canonical_message();
    verify(
        header.profile.variant(),
        pk,
        &msg,
        header.profile.default_context(),
        sig,
    )
}
