//! Opaque-box E2E tests (Tiers 1 & 2) for:
//! - F10: PQ COSE (`COSE_Sign1`, `COSE-HPKE`), W3C Data Integrity PQ suites, deterministic CBOR-LD,
//!   and preserved `ML_DSA_65 + ED25519` paired `COSE_Sign1` + `VcRuntime` + `BbsCredentialRuntime`
//! - F11: M-of-N PQ Threshold Custody (`threshold_pq`) + `key_provider` + `foundation::crdt`
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::HashMap;

use super::{assert_redacted_debug, det_bytes, det_seed, make_test_quin};
use qualia_core_db::crypto::fiduciary_crypto::FiduciaryCrypto;
use qualia_core_db::crypto::network::cose::{
    self, decode_binding, decode_pair, encode_binding, encode_pair, sig_structure_into,
    verify_pair, Binding, KeyIds, PairSignatures, PairedPublicKeys, PqCoseAlg, PqCoseHpkeEnvelope,
    PqCoseSign1, Workspace, ED25519, EXTERNAL_AAD, MAX_BINDING_BYTES, MAX_ENVELOPE_BYTES,
    MAX_SIG_STRUCTURE_BYTES, ML_DSA_65, PROFILE, SCHEMA_VERSION,
};
use qualia_core_db::crypto::network::errors::CryptoError;
use qualia_core_db::crypto::network::key_provider::{
    HardwareBackend, ProviderGrant, SoftwareBackend,
};
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::crypto::network::threshold_pq::{
    ThresholdCustodyPolicy, ThresholdDealer, ThresholdPartialSig, ThresholdShareSecret,
};
use qualia_core_db::crypto::network::types::{
    KeyEpoch, KeyPurpose, ED25519_PK_LEN, ML_DSA_65_PK_LEN,
};
use qualia_core_db::foundation::crdt::{
    CrdtResolver, DelegatedAccess, SuspendedTransaction, SuspendedTransactionQueue,
};
use qualia_core_db::identity::credentials::codecs::{
    CborLdCodec, CredentialCodec, OpenBadgeCodec, PdfCodec,
};
use qualia_core_db::identity::credentials::{
    Credential, CredentialStatus, PqDataIntegrityRuntime, PqProofSuite, StatusResult, VcError,
    VcRuntime,
};

#[cfg(feature = "zk-culling")]
use qualia_core_db::identity::credentials::BbsCredentialRuntime;

#[cfg(not(target_arch = "wasm32"))]
use qualia_core_db::specialized_libs::cryptographic_library::{
    AccessPolicy, AuthenticationMethod, CryptographicLibrary, KeyOperation, PairedSigningRequest,
    SecurityLevel, SigningAccess, SigningControl, TimeRestrictions,
};

// ── Shared Fixture Builders ────────────────────────────────────────────────

fn sample_credential(id_suffix: &str) -> Credential {
    let mut subject = HashMap::new();
    subject.insert("id".to_string(), format!("did:qualia:subject:{id_suffix}"));
    subject.insert("role".to_string(), "steward".to_string());
    subject.insert("jurisdiction".to_string(), "AU-VIC".to_string());
    subject.insert("clearance".to_string(), "2".to_string());
    Credential {
        context: vec![
            "https://www.w3.org/ns/credentials/v2".to_string(),
            "https://qualia.org/ns/governance/v1".to_string(),
        ],
        id: format!("urn:qualia:vc:{id_suffix}"),
        types: vec![
            "VerifiableCredential".to_string(),
            "GovernanceCredential".to_string(),
        ],
        issuer: "did:qualia:issuer:commons-root".to_string(),
        issuance_date: "2026-12-01T00:00:00Z".to_string(),
        credential_subject: subject,
        proof: None,
    }
}

fn valid_grant(purpose: KeyPurpose, controller: u64, deadline_unix: u64) -> ProviderGrant {
    ProviderGrant {
        epoch: KeyEpoch {
            purpose,
            epoch: 3,
            controller,
        },
        cell_epoch: 1,
        authority_generation: 7,
        deadline_unix,
        revoked: false,
    }
}

fn sample_suspended_tx(agreement_id: u64, threshold: u8) -> SuspendedTransaction {
    let quin = make_test_quin(agreement_id, 0x10, 0x20, agreement_id, 1);
    SuspendedTransaction {
        agreement_id,
        threshold,
        collected_signatures: 0,
        registers: [None; 16],
        bytecode_buffer: [None; 64],
        yielded_op: None,
        suspended_quin: quin,
    }
}

// ============================================================================
// F10 — Tier 1: PQ COSE + W3C Data Integrity + CBOR-LD Happy Paths (>= 5)
// ============================================================================

#[test]
fn f10_t1_pq_cose_sign1_mldsa_slhdsa_and_qecp_roundtrip_with_aad() {
    let payload = b"qualia-cose-sign1-payload-v1";
    let aad = b"qualia:cose:external-aad:v1";

    let cases = [
        (PqCoseAlg::MlDsa44, det_seed(1001)),
        (PqCoseAlg::MlDsa65, det_seed(1002)),
        (PqCoseAlg::MlDsa87, det_seed(1003)),
        (PqCoseAlg::SlhDsaSha2_128s, det_seed(1004)),
        (PqCoseAlg::SlhDsaShake256f, det_seed(1005)),
        (PqCoseAlg::Qecp65, det_seed(1006)),
        (PqCoseAlg::Qecp87, det_seed(1007)),
    ];

    // Registered PQ COSE algorithm IDs must be distinct negative integers and never
    // reuse classical-only ECDSA/EdDSA code points (-7, -8, -19, -35, -37, -257).
    let mut seen_ids = Vec::with_capacity(cases.len());
    for (alg, seed) in cases {
        let alg_id = alg.cose_alg_id();
        assert!(alg_id < 0, "PQ COSE alg id must be negative, got {alg_id}");
        assert!(
            ![-7_i64, -8, -19, -35, -37, -257].contains(&alg_id),
            "PQ COSE alg id {alg_id} collided with classical-only COSE ID"
        );
        assert!(
            !seen_ids.contains(&alg_id),
            "duplicate COSE alg id {alg_id}"
        );
        seen_ids.push(alg_id);

        let (sk, pk) = PqCoseSign1::keygen_from_seed(alg, &seed)
            .expect("PQ COSE keygen_from_seed must succeed");
        assert_redacted_debug(&format!("{sk:?}"), &seed);

        let encoded = PqCoseSign1::sign(alg, &sk, payload, aad)
            .expect("PQ COSE_Sign1 sign must succeed");
        let verified = PqCoseSign1::verify(&encoded, &pk, aad)
            .expect("PQ COSE_Sign1 verify must succeed");
        assert_eq!(verified.alg, alg);
        assert_eq!(verified.payload, payload);
    }
}

