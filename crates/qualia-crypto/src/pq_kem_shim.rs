// ── Post-Quantum KEM Serialization Shim ───────────────────────────────────────
/// Internal abstraction layer for post-quantum key encapsulation mechanisms.
/// Insulates the database from volatile upstream crate APIs and exposes fixed-size
/// wrappers compatible with the NQuin zero-heap discipline.

#[cfg(feature = "pq-kem")]
use core::fmt;
#[cfg(feature = "pq-kem")]
use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};
#[cfg(feature = "pq-kem")]
use subtle::{Choice, ConstantTimeEq};
#[cfg(feature = "pq-kem")]
use zeroize::{Zeroize, ZeroizeOnDrop};

/// KEM variant identifier (canonical FIPS 203 ML-KEM parameter sets).
#[cfg(feature = "pq-kem")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KemVariant {
    MlKem512,
    MlKem768,
    MlKem1024,
}

#[cfg(feature = "pq-kem")]
impl KemVariant {
    #[allow(non_upper_case_globals)]
    #[deprecated(note = "use KemVariant::MlKem512")]
    pub const Kyber512: Self = Self::MlKem512;

    #[allow(non_upper_case_globals)]
    #[deprecated(note = "use KemVariant::MlKem768")]
    pub const Kyber768: Self = Self::MlKem768;

    #[allow(non_upper_case_globals)]
    #[deprecated(note = "use KemVariant::MlKem1024")]
    pub const Kyber1024: Self = Self::MlKem1024;
}

#[cfg(feature = "pq-kem")]
fn copy_fixed<const N: usize>(bytes: &[u8]) -> Result<[u8; N], KemError> {
    if bytes.len() != N {
        return Err(KemError::InvalidLength {
            expected: N,
            actual: bytes.len(),
        });
    }
    let mut arr = [0u8; N];
    arr.copy_from_slice(bytes);
    Ok(arr)
}

/// Fixed-size KEM ciphertext variants.
#[cfg(feature = "pq-kem")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KemCiphertext {
    MlKem512([u8; 768]),
    MlKem768([u8; 1088]),
    MlKem1024([u8; 1568]),
}

#[cfg(feature = "pq-kem")]
impl KemCiphertext {
    #[deprecated(note = "use KemCiphertext::MlKem512")]
    pub fn kyber512(bytes: [u8; 768]) -> Self {
        Self::MlKem512(bytes)
    }

    #[deprecated(note = "use KemCiphertext::MlKem768")]
    pub fn kyber768(bytes: [u8; 1088]) -> Self {
        Self::MlKem768(bytes)
    }

    #[deprecated(note = "use KemCiphertext::MlKem1024")]
    pub fn kyber1024(bytes: [u8; 1568]) -> Self {
        Self::MlKem1024(bytes)
    }

    /// The underlying ciphertext bytes (768/1088/1568 B by variant).
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(bytes) => bytes,
            Self::MlKem768(bytes) => bytes,
            Self::MlKem1024(bytes) => bytes,
        }
    }

    /// Copy `bytes` into the variant's fixed-size ciphertext array.
    pub fn from_bytes(variant: KemVariant, bytes: &[u8]) -> Result<Self, KemError> {
        match variant {
            KemVariant::MlKem512 => copy_fixed::<768>(bytes).map(Self::MlKem512),
            KemVariant::MlKem768 => copy_fixed::<1088>(bytes).map(Self::MlKem768),
            KemVariant::MlKem1024 => copy_fixed::<1568>(bytes).map(Self::MlKem1024),
        }
    }
}

/// Fixed-size KEM public key variants.
#[cfg(feature = "pq-kem")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KemPublicKey {
    MlKem512([u8; 800]),
    MlKem768([u8; 1184]),
    MlKem1024([u8; 1568]),
}

#[cfg(feature = "pq-kem")]
impl KemPublicKey {
    #[deprecated(note = "use KemPublicKey::MlKem512")]
    pub fn kyber512(bytes: [u8; 800]) -> Self {
        Self::MlKem512(bytes)
    }

    #[deprecated(note = "use KemPublicKey::MlKem768")]
    pub fn kyber768(bytes: [u8; 1184]) -> Self {
        Self::MlKem768(bytes)
    }

