//! Low-level FIPS 203 (`fips203`) parameter-set bindings for ML-KEM-512/768/1024.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};

use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{
    ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN, ML_KEM_1024_SK_LEN, ML_KEM_512_CT_LEN,
    ML_KEM_512_PK_LEN, ML_KEM_512_SK_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_PK_LEN,
    ML_KEM_768_SK_LEN, ML_KEM_SS_LEN,
};

macro_rules! define_variant_ops {
    (
        $fips_mod:ident,
        $pk_len:ident,
        $sk_len:ident,
        $ct_len:ident,
        $dk_pke_len:expr,
        $gen_fn:ident,
        $seed_fn:ident,
        $val_ek_fn:ident,
        $val_dk_fn:ident,
        $val_ct_fn:ident,
        $extract_ek_fn:ident,
        $enc_fn:ident,
        $enc_det_fn:ident,
        $dec_fn:ident
    ) => {
        const _: () = assert!($dk_pke_len + $pk_len + 64 == $sk_len);
        const _: () = assert!($pk_len == fips203::$fips_mod::EK_LEN);
        const _: () = assert!($sk_len == fips203::$fips_mod::DK_LEN);
        const _: () = assert!($ct_len == fips203::$fips_mod::CT_LEN);

        pub(super) fn $gen_fn() -> Result<([u8; $sk_len], [u8; $pk_len]), CryptoError> {
            let (ek, dk) =
                fips203::$fips_mod::KG::try_keygen().map_err(|_| CryptoError::CryptoFailure)?;
            Ok((dk.into_bytes(), ek.into_bytes()))
        }

        pub(super) fn $seed_fn(d: &[u8; 32], z: &[u8; 32]) -> ([u8; $sk_len], [u8; $pk_len]) {
            let (ek, dk) = fips203::$fips_mod::KG::keygen_from_seed(*d, *z);
            (dk.into_bytes(), ek.into_bytes())
        }

        pub(super) fn $val_ek_fn(pk: &[u8; $pk_len]) -> Result<(), CryptoError> {
            let _ek = fips203::$fips_mod::EncapsKey::try_from_bytes(*pk)
                .map_err(|_| CryptoError::Malformed)?;
            Ok(())
        }

        pub(super) fn $val_dk_fn(sk: &[u8; $sk_len]) -> Result<(), CryptoError> {
            let _dk = fips203::$fips_mod::DecapsKey::try_from_bytes(*sk)
                .map_err(|_| CryptoError::Malformed)?;
            Ok(())
        }

        pub(super) fn $val_ct_fn(ct: &[u8; $ct_len]) -> Result<(), CryptoError> {
            let _ct = fips203::$fips_mod::CipherText::try_from_bytes(*ct)
                .map_err(|_| CryptoError::Malformed)?;
            Ok(())
        }

        pub(super) fn $extract_ek_fn(sk: &[u8; $sk_len]) -> Result<[u8; $pk_len], CryptoError> {
            // Validates embedded ek modulus and H(ek) hash inside dk before slicing.
            let _dk = fips203::$fips_mod::DecapsKey::try_from_bytes(*sk)
                .map_err(|_| CryptoError::CryptoFailure)?;
            let mut ek = [0u8; $pk_len];
            ek.copy_from_slice(&sk[$dk_pke_len..($dk_pke_len + $pk_len)]);
            Ok(ek)
        }

        pub(super) fn $enc_fn(
            pk: &[u8; $pk_len],
        ) -> Result<([u8; ML_KEM_SS_LEN], [u8; $ct_len]), CryptoError> {
            let ek = fips203::$fips_mod::EncapsKey::try_from_bytes(*pk)
                .map_err(|_| CryptoError::CryptoFailure)?;
            let (ss, ct) = ek.try_encaps().map_err(|_| CryptoError::CryptoFailure)?;
            Ok((ss.into_bytes(), ct.into_bytes()))
        }

        pub(super) fn $enc_det_fn(
            pk: &[u8; $pk_len],
            m: &[u8; 32],
        ) -> Result<([u8; ML_KEM_SS_LEN], [u8; $ct_len]), CryptoError> {
            let ek = fips203::$fips_mod::EncapsKey::try_from_bytes(*pk)
                .map_err(|_| CryptoError::CryptoFailure)?;
            let (ss, ct) = ek.encaps_from_seed(m);
            Ok((ss.into_bytes(), ct.into_bytes()))
        }

        pub(super) fn $dec_fn(
            sk: &[u8; $sk_len],
            ct: &[u8; $ct_len],
        ) -> Result<[u8; ML_KEM_SS_LEN], CryptoError> {
            let dk = fips203::$fips_mod::DecapsKey::try_from_bytes(*sk)
                .map_err(|_| CryptoError::CryptoFailure)?;
            let ct_val = fips203::$fips_mod::CipherText::try_from_bytes(*ct)
                .map_err(|_| CryptoError::CryptoFailure)?;
            let ss = dk
                .try_decaps(&ct_val)
                .map_err(|_| CryptoError::CryptoFailure)?;
            Ok(ss.into_bytes())
        }
    };
}