#[test]
fn f10_t1_cose_hpke_xwing_and_mlkem_recipient_envelope_roundtrip() {
    let plaintext = b"confidential-q42-manifest-key-material";
    let aad = b"cose-hpke:qualia:v1";

    for (alg, seed_tag) in [
        (PqCoseAlg::CoseHpkeXWing, 1010_u64),
        (PqCoseAlg::CoseHpkeMlKem768, 1011_u64),
        (PqCoseAlg::CoseHpkeMlKem1024, 1012_u64),
    ] {
        let (sk_r, pk_r) = PqCoseHpkeEnvelope::keygen_from_seed(alg, &det_seed(seed_tag))
            .expect("COSE-HPKE recipient keygen");
        let (sk_other, _pk_other) =
            PqCoseHpkeEnvelope::keygen_from_seed(alg, &det_seed(seed_tag + 100))
                .expect("other COSE-HPKE keygen");
        assert_redacted_debug(&format!("{sk_r:?}"), &det_seed(seed_tag));

        let envelope = PqCoseHpkeEnvelope::seal(alg, &pk_r, plaintext, aad)
            .expect("COSE-HPKE seal must succeed");
        let recovered = PqCoseHpkeEnvelope::open(&envelope, &sk_r, aad)
            .expect("COSE-HPKE open with matching recipient sk must succeed");
        assert_eq!(recovered.as_slice(), plaintext);

        assert!(
            PqCoseHpkeEnvelope::open(&envelope, &sk_other, aad).is_err(),
            "COSE-HPKE open with wrong recipient secret key must fail closed"
        );
    }
}

#[test]
fn f10_t1_preserved_bounded_cose_pair_binding_and_verify() {
    let ml_pk = [0x11_u8; ML_DSA_65_PK_LEN];
    let ed_pk = [0x22_u8; ED25519_PK_LEN];
    let keys = PairedPublicKeys {
        ml_dsa_65: &ml_pk,
        ed25519: &ed_pk,
    };
    let digest = [0x42_u8; 48];
    let binding = Binding {
        descriptor_digest: &digest,
        key_ids: keys.key_ids(),
        controller_epoch: 12,
        purpose: b"publication",
        audience: b"commons",
    };

    let mut binding_buf = [0u8; MAX_BINDING_BYTES];
    let n = encode_binding(&binding, &mut binding_buf).expect("encode_binding");
    let decoded = decode_binding(&binding_buf[..n]).expect("decode_binding");
    assert_eq!(decoded, binding);
    assert_eq!(PROFILE, "qbdl-stream-pq-1");
    assert_eq!(SCHEMA_VERSION, 1);

    let mut sig_struct = [0u8; MAX_SIG_STRUCTURE_BYTES];
    let slen = sig_structure_into(
        ML_DSA_65,
        &binding.key_ids.ml_dsa_65,
        &binding_buf[..n],
        &mut sig_struct,
    )
    .expect("sig_structure_into ML_DSA_65");
    assert!(sig_struct[..slen]
        .windows(EXTERNAL_AAD.len())
        .any(|w| w == EXTERNAL_AAD));

    let slen_ed = sig_structure_into(
        ED25519,
        &binding.key_ids.ed25519,
        &binding_buf[..n],
        &mut sig_struct,
    )
    .expect("sig_structure_into ED25519");
    assert!(slen_ed > EXTERNAL_AAD.len());

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut lib = CryptographicLibrary::new();
        lib.initialize().expect("lib init");
        let (ml_pub, ed_pub) = lib
            .generate_managed_signing_pair("cose_ml", "cose_ed", SecurityLevel::High)
            .expect("generate_managed_signing_pair");
        let policy = |id: &str| AccessPolicy {
            policy_id: id.into(),
            key_id: id.into(),
            allowed_operations: vec![KeyOperation::Sign],
            required_auth: vec![AuthenticationMethod::HardwareToken],
            time_restrictions: TimeRestrictions {
                allowed_hours: vec![],
                allowed_days: vec![],
                start_date: None,
                end_date: None,
            },
            ip_restrictions: vec![],
        };
        lib.install_managed_signing_policy(policy("cose_ml_private"));
        lib.install_managed_signing_policy(policy("cose_ed_private"));

        let ml_arr: [u8; ML_DSA_65_PK_LEN] = ml_pub.key_data.as_slice().try_into().unwrap();
        let ed_arr: [u8; ED25519_PK_LEN] = ed_pub.key_data.as_slice().try_into().unwrap();
        let pub_keys = PairedPublicKeys {
            ml_dsa_65: &ml_arr,
            ed25519: &ed_arr,
        };
        let live_binding = Binding {
            descriptor_digest: &digest,
            key_ids: pub_keys.key_ids(),
            controller_epoch: 5,
            purpose: b"publication",
            audience: b"public",
        };
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 1;
        let clock = || now_unix;
        let control = SigningControl::new(7).expect("SigningControl");
        let req = PairedSigningRequest {
            ml_key_id: "cose_ml_private",
            ed_key_id: "cose_ed_private",
            ml_policy_id: "cose_ml_private",
            ed_policy_id: "cose_ed_private",
            binding: live_binding,
            grant: ProviderGrant {
                epoch: KeyEpoch {
                    purpose: KeyPurpose::ControllerSign,
                    epoch: 5,
                    controller: 42,
                },
                cell_epoch: 1,
                authority_generation: 7,
                deadline_unix: now_unix + 300,
                revoked: false,
            },
            access: SigningAccess {
                authenticated_methods: &[AuthenticationMethod::HardwareToken],
                ip_address: "local",
            },
        };
        let cap = lib
            .begin_paired_signing(req, &control, &clock)
            .expect("begin_paired_signing");
        let mut work = Workspace::new();
        let mut out = [0u8; MAX_ENVELOPE_BYTES];
        let env_len = cose::sign_pair(&live_binding, cap, &mut work, &mut out).expect("sign_pair");
        let verified = verify_pair(&out[..env_len], &live_binding, &pub_keys, &mut work)
            .expect("verify_pair");
        assert_eq!(*verified.binding(), live_binding);
    }
}