    #[deprecated(note = "use KemPublicKey::MlKem1024")]
    pub fn kyber1024(bytes: [u8; 1568]) -> Self {
        Self::MlKem1024(bytes)
    }

    /// The underlying public-key bytes (800/1184/1568 B by variant).
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(bytes) => bytes,
            Self::MlKem768(bytes) => bytes,
            Self::MlKem1024(bytes) => bytes,
        }
    }

    /// Copy `bytes` into the variant's fixed-size public-key array.
    pub fn from_bytes(variant: KemVariant, bytes: &[u8]) -> Result<Self, KemError> {
        match variant {
            KemVariant::MlKem512 => copy_fixed::<800>(bytes).map(Self::MlKem512),
            KemVariant::MlKem768 => copy_fixed::<1184>(bytes).map(Self::MlKem768),
            KemVariant::MlKem1024 => copy_fixed::<1568>(bytes).map(Self::MlKem1024),
        }
    }
}

/// Fixed-size KEM secret key variants (zeroized on drop; redacted `Debug`).
#[cfg(feature = "pq-kem")]
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub enum KemSecretKey {
    MlKem512([u8; 1632]),
    MlKem768([u8; 2400]),
    MlKem1024([u8; 3168]),
}

#[cfg(feature = "pq-kem")]
impl fmt::Debug for KemSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let variant = match self {
            Self::MlKem512(_) => "MlKem512",
            Self::MlKem768(_) => "MlKem768",
            Self::MlKem1024(_) => "MlKem1024",
        };
        f.debug_tuple("KemSecretKey").field(&variant).field(&"[REDACTED]").finish()
    }
}

#[cfg(feature = "pq-kem")]
impl ConstantTimeEq for KemSecretKey {
    fn ct_eq(&self, other: &Self) -> Choice {
        match (self, other) {
            (Self::MlKem512(a), Self::MlKem512(b)) => a.ct_eq(b),
            (Self::MlKem768(a), Self::MlKem768(b)) => a.ct_eq(b),
            (Self::MlKem1024(a), Self::MlKem1024(b)) => a.ct_eq(b),
            _ => Choice::from(0u8),
        }
    }
}

#[cfg(feature = "pq-kem")]
impl PartialEq for KemSecretKey {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

#[cfg(feature = "pq-kem")]
impl Eq for KemSecretKey {}

#[cfg(feature = "pq-kem")]
impl KemSecretKey {
    #[deprecated(note = "use KemSecretKey::MlKem512")]
    pub fn kyber512(bytes: [u8; 1632]) -> Self {
        Self::MlKem512(bytes)
    }

    #[deprecated(note = "use KemSecretKey::MlKem768")]
    pub fn kyber768(bytes: [u8; 2400]) -> Self {
        Self::MlKem768(bytes)
    }

    #[deprecated(note = "use KemSecretKey::MlKem1024")]
    pub fn kyber1024(bytes: [u8; 3168]) -> Self {
        Self::MlKem1024(bytes)
    }

    /// The underlying secret-key bytes (1632/2400/3168 B by variant).
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::MlKem512(bytes) => bytes,
            Self::MlKem768(bytes) => bytes,
            Self::MlKem1024(bytes) => bytes,
        }
    }

    /// Copy `bytes` into the variant's fixed-size secret-key array.
    pub fn from_bytes(variant: KemVariant, bytes: &[u8]) -> Result<Self, KemError> {
        match variant {
            KemVariant::MlKem512 => copy_fixed::<1632>(bytes).map(Self::MlKem512),
            KemVariant::MlKem768 => copy_fixed::<2400>(bytes).map(Self::MlKem768),
            KemVariant::MlKem1024 => copy_fixed::<3168>(bytes).map(Self::MlKem1024),
        }
    }
}

/// Fixed-size shared secret (ML-KEM SSK_LEN = 32; zeroized on drop, constant-time eq).
#[cfg(feature = "pq-kem")]
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct KemSharedSecret(pub [u8; 32]);

#[cfg(feature = "pq-kem")]
impl fmt::Debug for KemSharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KemSharedSecret([REDACTED])")
    }
}

