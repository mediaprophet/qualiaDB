// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `crypto` compatibility facade over `qualia-crypto`, preserving 100% of
//! `qualia_core_db::crypto::*` paths while keeping host-coupled adapters local.

#[cfg(not(target_arch = "wasm32"))]
mod managed_signing;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod mldsa_legacy_tests;

#[cfg(feature = "zk-culling")]
pub use qualia_crypto::bbs_plus;
#[cfg(feature = "zk-culling")]
pub use qualia_crypto::deontic_circuit;
pub use qualia_crypto::fiduciary_crypto;
#[cfg(feature = "pq-kem")]
pub use qualia_crypto::pq_kem_shim;
pub use qualia_crypto::pq_sd;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub use qualia_crypto::sanctuary_audit;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub use qualia_crypto::sanctuary_audit_dag;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub use qualia_crypto::sanctuary_crypto;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "sanctuary-crypto")]
pub use qualia_crypto::sanctuary_keychain;
#[cfg(feature = "zk-culling")]
pub use qualia_crypto::zk_culling;
pub use qualia_crypto::zk_pq;
#[cfg(feature = "zk-culling")]
pub use qualia_crypto::zk_predicates;
pub use qualia_crypto::zk_proofs;
pub use qualia_crypto::zk_trait;

pub mod network {
    pub use qualia_crypto::network::{
        aead, authority, chunks, digest, dual_sign, ed25519, entropy, errors, fill_os, finished,
        handshake, hardware, hpke_pq, hybrid_kem, kdf, kem, key_provider, malformed, minima,
        mldsa, mldsa87, object_stream, pq_handshake, qecp, rotation, schedule, secret_lease,
        share_encoding, signing_profile, slh_dsa, threshold_pq, transcript, types, x25519,
        AlgorithmSpec, CryptoError, EphemeralKeyLease, HardwareBackend, KeyEpoch, KeyPurpose,
        ProviderGrant, RecoveredPossession, RotationState, SoftwareBackend,
    };
    #[cfg(feature = "pqc-fndsa")]
    pub use qualia_crypto::network::fn_dsa;
    #[cfg(feature = "pqc-hqc")]
    pub use qualia_crypto::network::hqc_kem;
    #[cfg(feature = "pqc-stateful-hbs")]
    pub use qualia_crypto::network::stateful_hbs;

    pub mod cose {
        pub use qualia_crypto::network::cose::{
            decode_binding, decode_pair, encode_binding, encode_pair, sig_structure_into,
            verify_pair, Binding, KeyIds, PairedPublicKeys, PairSignatures, ParsedPair, PqCoseAlg,
            PqCoseHpkeEnvelope, PqCoseSign1, PqCoseSigningKey, PqCoseVerifyingKey, VerifiedPair,
            VerifiedPqCoseSign1, Workspace, ED25519, EXTERNAL_AAD, MAX_AUDIENCE_BYTES,
            MAX_BINDING_BYTES, MAX_ENVELOPE_BYTES, MAX_PROTECTED_BYTES, MAX_PURPOSE_BYTES,
            MAX_SIG_STRUCTURE_BYTES, ML_DSA_65, PROFILE, SCHEMA_VERSION,
        };
        #[cfg(not(target_arch = "wasm32"))]
        pub use crate::crypto::managed_signing::sign_pair;
        pub(crate) use qualia_crypto::network::cose::{sign_pair_raw, SigningKeys};
    }
}

pub mod verifiable_credential {
    pub use qualia_crypto::verifiable_credential::*;

    /// Verify as [`verify`], and additionally reject the credential if its issuer is an
    /// ungrounded artificial agent in `index` (agency.n3 G1' — no human Principal behind it).
    pub fn verify_grounded(
        credential: &Credential,
        issuer_key: &ed25519_dalek::VerifyingKey,
        signature: &ed25519_dalek::Signature,
        now: u32,
        index: &crate::indexing::QuinIndex,
    ) -> Result<(), VcError> {
        if crate::agent::is_ungrounded_agency(index, credential.issuer) {
            return Err(VcError::UngroundedIssuer);
        }
        verify(credential, issuer_key, signature, now)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::agent::{A_ARTIFICIAL_AGENT, P_OPERATED_BY, P_RDF_TYPE};
        use crate::indexing::QuinIndex;
        use crate::{q_hash, NQuin};
        use ed25519_dalek::SigningKey;

        #[test]
        fn ungrounded_ai_issuer_is_rejected_but_grounded_one_is_accepted() {
            let sk = SigningKey::from_bytes(&[7u8; 32]);
            let c = Credential {
                issuer: q_hash("did:example:issuer"),
                subject: q_hash("did:example:alice"),
                issued_at: 1_000,
                valid_until: 2_000,
                claims: vec![NQuin {
                    subject: q_hash("did:example:alice"),
                    predicate: q_hash("https://ns.webcivics.net/capability/heldBy"),
                    object: q_hash("cap:FluidDynamics"),
                    context: 0,
                    metadata: 0,
                    parity: 0,
                }],
            };
            let sig = issue(&sk, &c);

            let ungrounded = QuinIndex::from_slice(&[NQuin {
                subject: c.issuer,
                predicate: P_RDF_TYPE,
                object: A_ARTIFICIAL_AGENT,
                context: 0,
                metadata: 0,
                parity: 0,
            }]);
            assert_eq!(
                verify_grounded(&c, &sk.verifying_key(), &sig, 1_500, &ungrounded),
                Err(VcError::UngroundedIssuer)
            );

            let human = q_hash("did:example:tim");
            let grounded = QuinIndex::from_slice(&[
                NQuin {
                    subject: c.issuer,
                    predicate: P_RDF_TYPE,
                    object: A_ARTIFICIAL_AGENT,
                    context: 0,
                    metadata: 0,
                    parity: 0,
                },
                NQuin {
                    subject: c.issuer,
                    predicate: P_OPERATED_BY,
                    object: human,
                    context: 0,
                    metadata: 0,
                    parity: 0,
                },
            ]);
            assert_eq!(
                verify_grounded(&c, &sk.verifying_key(), &sig, 1_500, &grounded),
                Ok(())
            );
        }
    }
}
