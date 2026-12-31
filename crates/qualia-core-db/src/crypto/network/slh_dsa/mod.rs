//! FIPS 205 Stateless Hash-Based Digital Signature Standard (SLH-DSA) adapter
//! across all 12 parameter sets, pure + `HashSLH-DSA` pre-hash, deterministic
//! KAT hooks, and `.qar`/`.q42` archival root-signing profiles.

pub mod archival;
#[macro_use]
pub mod keys;
#[cfg(feature = "pqc-slh-dsa")]
mod dispatch;
pub mod ops;
pub mod variant;

#[cfg(all(test, feature = "pqc-slh-dsa"))]
mod tests;

pub use archival::{
    seal_archival_root, verify_archival_root, ArchivalRootProfile, ArchivalSealHeader,
};
pub use keys::{
    generate_keypair, keygen, keygen_from_kat_seeds, keygen_from_master_seed, keygen_from_seed,
    keygen_from_seeds, keygen_with_seeds, SlhDsaPublicKey, SlhDsaSecretKey, SlhDsaSignature,
    SLH_DSA_MAX_CTX_LEN, SLH_DSA_MAX_PK_LEN, SLH_DSA_MAX_SK_LEN,
};
pub use ops::{
    hash_sign, hash_sign_deterministic, hash_sign_into, hash_sign_with_addrnd, hash_verify,
    hash_verify_slice, raw_sign_for_kat, raw_verify_for_kat, sign, sign_deterministic,
    sign_hedged, sign_into, sign_prehash, sign_prehash_deterministic, sign_with_addrnd,
    sign_with_mode, verify, verify_prehash, verify_pure, verify_slice,
};
pub use variant::{HashSlhDsaAlg, SlhDsaVariant};

#[cfg(all(test, not(feature = "pqc-slh-dsa")))]
mod disabled_tests {
    use super::*;
    use crate::crypto::network::errors::CryptoError;

    #[test]
    fn slh_dsa_fails_closed_when_feature_disabled() {
        let v = SlhDsaVariant::Sha2_128s;
        let n = v.n();
        assert_eq!(keygen(v), Err(CryptoError::Unsupported));
        assert_eq!(
            keygen_with_seeds(v, &vec![1u8; n], &vec![2u8; n], &vec![3u8; n]),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            keygen_from_master_seed(v, &[4u8; 32]),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            ArchivalRootProfile::generate_keypair(),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            ArchivalRootProfile::QAR_FAST_VERIFICATION_128S.keygen_from_seed(&[5u8; 32]),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            SlhDsaSecretKey::try_from_slice(v, &vec![0x11u8; v.sk_len()]),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            SlhDsaPublicKey::try_from_slice(v, &vec![0x22u8; v.pk_len()]),
            Err(CryptoError::Unsupported)
        );
        let sk = SlhDsaSecretKey::non_zero_for_disabled_test(v);
        let pk = sk.public_key();
        let sig = SlhDsaSignature::try_from_slice(v, &vec![0x33u8; v.sig_len()]).unwrap();
        assert_eq!(sign(v, &sk, b"msg", b"ctx"), Err(CryptoError::Unsupported));
        assert_eq!(
            sign_deterministic(v, &sk, b"msg", b"ctx"),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            verify(v, &pk, b"msg", b"ctx", &sig),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            sign_prehash(v, HashSlhDsaAlg::Sha256, &sk, b"msg", b"ctx"),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            verify_prehash(v, HashSlhDsaAlg::Sha256, &pk, b"msg", b"ctx", &sig),
            Err(CryptoError::Unsupported)
        );
        assert_eq!(
            verify_pure(v, pk.as_bytes(), b"msg", b"ctx", sig.as_bytes()),
            Err(CryptoError::Unsupported)
        );
    }
}