#[cfg(feature = "pq-kem")]
impl ConstantTimeEq for KemSharedSecret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.0.ct_eq(&other.0)
    }
}

#[cfg(feature = "pq-kem")]
impl PartialEq for KemSharedSecret {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.ct_eq(other))
    }
}

#[cfg(feature = "pq-kem")]
impl Eq for KemSharedSecret {}

/// KEM-specific errors.
#[cfg(feature = "pq-kem")]
#[derive(Debug, thiserror::Error)]
pub enum KemError {
    #[error("Invalid length: expected {expected}, got {actual}")]
    InvalidLength { expected: usize, actual: usize },

    #[error("Invalid variant")]
    InvalidVariant,

    #[error("KEM operation failed: {0}")]
    OperationFailed(String),
}

/// Post-quantum serialization trait.
#[cfg(feature = "pq-kem")]
pub trait PostQuantumSerialize {
    fn to_fixed_bytes(&self) -> &[u8];
    fn from_fixed_bytes(variant: KemVariant, bytes: &[u8]) -> Result<Self, KemError>
    where
        Self: Sized;
}

#[cfg(feature = "pq-kem")]
macro_rules! impl_pq_serialize {
    ($ty:ty) => {
        impl PostQuantumSerialize for $ty {
            fn to_fixed_bytes(&self) -> &[u8] {
                self.as_bytes()
            }

            fn from_fixed_bytes(variant: KemVariant, bytes: &[u8]) -> Result<Self, KemError> {
                Self::from_bytes(variant, bytes)
            }
        }
    };
}

#[cfg(feature = "pq-kem")]
impl_pq_serialize!(KemCiphertext);
#[cfg(feature = "pq-kem")]
impl_pq_serialize!(KemPublicKey);
#[cfg(feature = "pq-kem")]
impl_pq_serialize!(KemSecretKey);

#[cfg(feature = "pq-kem")]
fn op_err(e: &'static str) -> KemError {
    KemError::OperationFailed(e.to_string())
}

/// Generate a keypair for any [`KemVariant`] (ML-KEM-512/768/1024).
#[cfg(feature = "pq-kem")]
pub fn generate_keypair(variant: KemVariant) -> Result<(KemPublicKey, KemSecretKey), KemError> {
    macro_rules! gen_arm {
        ($m:ident, $v:ident) => {{
            let (ek, dk) = fips203::$m::KG::try_keygen().map_err(op_err)?;
            Ok((KemPublicKey::$v(ek.into_bytes()), KemSecretKey::$v(dk.into_bytes())))
        }};
    }
    match variant {
        #[cfg(feature = "pqc-ml-kem-512")]
        KemVariant::MlKem512 => gen_arm!(ml_kem_512, MlKem512),
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        KemVariant::MlKem512 => Err(op_err("ML-KEM-512 requires pqc-ml-kem-512 feature")),
        KemVariant::MlKem768 => gen_arm!(ml_kem_768, MlKem768),
        KemVariant::MlKem1024 => gen_arm!(ml_kem_1024, MlKem1024),
    }
}

/// Generate an ML-KEM-768 keypair.
#[cfg(feature = "pq-kem")]
pub fn generate_ml_kem_768_keypair() -> Result<(KemPublicKey, KemSecretKey), KemError> {
    generate_keypair(KemVariant::MlKem768)
}

/// Deprecated compatibility alias for [`generate_ml_kem_768_keypair`].
#[cfg(feature = "pq-kem")]
#[deprecated(note = "use generate_ml_kem_768_keypair")]
pub fn generate_kyber768_keypair() -> Result<(KemPublicKey, KemSecretKey), KemError> {
    generate_ml_kem_768_keypair()
}

/// Deterministic FIPS 203 `ML-KEM.KeyGen_internal(d, z)` entry point.
#[cfg(feature = "pq-kem")]
pub fn keygen_from_seed(
    variant: KemVariant,
    d: &[u8; 32],
    z: &[u8; 32],
) -> Result<(KemPublicKey, KemSecretKey), KemError> {
    macro_rules! seed_arm {
        ($m:ident, $v:ident) => {{
            let (ek, dk) = fips203::$m::KG::keygen_from_seed(*d, *z);
            Ok((KemPublicKey::$v(ek.into_bytes()), KemSecretKey::$v(dk.into_bytes())))
        }};
    }
    match variant {
        #[cfg(feature = "pqc-ml-kem-512")]
        KemVariant::MlKem512 => seed_arm!(ml_kem_512, MlKem512),
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        KemVariant::MlKem512 => Err(op_err("ML-KEM-512 requires pqc-ml-kem-512 feature")),
        KemVariant::MlKem768 => seed_arm!(ml_kem_768, MlKem768),
        KemVariant::MlKem1024 => seed_arm!(ml_kem_1024, MlKem1024),
    }
}