#[cfg(feature = "pqc-ml-kem-512")]
define_variant_ops!(
    ml_kem_512,
    ML_KEM_512_PK_LEN,
    ML_KEM_512_SK_LEN,
    ML_KEM_512_CT_LEN,
    768,
    generate_512,
    from_seed_512,
    validate_ek_512,
    validate_dk_512,
    validate_ct_512,
    extract_ek_512,
    encaps_512,
    encaps_det_512,
    decaps_512
);

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn generate_512() -> Result<([u8; ML_KEM_512_SK_LEN], [u8; ML_KEM_512_PK_LEN]), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn from_seed_512(_d: &[u8; 32], _z: &[u8; 32]) -> ([u8; ML_KEM_512_SK_LEN], [u8; ML_KEM_512_PK_LEN]) {
    panic!("ML-KEM-512 requires the `pqc-ml-kem-512` Cargo feature");
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn validate_ek_512(_pk: &[u8; ML_KEM_512_PK_LEN]) -> Result<(), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn validate_dk_512(_sk: &[u8; ML_KEM_512_SK_LEN]) -> Result<(), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn validate_ct_512(_ct: &[u8; ML_KEM_512_CT_LEN]) -> Result<(), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn extract_ek_512(_sk: &[u8; ML_KEM_512_SK_LEN]) -> Result<[u8; ML_KEM_512_PK_LEN], CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn encaps_512(_pk: &[u8; ML_KEM_512_PK_LEN]) -> Result<([u8; ML_KEM_SS_LEN], [u8; ML_KEM_512_CT_LEN]), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn encaps_det_512(_pk: &[u8; ML_KEM_512_PK_LEN], _m: &[u8; 32]) -> Result<([u8; ML_KEM_SS_LEN], [u8; ML_KEM_512_CT_LEN]), CryptoError> {
    Err(CryptoError::Unsupported)
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
pub(super) fn decaps_512(_sk: &[u8; ML_KEM_512_SK_LEN], _ct: &[u8; ML_KEM_512_CT_LEN]) -> Result<[u8; ML_KEM_SS_LEN], CryptoError> {
    Err(CryptoError::Unsupported)
}

define_variant_ops!(
    ml_kem_768,
    ML_KEM_768_PK_LEN,
    ML_KEM_768_SK_LEN,
    ML_KEM_768_CT_LEN,
    1152,
    generate_768,
    from_seed_768,
    validate_ek_768,
    validate_dk_768,
    validate_ct_768,
    extract_ek_768,
    encaps_768,
    encaps_det_768,
    decaps_768
);

define_variant_ops!(
    ml_kem_1024,
    ML_KEM_1024_PK_LEN,
    ML_KEM_1024_SK_LEN,
    ML_KEM_1024_CT_LEN,
    1536,
    generate_1024,
    from_seed_1024,
    validate_ek_1024,
    validate_dk_1024,
    validate_ct_1024,
    extract_ek_1024,
    encaps_1024,
    encaps_det_1024,
    decaps_1024
);
