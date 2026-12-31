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