/// Encapsulate a shared secret against a public key.
#[cfg(feature = "pq-kem")]
pub fn encapsulate(public_key: &KemPublicKey) -> Result<(KemSharedSecret, KemCiphertext), KemError> {
    macro_rules! enc_arm {
        ($m:ident, $v:ident, $pk:expr) => {{
            let ek = fips203::$m::EncapsKey::try_from_bytes(*$pk).map_err(op_err)?;
            let (ssk, ct) = ek.try_encaps().map_err(op_err)?;
            Ok((KemSharedSecret(ssk.into_bytes()), KemCiphertext::$v(ct.into_bytes())))
        }};
    }
    match public_key {
        #[cfg(feature = "pqc-ml-kem-512")]
        KemPublicKey::MlKem512(pk) => enc_arm!(ml_kem_512, MlKem512, pk),
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        KemPublicKey::MlKem512(_) => Err(op_err("ML-KEM-512 requires pqc-ml-kem-512 feature")),
        KemPublicKey::MlKem768(pk) => enc_arm!(ml_kem_768, MlKem768, pk),
        KemPublicKey::MlKem1024(pk) => enc_arm!(ml_kem_1024, MlKem1024, pk),
    }
}

/// Deterministic FIPS 203 `ML-KEM.Encaps_internal(ek, m)` entry point.
#[cfg(feature = "pq-kem")]
pub fn encapsulate_from_seed(
    public_key: &KemPublicKey,
    m: &[u8; 32],
) -> Result<(KemSharedSecret, KemCiphertext), KemError> {
    macro_rules! enc_seed_arm {
        ($m:ident, $v:ident, $pk:expr) => {{
            let ek = fips203::$m::EncapsKey::try_from_bytes(*$pk).map_err(op_err)?;
            let (ssk, ct) = ek.encaps_from_seed(m);
            Ok((KemSharedSecret(ssk.into_bytes()), KemCiphertext::$v(ct.into_bytes())))
        }};
    }
    match public_key {
        #[cfg(feature = "pqc-ml-kem-512")]
        KemPublicKey::MlKem512(pk) => enc_seed_arm!(ml_kem_512, MlKem512, pk),
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        KemPublicKey::MlKem512(_) => Err(op_err("ML-KEM-512 requires pqc-ml-kem-512 feature")),
        KemPublicKey::MlKem768(pk) => enc_seed_arm!(ml_kem_768, MlKem768, pk),
        KemPublicKey::MlKem1024(pk) => enc_seed_arm!(ml_kem_1024, MlKem1024, pk),
    }
}

/// Decapsulate a shared secret from a ciphertext using a secret key.
#[cfg(feature = "pq-kem")]
pub fn decapsulate(
    secret_key: &KemSecretKey,
    ciphertext: &KemCiphertext,
) -> Result<KemSharedSecret, KemError> {
    macro_rules! dec_arm {
        ($m:ident, $sk:expr, $ct:expr) => {{
            let dk = fips203::$m::DecapsKey::try_from_bytes(*$sk).map_err(op_err)?;
            let ct = fips203::$m::CipherText::try_from_bytes(*$ct).map_err(op_err)?;
            let ssk = dk.try_decaps(&ct).map_err(op_err)?;
            Ok(KemSharedSecret(ssk.into_bytes()))
        }};
    }
    match (secret_key, ciphertext) {
        #[cfg(feature = "pqc-ml-kem-512")]
        (KemSecretKey::MlKem512(sk), KemCiphertext::MlKem512(ct)) => dec_arm!(ml_kem_512, sk, ct),
        #[cfg(not(feature = "pqc-ml-kem-512"))]
        (KemSecretKey::MlKem512(_), KemCiphertext::MlKem512(_)) => Err(op_err("ML-KEM-512 requires pqc-ml-kem-512 feature")),
        (KemSecretKey::MlKem768(sk), KemCiphertext::MlKem768(ct)) => dec_arm!(ml_kem_768, sk, ct),
        (KemSecretKey::MlKem1024(sk), KemCiphertext::MlKem1024(ct)) => dec_arm!(ml_kem_1024, sk, ct),
        _ => Err(KemError::InvalidVariant),
    }
}