#[test]
fn f10_t1_w3c_data_integrity_mldsa_qecp_and_slhdsa_archival_suites() {
    let suites = [
        (PqProofSuite::MlDsaSignature2024, "MlDsaSignature2024", 1020_u64),
        (
            PqProofSuite::QecpHybridSignature2026,
            "QecpHybridSignature2026",
            1021_u64,
        ),
        (
            PqProofSuite::SlhDsaArchivalSignature2026,
            "SlhDsaArchivalSignature2026",
            1022_u64,
        ),
    ];

    for (suite, expected_type, tag) in suites {
        let runtime = PqDataIntegrityRuntime::from_seed(suite, &det_seed(tag))
            .expect("PqDataIntegrityRuntime::from_seed");
        let cred = sample_credential(expected_type);
        let issued = runtime
            .issue(cred, Some("did:qualia:issuer:commons-root#key-1"))
            .expect("issue PQ W3C credential");
        let proof = issued.proof.as_ref().expect("proof attached");
        assert_eq!(proof.proof_type, expected_type);
        assert_eq!(
            runtime.verify_credential(&issued),
            Ok(true),
            "W3C Data Integrity credential verification failed for {expected_type}"
        );
    }
}

#[test]
fn f10_t1_preserved_vc_runtime_and_bbs_credential_runtime() {
    let mut crypto = FiduciaryCrypto::new();
    crypto.generate_key("default".to_string()).unwrap();
    let vc_runtime = VcRuntime::new(crypto);
    let cred = sample_credential("legacy-vc");
    let issued = vc_runtime
        .issue(cred.clone(), Some("default"))
        .expect("VcRuntime::issue");
    assert_eq!(vc_runtime.verify_credential(&issued), Ok(true));

    let pres = vc_runtime
        .present(vec![issued.clone()], Some("default"))
        .expect("VcRuntime::present");
    assert_eq!(vc_runtime.verify_presentation(&pres), Ok(true));
    assert_eq!(vc_runtime.check_status(&issued.id), Ok(StatusResult::Valid));
    vc_runtime.revoke_credential(&issued.id);
    assert_eq!(
        vc_runtime.check_status(&issued.id),
        Ok(StatusResult::Revoked)
    );

    #[cfg(feature = "zk-culling")]
    {
        let bbs = BbsCredentialRuntime::new();
        let bbs_pk = *bbs.public_key();
        let bbs_signed = bbs.issue(cred).expect("BbsCredentialRuntime::issue");
        assert_eq!(bbs.verify_credential(&bbs_signed), Ok(true));
        let nonce = det_bytes(1030, 16);
        let bbs_pres = bbs_signed
            .create_selective_presentation(&bbs_pk, &["role".to_string()], &nonce)
            .expect("BBS selective presentation");
        assert_eq!(
            bbs.verify_selective_presentation(&bbs_pres, &nonce),
            Ok(true)
        );
    }
}

#[test]
fn f10_t1_deterministic_cbor_ld_codec_canonical_and_signature_bound() {
    let cred_a = sample_credential("cbor-ld");
    let mut cred_b = cred_a.clone();

    // Re-insert subject claims in reversed insertion order to prove canonical key sorting.
    cred_b.credential_subject.clear();
    cred_b
        .credential_subject
        .insert("clearance".to_string(), "2".to_string());
    cred_b
        .credential_subject
        .insert("jurisdiction".to_string(), "AU-VIC".to_string());
    cred_b
        .credential_subject
        .insert("role".to_string(), "steward".to_string());
    cred_b
        .credential_subject
        .insert("id".to_string(), "did:qualia:subject:cbor-ld".to_string());

    let codec = CborLdCodec;
    let bytes_a = codec.encode(&cred_a).expect("CBOR-LD encode A");
    let bytes_b = codec.encode(&cred_b).expect("CBOR-LD encode B");
    assert_eq!(
        bytes_a, bytes_b,
        "deterministic CBOR-LD must yield byte-identical output regardless of HashMap order"
    );

    let decoded = codec.decode(&bytes_a).expect("CBOR-LD decode");
    assert_eq!(decoded, cred_a);

    // Bind a QecpHybridSignature2026 proof, round-trip through CBOR-LD, and verify signature.
    let runtime = PqDataIntegrityRuntime::from_seed(
        PqProofSuite::QecpHybridSignature2026,
        &det_seed(1040),
    )
    .expect("QECP DI runtime");
    let signed_cred = runtime.issue(cred_a, Some("key-cbor-ld")).expect("issue");
    let signed_cbor = codec.encode(&signed_cred).expect("encode signed CBOR-LD");
    let decoded_signed = codec.decode(&signed_cbor).expect("decode signed CBOR-LD");
    assert_eq!(runtime.verify_credential(&decoded_signed), Ok(true));

    // Preserved codecs continue to round-trip.
    let ob = OpenBadgeCodec;
    let ob_bytes = ob.encode(&decoded).expect("OpenBadge encode");
    assert_eq!(ob.decode(&ob_bytes).expect("OpenBadge decode").id, decoded.id);
    let pdf = PdfCodec;
    let pdf_bytes = pdf.encode(&decoded).expect("Pdf encode");
    assert_eq!(pdf.decode(&pdf_bytes).expect("Pdf decode").id, decoded.id);
}

// ============================================================================
// F10 — Tier 2: PQ COSE + W3C DI + CBOR-LD Boundary & Negative Tests (>= 5)
// ============================================================================

#[test]
fn f10_t2_classical_only_and_unregistered_cose_alg_rejected_fail_closed() {
    let payload = b"classical-downgrade-probe";
    let aad = b"qualia:cose:external-aad:v1";

    // Classical-only COSE algorithms (ES256=-7, EdDSA=-8, Ed25519=-19, ES384=-35, RS256=-257)
    // and unregistered IDs (0, 42, -9999) MUST be rejected fail-closed.
    for forbidden_id in [-7_i64, -8, -19, -35, -37, -257, 0, 42, -9999] {
        assert!(
            PqCoseAlg::from_cose_alg_id(forbidden_id).is_err(),
            "classical-only or unregistered COSE alg id {forbidden_id} must be rejected"
        );
    }

    // Preserved sig_structure_into also rejects unregistered / classical-only IDs.
    let digest = [0x42_u8; 48];
    let binding = Binding {
        descriptor_digest: &digest,
        key_ids: KeyIds {
            ml_dsa_65: [0x11; 48],
            ed25519: [0x22; 48],
        },
        controller_epoch: 1,
        purpose: b"p",
        audience: b"a",
    };
    let mut buf = [0u8; MAX_BINDING_BYTES];
    let n = encode_binding(&binding, &mut buf).unwrap();
    let mut sig_struct = [0u8; MAX_SIG_STRUCTURE_BYTES];
    assert_eq!(
        sig_structure_into(-7, &binding.key_ids.ed25519, &buf[..n], &mut sig_struct),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        sig_structure_into(-8, &binding.key_ids.ed25519, &buf[..n], &mut sig_struct),
        Err(CryptoError::Unsupported)
    );

    // Synthesize a valid ML-DSA-65 COSE_Sign1 and overwrite its protected alg header to -7 (ES256).
    let (sk, pk) = PqCoseSign1::keygen_from_seed(PqCoseAlg::MlDsa65, &det_seed(1050)).unwrap();
    let mut valid = PqCoseSign1::sign(PqCoseAlg::MlDsa65, &sk, payload, aad).unwrap();
    if let Some(pos) = valid.windows(2).position(|w| w == [0x38, 0x30]) {
        // -49 in CBOR is 0x38 0x30; replace with -7 (0x26 0x00 invalid length or 0x26)
        valid[pos] = 0x26;
        valid[pos + 1] = 0x00;
    }
    assert!(
        PqCoseSign1::verify(&valid, &pk, aad).is_err(),
        "mutated COSE protected alg header must be rejected fail-closed"
    );
}

#[test]
fn f10_t2_tampered_cose_header_payload_aad_and_signature_half_rejected() {
    let payload = b"integrity-critical-governance-record";
    let aad = b"qualia:aad:1";

    let (sk, pk) = PqCoseSign1::keygen_from_seed(PqCoseAlg::Qecp87, &det_seed(1060)).unwrap();
    let envelope = PqCoseSign1::sign(PqCoseAlg::Qecp87, &sk, payload, aad).unwrap();

    // 1. Wrong AAD
    assert!(PqCoseSign1::verify(&envelope, &pk, b"qualia:aad:2").is_err());
    assert!(PqCoseSign1::verify(&envelope, &pk, b"").is_err());

    // 2. Tampered protected header byte (early bytes)
    let mut bad_hdr = envelope.clone();
    bad_hdr[3] ^= 0x01;
    assert!(PqCoseSign1::verify(&bad_hdr, &pk, aad).is_err());

    // 3. Tampered payload byte inside envelope
    let pay_pos = envelope
        .windows(payload.len())
        .position(|w| w == payload)
        .expect("payload slice present");
    let mut bad_pay = envelope.clone();
    bad_pay[pay_pos + 2] ^= 0x80;
    assert!(PqCoseSign1::verify(&bad_pay, &pk, aad).is_err());

    // 4. Tampered ML-DSA signature half (middle of signature) and Ed25519 signature half (tail)
    let mut bad_pq_half = envelope.clone();
    let mid = envelope.len() - 128;
    bad_pq_half[mid] ^= 0x01;
    assert!(
        PqCoseSign1::verify(&bad_pq_half, &pk, aad).is_err(),
        "corrupting PQ half of QECP COSE_Sign1 must fail even if Ed25519 half is intact"
    );

    let mut bad_ed_half = envelope.clone();
    let last = envelope.len() - 1;
    bad_ed_half[last] ^= 0x01;
    assert!(
        PqCoseSign1::verify(&bad_ed_half, &pk, aad).is_err(),
        "corrupting Ed25519 half of QECP COSE_Sign1 must fail even if ML-DSA half is intact"
    );
}

#[test]
fn f10_t2_cose_hpke_tampered_ct_enc_and_wrong_recipient_rejected() {
    let plaintext = b"sealed-secret-vault-blob";
    let aad = b"cose-hpke:aad:v1";
    let (sk_r, pk_r) =
        PqCoseHpkeEnvelope::keygen_from_seed(PqCoseAlg::CoseHpkeXWing, &det_seed(1070)).unwrap();
    let envelope = PqCoseHpkeEnvelope::seal(PqCoseAlg::CoseHpkeXWing, &pk_r, plaintext, aad).unwrap();

    // Wrong AAD
    assert!(PqCoseHpkeEnvelope::open(&envelope, &sk_r, b"wrong-aad").is_err());

    // Flip encapsulated key byte
    let mut bad_enc = envelope.clone();
    let flip_idx = bad_enc.len().min(64) / 2;
    bad_enc[flip_idx] ^= 0x01;
    assert!(PqCoseHpkeEnvelope::open(&bad_enc, &sk_r, aad).is_err());

    // Flip AEAD ciphertext/tag byte
    let mut bad_ct = envelope.clone();
    let last = bad_ct.len() - 1;
    bad_ct[last] ^= 0xFF;
    assert!(PqCoseHpkeEnvelope::open(&bad_ct, &sk_r, aad).is_err());
}