#[cfg(test)]
#[cfg(feature = "pq-kem")]
mod tests {
    use super::*;

    #[test]
    fn test_kem_ciphertext_roundtrip() {
        let data = vec![42u8; 768];
        let ciphertext = KemCiphertext::from_bytes(KemVariant::MlKem512, &data).unwrap();
        assert_eq!(ciphertext.as_bytes(), &data[..]);
    }

    #[test]
    fn test_kem_public_key_roundtrip() {
        let data = vec![99u8; 800];
        let pubkey = KemPublicKey::from_bytes(KemVariant::MlKem512, &data).unwrap();
        assert_eq!(pubkey.as_bytes(), &data[..]);
    }

    #[test]
    fn test_invalid_length() {
        let data = vec![42u8; 100];
        assert!(KemCiphertext::from_bytes(KemVariant::MlKem512, &data).is_err());
    }

    #[test]
    #[allow(deprecated)]
    fn test_mlkem_all_variants_and_kyber_compat_roundtrip() {
        assert_eq!(KemVariant::MlKem512, KemVariant::Kyber512);
        assert_eq!(KemVariant::MlKem768, KemVariant::Kyber768);
        assert_eq!(KemVariant::MlKem1024, KemVariant::Kyber1024);

        let (pk768, sk768) = generate_kyber768_keypair().unwrap();
        let (ssk_enc, ct768) = encapsulate(&pk768).unwrap();
        let ssk_dec = decapsulate(&sk768, &ct768).unwrap();
        assert_eq!(ssk_enc, ssk_dec);

        for variant in [
            KemVariant::MlKem512,
            KemVariant::MlKem768,
            KemVariant::MlKem1024,
        ] {
            let (pk, sk) = generate_keypair(variant).unwrap();
            let (ss1, ct) = encapsulate(&pk).unwrap();
            let ss2 = decapsulate(&sk, &ct).unwrap();
            assert_eq!(ss1, ss2);
        }
    }

    #[test]
    fn test_deterministic_kats_redacted_debug_ct_eq_and_zeroize() {
        let d = [0x12u8; 32];
        let z = [0x34u8; 32];
        let m = [0x56u8; 32];
        for variant in [
            KemVariant::MlKem512,
            KemVariant::MlKem768,
            KemVariant::MlKem1024,
        ] {
            let (pk1, mut sk1) = keygen_from_seed(variant, &d, &z).unwrap();
            let (pk2, sk2) = keygen_from_seed(variant, &d, &z).unwrap();
            assert_eq!(pk1, pk2);
            assert!(bool::from(sk1.ct_eq(&sk2)));

            let (mut ss1, ct1) = encapsulate_from_seed(&pk1, &m).unwrap();
            let (ss2, ct2) = encapsulate_from_seed(&pk2, &m).unwrap();
            assert_eq!(ct1, ct2);
            assert!(bool::from(ss1.ct_eq(&ss2)));
            assert_eq!(ss1, ss2);
            assert_eq!(ss1, decapsulate(&sk1, &ct1).unwrap());

            let sk_hex = hex::encode(&sk1.as_bytes()[..16]);
            let ss_hex = hex::encode(&ss1.0[..16]);
            assert!(format!("{sk1:?}").contains("REDACTED"));
            assert!(format!("{ss1:?}").contains("REDACTED"));
            assert!(!format!("{sk1:?}").contains(&sk_hex));
            assert!(!format!("{ss1:?}").contains(&ss_hex));

            sk1.zeroize();
            ss1.zeroize();
            assert!(sk1.as_bytes().iter().all(|&b| b == 0));
            assert_eq!(ss1.0, [0u8; 32]);
        }
    }
}