#[test]
fn f10_t2_non_canonical_cbor_ld_indefinite_duplicate_and_trailing_rejected() {
    let codec = CborLdCodec;
    let cred = sample_credential("canon-check");
    let canonical = codec.encode(&cred).expect("canonical encode");

    // 1. Trailing garbage byte after valid CBOR-LD
    let mut trailing = canonical.clone();
    trailing.push(0x00);
    assert!(
        codec.decode(&trailing).is_err(),
        "trailing bytes after CBOR-LD must be rejected"
    );

    // 2. Indefinite-length CBOR map (0xbf ... 0xff)
    let mut indefinite = canonical.clone();
    indefinite[0] = 0xbf;
    indefinite.push(0xff);
    assert!(
        codec.decode(&indefinite).is_err(),
        "indefinite-length CBOR-LD map must be rejected"
    );

    // 3. Non-canonical map key order (two-entry CBOR map {"b": 1, "a": 2} vs sorted {"a": 2, "b": 1})
    let unsorted_cbor_map = [0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02];
    assert!(
        codec.decode(&unsorted_cbor_map).is_err(),
        "unsorted CBOR map keys must be rejected"
    );

    // 4. Preserved COSE binding non-minimal integer, duplicate map key, indefinite map, trailing byte
    let digest = [0x42_u8; 48];
    let binding = Binding {
        descriptor_digest: &digest,
        key_ids: KeyIds {
            ml_dsa_65: [0x11; 48],
            ed25519: [0x22; 48],
        },
        controller_epoch: 0,
        purpose: b"p",
        audience: b"a",
    };
    let mut out = [0u8; MAX_BINDING_BYTES];
    let n = encode_binding(&binding, &mut out).unwrap();

    let mut nonminimal = out[..n].to_vec();
    nonminimal.splice(1..2, [0x18, 0x00]); // key 0 non-minimally encoded
    assert!(decode_binding(&nonminimal).is_err());

    let mut dup_key = out[..n].to_vec();
    dup_key[19] = 0;
    assert!(decode_binding(&dup_key).is_err());

    let mut indef_bind = out[..n].to_vec();
    indef_bind[0] = 0xbf;
    assert!(decode_binding(&indef_bind).is_err());

    let mut trail_bind = out[..n].to_vec();
    trail_bind.push(0x00);
    assert!(decode_binding(&trail_bind).is_err());
}

#[test]
fn f10_t2_w3c_vc_missing_proof_tampered_claim_expired_and_suite_mismatch_rejected() {
    let runtime = PqDataIntegrityRuntime::from_seed(
        PqProofSuite::QecpHybridSignature2026,
        &det_seed(1080),
    )
    .expect("runtime");
    let other_runtime = PqDataIntegrityRuntime::from_seed(
        PqProofSuite::QecpHybridSignature2026,
        &det_seed(1081),
    )
    .expect("other runtime");

    // 1. Unsigned credential -> MissingProof
    let unsigned = sample_credential("unsigned");
    assert_eq!(
        runtime.verify_credential(&unsigned),
        Err(VcError::MissingProof)
    );

    // 2. Tampered claim value
    let issued = runtime.issue(sample_credential("tamper"), Some("k1")).unwrap();
    let mut tampered_claim = issued.clone();
    tampered_claim
        .credential_subject
        .insert("clearance".to_string(), "99".to_string());
    assert!(runtime.verify_credential(&tampered_claim).is_err());

    // 3. Wrong verification key
    assert!(other_runtime.verify_credential(&issued).is_err());

    // 4. Cryptosuite mismatch (re-label QecpHybridSignature2026 as MlDsaSignature2024 or Ed25519Signature2020)
    let mut suite_mismatch = issued.clone();
    if let Some(p) = suite_mismatch.proof.as_mut() {
        p.proof_type = "MlDsaSignature2024".to_string();
    }
    assert!(runtime.verify_credential(&suite_mismatch).is_err());

    let mut classical_suite = issued.clone();
    if let Some(p) = classical_suite.proof.as_mut() {
        p.proof_type = "Ed25519Signature2020".to_string();
    }
    assert!(runtime.verify_credential(&classical_suite).is_err());

    // 5. Expired validity window
    let mut expired_cred = sample_credential("expired");
    expired_cred
        .credential_subject
        .insert("expirationDate".to_string(), "2020-01-01T00:00:00Z".to_string());
    let issued_expired = runtime.issue(expired_cred, Some("k1")).unwrap();
    assert!(
        runtime
            .verify_credential_at(&issued_expired, 1_765_000_000)
            .is_err(),
        "expired credential validity window must fail closed"
    );
}

#[test]
fn f10_t2_truncated_and_oversized_cose_and_cbor_ld_rejected_no_panic() {
    let payload = b"truncation-test";
    let aad = b"aad";
    let (sk, pk) = PqCoseSign1::keygen_from_seed(PqCoseAlg::MlDsa44, &det_seed(1090)).unwrap();
    let cose_bytes = PqCoseSign1::sign(PqCoseAlg::MlDsa44, &sk, payload, aad).unwrap();

    // Empty and sampled truncations must fail cleanly without panic
    assert!(PqCoseSign1::verify(&[], &pk, aad).is_err());
    for cut in [1, 4, 16, 64, cose_bytes.len() / 2, cose_bytes.len() - 1] {
        assert!(
            PqCoseSign1::verify(&cose_bytes[..cut], &pk, aad).is_err(),
            "truncated COSE_Sign1 at {cut} bytes must fail"
        );
    }

    // Oversized / huge claimed CBOR length prefix (0x5b u64::MAX)
    let mut bomb = vec![0xd2, 0x84, 0x5b];
    bomb.extend_from_slice(&u64::MAX.to_be_bytes());
    assert!(PqCoseSign1::verify(&bomb, &pk, aad).is_err());

    // Preserved COSE pair envelope rejects truncated and oversized buffers
    let mut binding_buf = [0u8; MAX_BINDING_BYTES];
    let binding = Binding {
        descriptor_digest: &[0x42; 48],
        key_ids: KeyIds {
            ml_dsa_65: [0x11; 48],
            ed25519: [0x22; 48],
        },
        controller_epoch: 1,
        purpose: b"p",
        audience: b"a",
    };
    let n = encode_binding(&binding, &mut binding_buf).unwrap();
    let mut env = [0u8; MAX_ENVELOPE_BYTES];
    let len = encode_pair(&binding_buf[..n], &PairSignatures::new(), &mut env).unwrap();
    for cut in [0, 1, 16, len / 2, len - 1] {
        assert!(decode_pair(&env[..cut]).is_err());
    }
    let oversized = vec![0u8; MAX_ENVELOPE_BYTES + 1];
    assert_eq!(decode_pair(&oversized).err(), Some(CryptoError::Capacity));

    // CBOR-LD truncation & oversized claim bomb
    let codec = CborLdCodec;
    let cbor_cred = codec.encode(&sample_credential("trunc")).unwrap();
    assert!(codec.decode(&[]).is_err());
    assert!(codec.decode(&cbor_cred[..cbor_cred.len() - 1]).is_err());
    assert!(codec.decode(&bomb).is_err());
}

// ============================================================================
// F11 — Tier 1: M-of-N PQ Threshold Custody + key_provider + crdt.rs (>= 5)
// ============================================================================

#[test]
fn f11_t1_threshold_2of3_and_3of5_policy_share_commitments_and_quorum_verify() {
    let proposal = b"ratify-commons-charter-amendment-042";
    let context = b"qualia:threshold:ratify:v1";

    for (m, n, seed_tag) in [(2_u8, 3_u8, 1100_u64), (3_u8, 5_u8, 1101_u64)] {
        let policy = ThresholdCustodyPolicy::new(m, n, 10)
            .expect("valid M-of-N threshold policy");
        let (group_pk, shares): (_, Vec<ThresholdShareSecret>) =
            ThresholdDealer::deal_from_seed(&policy, &det_seed(seed_tag))
                .expect("deal_from_seed");
        assert_eq!(shares.len(), n as usize);

        for share in &shares {
            assert_redacted_debug(&format!("{share:?}"), &det_seed(seed_tag));
            assert!(
                group_pk.verify_share_commitment(&share.commitment()),
                "Feldman/verifiable share commitment must verify against group pk"
            );
        }

        let mut partial_sigs: Vec<ThresholdPartialSig> = Vec::with_capacity(m as usize);
        for share in shares.iter().take(m as usize) {
            let sig = share
                .sign_partial(proposal, context)
                .expect("sign_partial");
            assert!(
                group_pk.verify_partial_sig(proposal, context, &sig).is_ok(),
                "individual partial signature must verify against group pk"
            );
            partial_sigs.push(sig);
        }

        assert!(
            group_pk
                .verify_quorum(&policy, proposal, context, &partial_sigs)
                .is_ok(),
            "{m}-of-{n} quorum verification must succeed with {m} distinct valid shares"
        );
    }
}

#[test]
fn f11_t1_threshold_2of3_all_distinct_subsets_satisfy_quorum_identically() {
    let policy = ThresholdCustodyPolicy::new(2, 3, 1).expect("2-of-3 policy");
    let (group_pk, shares) =
        ThresholdDealer::deal_from_seed(&policy, &det_seed(1110)).expect("deal");
    let proposal = b"subset-equivalence-proposal";
    let context = b"qualia:threshold:subsets:v1";

    let sig1 = shares[0].sign_partial(proposal, context).unwrap();
    let sig2 = shares[1].sign_partial(proposal, context).unwrap();
    let sig3 = shares[2].sign_partial(proposal, context).unwrap();

    for subset in [
        vec![sig1.clone(), sig2.clone()],
        vec![sig2.clone(), sig3.clone()],
        vec![sig1.clone(), sig3.clone()],
    ] {
        assert!(
            group_pk
                .verify_quorum(&policy, proposal, context, &subset)
                .is_ok(),
            "every 2-of-3 distinct subset must satisfy quorum identically"
        );
    }
}

#[test]
fn f11_t1_key_provider_grant_software_and_hardware_boundary_threshold_signing() {
    let controller = 99_u64;
    let now_unix = 1_765_000_000_u64;
    let grant = valid_grant(KeyPurpose::ControllerSign, controller, now_unix + 600);
    assert_eq!(
        grant.authorize(KeyPurpose::ControllerSign, controller, now_unix, 7),
        Ok(())
    );

    let policy = ThresholdCustodyPolicy::new(2, 3, 3).expect("2-of-3 policy");
    let (group_pk, shares) =
        ThresholdDealer::deal_from_seed(&policy, &det_seed(1120)).expect("deal");
    let proposal = b"key-provider-gated-threshold-tx";
    let context = b"qualia:threshold:provider:v1";

    // SoftwareBackend authorizes live grant and produces valid partial shares
    let sig_a = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[0],
        proposal,
        context,
        now_unix,
        controller,
        7,
    )
    .expect("SoftwareBackend threshold signing under valid grant");
    let sig_b = SoftwareBackend::sign_threshold_share(
        &grant,
        &shares[1],
        proposal,
        context,
        now_unix,
        controller,
        7,
    )
    .expect("SoftwareBackend threshold signing under valid grant (share 2)");
    assert!(group_pk
        .verify_quorum(&policy, proposal, context, &[sig_a, sig_b])
        .is_ok());

    // HardwareBackend must fail closed with PlatformUnsupported when no hardware enclave exists
    // (no silent fallback to software across the HardwareBackend boundary).
    assert_eq!(
        HardwareBackend::sign_threshold_share(
            &grant,
            &shares[0],
            proposal,
            context,
            now_unix,
            controller,
            7,
        ),
        Err(CryptoError::PlatformUnsupported)
    );
}

#[test]
fn f11_t1_crdt_suspended_transaction_queue_pq_quorum_wakeup() {
    let agreement_id = 0x55AA_1234_5678_9ABC_u64;
    let policy = ThresholdCustodyPolicy::new(2, 3, 1).expect("2-of-3 policy");
    let (group_pk, shares) =
        ThresholdDealer::deal_from_seed(&policy, &det_seed(1130)).expect("deal");

    let mut queue = SuspendedTransactionQueue::new();
    let mut tx = sample_suspended_tx(agreement_id, 2);
    tx.registers[0] = Some(0xDEAD_BEEF);
    queue.push(tx).expect("push into empty queue");

    let proposal = agreement_id.to_be_bytes();
    let context = b"qualia:crdt:ratify:v1";
    let share_sig_1 = shares[0].sign_partial(&proposal, context).unwrap();
    let share_sig_2 = shares[1].sign_partial(&proposal, context).unwrap();

    // First valid PQ consensus token: transaction MUST remain suspended.
    let token_1 = share_sig_1.to_consensus_quin(agreement_id);
    assert!(token_1.verify_ecc_parity());
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, context, &token_1, &share_sig_1)
            .expect("first valid PQ token accepted")
            .is_none(),
        "transaction must remain suspended after 1 of 2 required shares"
    );

    // Second distinct valid PQ consensus token: transaction wakes and preserves state.
    let token_2 = share_sig_2.to_consensus_quin(agreement_id);
    assert!(token_2.verify_ecc_parity());
    let resumed = queue
        .apply_pq_consensus_token(&group_pk, &policy, context, &token_2, &share_sig_2)
        .expect("second distinct valid PQ token accepted")
        .expect("transaction must wake up when M=2 quorum is reached");
    assert_eq!(resumed.agreement_id, agreement_id);
    assert_eq!(resumed.collected_signatures, 2);
    assert_eq!(resumed.registers[0], Some(0xDEAD_BEEF));
}

#[test]
fn f11_t1_crdt_delegated_access_pq_proof_exact_and_global_context_bounds() {
    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(1140), b"guardianship");
    let principal_did = det_seed(1141);
    let delegate_did = det_seed(1142);
    let expiry = 2_000_000_000_u64;

    // Exact context-bound delegation
    let exact_grant = DelegatedAccess::sign_pq(
        &sk,
        principal_did,
        delegate_did,
        42_u64,
        expiry,
    )
    .expect("DelegatedAccess::sign_pq exact");
    assert!(
        CrdtResolver::verify_delegation_pq(&exact_grant, &pk, 42, expiry),
        "exact context bound at expiration boundary must verify"
    );

    // Global context-bound (context_bound == 0) permits any target context
    let global_grant = DelegatedAccess::sign_pq(
        &sk,
        principal_did,
        delegate_did,
        0_u64,
        expiry,
    )
    .expect("DelegatedAccess::sign_pq global");
    assert!(
        CrdtResolver::verify_delegation_pq(&global_grant, &pk, 999, expiry - 1),
        "global context_bound==0 within expiry must verify"
    );
}

#[test]
fn f11_t1_threshold_custody_epoch_rotation_and_redacted_debug() {
    let policy_e1 = ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let policy_e2 = ThresholdCustodyPolicy::new(2, 3, 2).unwrap();
    let seed_e1 = det_seed(1150);
    let seed_e2 = det_seed(1151);
    let (pk_e1, shares_e1) = ThresholdDealer::deal_from_seed(&policy_e1, &seed_e1).unwrap();
    let (pk_e2, shares_e2) = ThresholdDealer::deal_from_seed(&policy_e2, &seed_e2).unwrap();
    assert_ne!(pk_e1, pk_e2);
    assert_redacted_debug(&format!("{:?}", shares_e2[0]), &seed_e2);

    let msg = b"epoch-bound-governance-action";
    let ctx = b"qualia:threshold:epoch:v1";
    let s1 = shares_e2[0].sign_partial(msg, ctx).unwrap();
    let s2 = shares_e2[2].sign_partial(msg, ctx).unwrap();
    assert!(pk_e2.verify_quorum(&policy_e2, msg, ctx, &[s1, s2]).is_ok());

    // Old epoch shares still verify under epoch 1 policy/pk, not under epoch 2.
    let old_s1 = shares_e1[0].sign_partial(msg, ctx).unwrap();
    let old_s2 = shares_e1[1].sign_partial(msg, ctx).unwrap();
    assert!(pk_e1
        .verify_quorum(&policy_e1, msg, ctx, &[old_s1.clone(), old_s2.clone()])
        .is_ok());
    assert!(pk_e2
        .verify_quorum(&policy_e2, msg, ctx, &[old_s1, old_s2])
        .is_err());
}

// ============================================================================
// F11 — Tier 2: M-of-N PQ Threshold + crdt.rs Boundary & Negative Tests (>= 5)
// ============================================================================

#[test]
fn f11_t2_insufficient_shares_m_minus_1_and_empty_fail_closed() {
    let proposal = b"insufficient-quorum-test";
    let context = b"qualia:threshold:ctx";

    // 2-of-3 with 0 or 1 share must fail
    let policy_2_3 = ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let (pk_2_3, shares_2_3) =
        ThresholdDealer::deal_from_seed(&policy_2_3, &det_seed(1160)).unwrap();
    let s1 = shares_2_3[0].sign_partial(proposal, context).unwrap();
    assert!(pk_2_3.verify_quorum(&policy_2_3, proposal, context, &[]).is_err());
    assert!(pk_2_3
        .verify_quorum(&policy_2_3, proposal, context, &[s1])
        .is_err());

    // 3-of-5 with 2 shares (M - 1) must fail
    let policy_3_5 = ThresholdCustodyPolicy::new(3, 5, 1).unwrap();
    let (pk_3_5, shares_3_5) =
        ThresholdDealer::deal_from_seed(&policy_3_5, &det_seed(1161)).unwrap();
    let t1 = shares_3_5[0].sign_partial(proposal, context).unwrap();
    let t2 = shares_3_5[1].sign_partial(proposal, context).unwrap();
    assert!(pk_3_5
        .verify_quorum(&policy_3_5, proposal, context, &[t1, t2])
        .is_err());
}

#[test]
fn f11_t2_duplicate_signer_attack_rejected_and_queue_stays_suspended() {
    let policy = ThresholdCustodyPolicy::new(2, 3, 1).unwrap();
    let (group_pk, shares) = ThresholdDealer::deal_from_seed(&policy, &det_seed(1170)).unwrap();
    let agreement_id = 0xCAFE_BABE_0001_u64;
    let proposal = agreement_id.to_be_bytes();
    let context = b"qualia:threshold:dup:v1";

    // Signer #1 produces two signatures (identical replay AND fresh hedged/distinct signature)
    let sig1_first = shares[0].sign_partial(&proposal, context).unwrap();
    let sig1_second = shares[0].sign_partial(&proposal, context).unwrap();

    // 1. Direct quorum check MUST reject duplicate signer ID
    assert!(
        group_pk
            .verify_quorum(&policy, &proposal, context, &[sig1_first.clone(), sig1_first.clone()])
            .is_err(),
        "identical duplicate share from signer 1 must not satisfy M=2 quorum"
    );
    assert!(
        group_pk
            .verify_quorum(&policy, &proposal, context, &[sig1_first.clone(), sig1_second.clone()])
            .is_err(),
        "two distinct signatures from the SAME signer 1 must not satisfy M=2 quorum"
    );

    // 2. SuspendedTransactionQueue MUST reject duplicate signer token & keep tx suspended
    let mut queue = SuspendedTransactionQueue::new();
    queue.push(sample_suspended_tx(agreement_id, 2)).unwrap();
    let token_1 = sig1_first.to_consensus_quin(agreement_id);
    assert!(queue
        .apply_pq_consensus_token(&group_pk, &policy, context, &token_1, &sig1_first)
        .unwrap()
        .is_none());

    let token_1_dup = sig1_second.to_consensus_quin(agreement_id);
    assert!(
        queue
            .apply_pq_consensus_token(&group_pk, &policy, context, &token_1_dup, &sig1_second)
            .is_err(),
        "SuspendedTransactionQueue must reject duplicate signer vote"
    );
}

#[test]
fn f11_t2_forged_wrong_epoch_mismatched_context_and_tampered_share_rejected() {
    let policy = ThresholdCustodyPolicy::new(2, 3, 5).unwrap();
    let (group_pk, shares) = ThresholdDealer::deal_from_seed(&policy, &det_seed(1180)).unwrap();
    let (other_pk, other_shares) =
        ThresholdDealer::deal_from_seed(&policy, &det_seed(1181)).unwrap();
    let _ = other_pk;

    let proposal = b"proposal-A";
    let context = b"ctx-A";

    let sig1 = shares[0].sign_partial(proposal, context).unwrap();
    let sig2 = shares[1].sign_partial(proposal, context).unwrap();

    // Wrong proposal or wrong context
    assert!(group_pk
        .verify_quorum(&policy, b"proposal-B", context, &[sig1.clone(), sig2.clone()])
        .is_err());
    assert!(group_pk
        .verify_quorum(&policy, proposal, b"ctx-B", &[sig1.clone(), sig2.clone()])
        .is_err());

    // Wrong-policy / wrong-epoch share mixed in
    let wrong_group_sig = other_shares[1].sign_partial(proposal, context).unwrap();
    assert!(group_pk
        .verify_quorum(&policy, proposal, context, &[sig1.clone(), wrong_group_sig])
        .is_err());

    // Tampered partial signature bytes
    let mut tampered = sig2.clone();
    tampered.corrupt_for_test();
    assert!(group_pk
        .verify_quorum(&policy, proposal, context, &[sig1, tampered])
        .is_err());
}

#[test]
fn f11_t2_key_provider_revoked_expired_stale_gen_and_wrong_purpose_rejected() {
    let controller = 77_u64;
    let now_unix = 1_765_000_000_u64;
    let policy = ThresholdCustodyPolicy::new(2, 3, 3).unwrap();
    let (_, shares) = ThresholdDealer::deal_from_seed(&policy, &det_seed(1190)).unwrap();
    let proposal = b"grant-gate-check";
    let context = b"ctx";

    let mut revoked = valid_grant(KeyPurpose::ControllerSign, controller, now_unix + 60);
    revoked.revoked = true;
    assert_eq!(
        SoftwareBackend::sign_threshold_share(
            &revoked, &shares[0], proposal, context, now_unix, controller, 7
        ),
        Err(CryptoError::Revoked)
    );

    let expired = valid_grant(KeyPurpose::ControllerSign, controller, now_unix);
    assert_eq!(
        SoftwareBackend::sign_threshold_share(
            &expired, &shares[0], proposal, context, now_unix, controller, 7
        ),
        Err(CryptoError::Expired)
    );

    let wrong_purpose = valid_grant(KeyPurpose::RouteUpdate, controller, now_unix + 60);
    assert_eq!(
        SoftwareBackend::sign_threshold_share(
            &wrong_purpose,
            &shares[0],
            proposal,
            context,
            now_unix,
            controller,
            7
        ),
        Err(CryptoError::Unauthorized)
    );

    let live = valid_grant(KeyPurpose::ControllerSign, controller, now_unix + 60);
    assert_eq!(
        SoftwareBackend::sign_threshold_share(
            &live,
            &shares[0],
            proposal,
            context,
            now_unix,
            controller + 1,
            7
        ),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        SoftwareBackend::sign_threshold_share(
            &live, &shares[0], proposal, context, now_unix, controller, 8
        ),
        Err(CryptoError::StaleGeneration)
    );
}

#[test]
fn f11_t2_invalid_threshold_configurations_zero_or_m_gt_n_rejected() {
    assert!(ThresholdCustodyPolicy::new(0, 3, 1).is_err());
    assert!(ThresholdCustodyPolicy::new(0, 0, 1).is_err());
    assert!(ThresholdCustodyPolicy::new(1, 0, 1).is_err());
    assert!(ThresholdCustodyPolicy::new(4, 3, 1).is_err());
    assert!(ThresholdCustodyPolicy::new(255, 254, 1).is_err());
}

#[test]
fn f11_t2_suspended_queue_32_slot_capacity_and_expired_or_oob_delegation_rejected() {
    // 1. SuspendedTransactionQueue fixed 32-slot capacity boundary
    let mut queue = SuspendedTransactionQueue::new();
    for i in 1_u64..=32 {
        assert!(
            queue.push(sample_suspended_tx(i, 2)).is_ok(),
            "slot {i}/32 push must succeed"
        );
    }
    assert!(
        queue.push(sample_suspended_tx(33, 2)).is_err(),
        "33rd push into full 32-slot SuspendedTransactionQueue must fail closed"
    );

    // 2. DelegatedAccess expired, out-of-bounds context, and tampered PQ proof fail closed
    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&det_seed(1195), b"delegation-neg");
    let (_, wrong_pk) =
        QecpSecretKey87::derive_from_master_seed(&det_seed(1196), b"delegation-wrong");
    let principal = det_seed(1197);
    let delegate = det_seed(1198);
    let expiry = 1_765_000_100_u64;

    let grant = DelegatedAccess::sign_pq(&sk, principal, delegate, 42, expiry).unwrap();
    assert!(!CrdtResolver::verify_delegation_pq(&grant, &pk, 42, expiry + 1));
    assert!(!CrdtResolver::verify_delegation_pq(&grant, &pk, 43, expiry - 10));
    assert!(!CrdtResolver::verify_delegation_pq(
        &grant,
        &wrong_pk,
        42,
        expiry - 10
    ));

    let mut tampered = grant.clone();
    tampered.proof.mldsa87_sig[0] ^= 0x01;
    assert!(!CrdtResolver::verify_delegation_pq(
        &tampered,
        &pk,
        42,
        expiry - 10
    ));
}
