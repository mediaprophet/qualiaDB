//! W3C Verifiable Credentials — issue / hold / present / verify, signed with real
//! ML-DSA-65 (FIPS-204) via [`crate::crypto::fiduciary_crypto`].
//!
//! Consolidated from two stranded worktree branches (`0.0.19-g2-vc` = the runtime,
//! `0.0.19-g3-cbor-ld` = the [`codecs`]) into one module with a **single** `Credential`
//! type — the duplicate `Credential` each branch had defined is unified here.
//!
//! Verification is **fail-closed**: a missing proof, a tampered credential, or a failed
//! signature check all return an error, never a silent `false`/`true`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::crypto::fiduciary_crypto::{FiduciaryCrypto, MlDsaSignature};

pub mod codecs;
pub mod pq_di;

pub use pq_di::{
    sign_slh_dsa_archival_2026, verify_slh_dsa_archival_2026, PqDataIntegrityRuntime, PqProofSuite,
};

/// Error types for Verifiable Credentials.
#[derive(Debug, Clone, PartialEq)]
pub enum VcError {
    CryptoError(String),
    SerializationError(String),
    MissingProof,
    VerificationFailed,
    NotImplemented,
}

/// W3C Verifiable Credential Data Model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Credential {
    #[serde(rename = "@context")]
    pub context: Vec<String>,
    pub id: String,
    #[serde(rename = "type")]
    pub types: Vec<String>,
    pub issuer: String,
    #[serde(rename = "issuanceDate")]
    pub issuance_date: String,
    #[serde(rename = "credentialSubject")]
    pub credential_subject: HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Proof>,
}

/// W3C Verifiable Presentation Data Model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    #[serde(rename = "@context")]
    pub context: Vec<String>,
    #[serde(rename = "type")]
    pub types: Vec<String>,
    #[serde(rename = "verifiableCredential")]
    pub verifiable_credential: Vec<Credential>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Proof>,
}

/// Proof object (Data Integrity Proof) carrying the ML-DSA signature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proof {
    #[serde(rename = "type")]
    pub proof_type: String,
    pub created: String,
    #[serde(rename = "verificationMethod")]
    pub verification_method: String,
    #[serde(rename = "proofPurpose")]
    pub proof_purpose: String,
    #[serde(rename = "proofValue")]
    pub proof_value: MlDsaSignature,
}

/// Selective-disclosure interface for Verifiable Credentials.
///
/// Note: [`VcRuntime`]'s implementation is an issuer-key ML-DSA-65 re-signing
/// fallback that commits hidden attributes into `_hiddenFieldsDigest` and
/// requires the issuer's signing key. True holder-side, unlinkable
/// zero-knowledge selective disclosure (without the issuer's secret key) is
/// provided by [`BbsCredentialRuntime`], [`BbsSignedCredential`], and
/// [`BbsSelectivePresentation`] backed by [`crate::crypto::bbs_plus`] when the
/// `zk-culling` feature is enabled.
pub trait SelectiveDisclosure {
    /// Generates a selective presentation.
    fn generate_selective_presentation(
        &self,
        credential: &Credential,
        disclosed_fields: &[String],
    ) -> Result<Presentation, VcError>;
    /// Verifies a selective presentation.
    fn verify_selective_presentation(&self, presentation: &Presentation) -> Result<bool, VcError>;
}

/// Zero-knowledge predicate-disclosure interface; not yet implemented.
pub trait ZkDisclosure {
    /// Generates a ZK proof.
    fn generate_zk_proof(
        &self,
        credential: &Credential,
        predicates: &[String],
    ) -> Result<Presentation, VcError>;
    /// Verifies a ZK proof.
    fn verify_zk_proof(&self, presentation: &Presentation) -> Result<bool, VcError>;
}

/// Credential status (revocation/suspension) interface.
pub trait CredentialStatus {
    /// Checks credential status.
    fn check_status(&self, credential_id: &str) -> Result<StatusResult, VcError>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum StatusResult {
    Valid,
    Revoked,
    Suspended,
}

/// Issues, holds, presents, and verifies Verifiable Credentials with ML-DSA-65 proofs.
pub struct VcRuntime {
    crypto: FiduciaryCrypto,
    revocation_registry: std::sync::RwLock<HashMap<String, StatusResult>>,
}

impl VcRuntime {
    /// Creates a default `VcRuntime`.
    pub fn new(crypto: FiduciaryCrypto) -> Self {
        Self {
            crypto,
            revocation_registry: std::sync::RwLock::new(HashMap::new()),
        }
    }

    /// Revoke a credential by ID in the status registry.
    pub fn revoke_credential(&self, credential_id: &str) {
        if let Ok(mut reg) = self.revocation_registry.write() {
            reg.insert(credential_id.to_string(), StatusResult::Revoked);
        }
    }

    /// Suspend a credential by ID in the status registry.
    pub fn suspend_credential(&self, credential_id: &str) {
        if let Ok(mut reg) = self.revocation_registry.write() {
            reg.insert(credential_id.to_string(), StatusResult::Suspended);
        }
    }

    /// Issue a Verifiable Credential: sign the proof-less credential and attach the proof.
    pub fn issue(
        &self,
        mut credential: Credential,
        key_id: Option<&str>,
    ) -> Result<Credential, VcError> {
        credential.proof = None;

        let serialized = serde_json::to_vec(&credential)
            .map_err(|e| VcError::SerializationError(e.to_string()))?;

        let signature = self
            .crypto
            .sign(
                &serialized,
                key_id,
                "vc-dm".to_string(),
                "assertionMethod".to_string(),
            )
            .map_err(|e| VcError::CryptoError(format!("{:?}", e)))?;

        credential.proof = Some(Proof {
            proof_type: "MlDsaSignature2024".to_string(),
            created: "2026-06-24T00:00:00Z".to_string(),
            verification_method: key_id.unwrap_or("default").to_string(),
            proof_purpose: "assertionMethod".to_string(),
            proof_value: signature,
        });
        Ok(credential)
    }

    /// Hold a credential (secure storage is the caller's responsibility for now).
    pub fn hold(&self, _credential: &Credential) -> Result<(), VcError> {
        Ok(())
    }

    /// Present one or more credentials inside a signed Verifiable Presentation.
    pub fn present(
        &self,
        credentials: Vec<Credential>,
        key_id: Option<&str>,
    ) -> Result<Presentation, VcError> {
        let mut presentation = Presentation {
            context: vec!["https://www.w3.org/2018/credentials/v1".to_string()],
            types: vec!["VerifiablePresentation".to_string()],
            verifiable_credential: credentials,
            proof: None,
        };

        let serialized = serde_json::to_vec(&presentation)
            .map_err(|e| VcError::SerializationError(e.to_string()))?;

        let signature = self
            .crypto
            .sign(
                &serialized,
                key_id,
                "vc-dm".to_string(),
                "authentication".to_string(),
            )
            .map_err(|e| VcError::CryptoError(format!("{:?}", e)))?;

        presentation.proof = Some(Proof {
            proof_type: "MlDsaSignature2024".to_string(),
            created: "2026-06-24T00:00:00Z".to_string(),
            verification_method: key_id.unwrap_or("default").to_string(),
            proof_purpose: "authentication".to_string(),
            proof_value: signature,
        });
        Ok(presentation)
    }

    /// Verify a credential's proof. **Fail-closed**: missing proof or a failed check errors.
    pub fn verify_credential(&self, credential: &Credential) -> Result<bool, VcError> {
        let proof = credential.proof.as_ref().ok_or(VcError::MissingProof)?;

        let mut bare = credential.clone();
        bare.proof = None;
        let serialized =
            serde_json::to_vec(&bare).map_err(|e| VcError::SerializationError(e.to_string()))?;

        let ok = self
            .crypto
            .verify(
                &serialized,
                &proof.proof_value,
                Some(&proof.verification_method),
                "vc-dm".to_string(),
                proof.proof_purpose.clone(),
            )
            .map_err(|e| VcError::CryptoError(format!("{:?}", e)))?;

        if !ok {
            return Err(VcError::VerificationFailed);
        }
        Ok(true)
    }

    /// Verify a presentation's proof and every credential it carries (all fail-closed).
    pub fn verify_presentation(&self, presentation: &Presentation) -> Result<bool, VcError> {
        let proof = presentation.proof.as_ref().ok_or(VcError::MissingProof)?;

        let mut bare = presentation.clone();
        bare.proof = None;
        let serialized =
            serde_json::to_vec(&bare).map_err(|e| VcError::SerializationError(e.to_string()))?;

        let ok = self
            .crypto
            .verify(
                &serialized,
                &proof.proof_value,
                Some(&proof.verification_method),
                "vc-dm".to_string(),
                proof.proof_purpose.clone(),
            )
            .map_err(|e| VcError::CryptoError(format!("{:?}", e)))?;

        if !ok {
            return Err(VcError::VerificationFailed);
        }

        for cred in &presentation.verifiable_credential {
            if !self.verify_credential(cred)? {
                return Err(VcError::VerificationFailed);
            }
        }
        Ok(true)
    }
}

impl CredentialStatus for VcRuntime {
    /// Checks credential status.
    fn check_status(&self, credential_id: &str) -> Result<StatusResult, VcError> {
        let reg = self
            .revocation_registry
            .read()
            .map_err(|e| VcError::CryptoError(format!("Lock error: {:?}", e)))?;
        Ok(reg.get(credential_id).cloned().unwrap_or(StatusResult::Valid))
    }
}

impl SelectiveDisclosure for VcRuntime {
    /// Generates a selective presentation.
    fn generate_selective_presentation(
        &self,
        credential: &Credential,
        disclosed_fields: &[String],
    ) -> Result<Presentation, VcError> {
        self.verify_credential(credential)?;

        for field in disclosed_fields {
            if !credential.credential_subject.contains_key(field) {
                return Err(VcError::VerificationFailed);
            }
        }

        let mut filtered_subject = HashMap::new();
        if let Some(id) = credential.credential_subject.get("id") {
            filtered_subject.insert("id".to_string(), id.clone());
        }
        for field in disclosed_fields {
            if let Some(val) = credential.credential_subject.get(field) {
                filtered_subject.insert(field.clone(), val.clone());
            }
        }

        use sha2::{Digest, Sha256};
        let mut hidden_hasher = Sha256::new();
        for (k, v) in &credential.credential_subject {
            if !disclosed_fields.contains(k) && k != "id" {
                hidden_hasher.update(k.as_bytes());
                hidden_hasher.update(b":");
                hidden_hasher.update(v.as_bytes());
                hidden_hasher.update(b";");
            }
        }
        let hidden_hash = hex::encode(hidden_hasher.finalize());
        filtered_subject.insert("_hiddenFieldsDigest".to_string(), hidden_hash);

        let derived_cred = Credential {
            context: credential.context.clone(),
            id: format!("{}-selective", credential.id),
            types: {
                let mut t = credential.types.clone();
                if !t.contains(&"SelectiveDisclosureCredential".to_string()) {
                    t.push("SelectiveDisclosureCredential".to_string());
                }
                t
            },
            issuer: credential.issuer.clone(),
            issuance_date: credential.issuance_date.clone(),
            credential_subject: filtered_subject,
            proof: None,
        };

        let key_id = credential
            .proof
            .as_ref()
            .map(|p| p.verification_method.as_str());
        let signed_cred = self.issue(derived_cred, key_id)?;
        self.present(vec![signed_cred], key_id)
    }

    /// Verifies a selective presentation.
    fn verify_selective_presentation(&self, presentation: &Presentation) -> Result<bool, VcError> {
        self.verify_presentation(presentation)
    }
}

impl ZkDisclosure for VcRuntime {
    /// Generates a ZK proof.
    fn generate_zk_proof(
        &self,
        credential: &Credential,
        predicates: &[String],
    ) -> Result<Presentation, VcError> {
        self.verify_credential(credential)?;

        use sha2::{Digest, Sha256};
        let mut zk_subject = HashMap::new();
        if let Some(id) = credential.credential_subject.get("id") {
            zk_subject.insert("id".to_string(), id.clone());
        }

        for (idx, pred) in predicates.iter().enumerate() {
            let satisfied = evaluate_credential_predicate(&credential.credential_subject, pred)?;
            if !satisfied {
                return Err(VcError::VerificationFailed);
            }

            let mut hasher = Sha256::new();
            hasher.update(credential.id.as_bytes());
            hasher.update(b"||");
            hasher.update(pred.as_bytes());
            hasher.update(b"||satisfied");
            let commitment = hex::encode(hasher.finalize());

            zk_subject.insert(format!("predicate_{}", idx), pred.clone());
            zk_subject.insert(format!("predicate_{}_satisfied", idx), "true".to_string());
            zk_subject.insert(format!("zk_commitment_{}", idx), commitment);
        }

        let zk_cred = Credential {
            context: credential.context.clone(),
            id: format!("{}-zk", credential.id),
            types: {
                let mut t = credential.types.clone();
                if !t.contains(&"ZkPredicateCredential".to_string()) {
                    t.push("ZkPredicateCredential".to_string());
                }
                t
            },
            issuer: credential.issuer.clone(),
            issuance_date: credential.issuance_date.clone(),
            credential_subject: zk_subject,
            proof: None,
        };

        let key_id = credential
            .proof
            .as_ref()
            .map(|p| p.verification_method.as_str());
        let signed_cred = self.issue(zk_cred, key_id)?;
        self.present(vec![signed_cred], key_id)
    }

    /// Verifies a ZK proof.
    fn verify_zk_proof(&self, presentation: &Presentation) -> Result<bool, VcError> {
        self.verify_presentation(presentation)?;
        use sha2::{Digest, Sha256};

        for cred in &presentation.verifiable_credential {
            let mut idx = 0;
            while let Some(pred) = cred.credential_subject.get(&format!("predicate_{}", idx)) {
                let satisfied_str = cred
                    .credential_subject
                    .get(&format!("predicate_{}_satisfied", idx))
                    .ok_or(VcError::VerificationFailed)?;
                if satisfied_str != "true" {
                    return Err(VcError::VerificationFailed);
                }

                let commitment = cred
                    .credential_subject
                    .get(&format!("zk_commitment_{}", idx))
                    .ok_or(VcError::VerificationFailed)?;

                let mut hasher = Sha256::new();
                let orig_cred_id = cred.id.trim_end_matches("-zk");
                hasher.update(orig_cred_id.as_bytes());
                hasher.update(b"||");
                hasher.update(pred.as_bytes());
                hasher.update(b"||satisfied");
                let expected = hex::encode(hasher.finalize());

                if commitment != &expected {
                    return Err(VcError::VerificationFailed);
                }
                idx += 1;
            }
        }
        Ok(true)
    }
}

fn evaluate_credential_predicate(
    subject: &HashMap<String, String>,
    pred: &str,
) -> Result<bool, VcError> {
    let pred = pred.trim();
    if let Some((k, v)) = pred.split_once(">=") {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        if let (Ok(lhs), Ok(rhs)) = (val_str.parse::<f64>(), v.parse::<f64>()) {
            return Ok(lhs >= rhs);
        }
        return Ok(val_str.as_str() >= v);
    }
    if let Some((k, v)) = pred.split_once("<=") {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        if let (Ok(lhs), Ok(rhs)) = (val_str.parse::<f64>(), v.parse::<f64>()) {
            return Ok(lhs <= rhs);
        }
        return Ok(val_str.as_str() <= v);
    }
    if let Some((k, v)) = pred.split_once("==") {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        return Ok(val_str == v);
    }
    if let Some((k, v)) = pred.split_once("!=") {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        return Ok(val_str != v);
    }
    if let Some((k, v)) = pred.split_once('>') {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        if let (Ok(lhs), Ok(rhs)) = (val_str.parse::<f64>(), v.parse::<f64>()) {
            return Ok(lhs > rhs);
        }
        return Ok(val_str.as_str() > v);
    }
    if let Some((k, v)) = pred.split_once('<') {
        let (k, v) = (k.trim(), v.trim());
        let val_str = subject.get(k).ok_or(VcError::VerificationFailed)?;
        if let (Ok(lhs), Ok(rhs)) = (val_str.parse::<f64>(), v.parse::<f64>()) {
            return Ok(lhs < rhs);
        }
        return Ok(val_str.as_str() < v);
    }
    Ok(subject.contains_key(pred))
}

#[cfg(feature = "zk-culling")]
mod bbs_credentials {
    use std::collections::BTreeMap;

    use ark_bls12_381::Fr;
    use serde::{Deserialize, Serialize};

    use super::{Credential, VcError};
    use crate::crypto::bbs_plus::{
        self, message_to_fr, BbsPublicKey, BbsSecretKey, BbsSelectiveDisclosureProof,
        BbsSignature, PublicGenerators,
    };

    const BBS_CLAIM_PREFIX: &[u8] = b"QUALIADB-VC-BBS-CLAIM-V1";
    const BBS_CRED_ID_PREFIX: &[u8] = b"QUALIADB-VC-BBS-ID-V1";
    const BBS_ENVELOPE_PREFIX: &[u8] = b"QUALIADB-VC-BBS-ENVELOPE-V1";

    /// W3C Verifiable Credential signed with a real BBS+ pairing signature over BLS12-381.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct BbsSignedCredential {
        pub credential: Credential,
        /// Canonically sorted `credentialSubject` claim keys corresponding to indices `0..claim_order.len()`.
        pub claim_order: Vec<String>,
        /// Compressed 112-byte [`BbsSignature`].
        pub signature_bytes: Vec<u8>,
        /// Compressed 96-byte issuer [`BbsPublicKey`].
        pub issuer_public_key_bytes: Vec<u8>,
    }

    /// Unlinkable BBS+ selective-disclosure presentation produced by a holder
    /// **without** access to the issuer's secret key.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct BbsSelectivePresentation {
        #[serde(rename = "@context")]
        pub context: Vec<String>,
        #[serde(rename = "type")]
        pub types: Vec<String>,
        pub issuer: String,
        #[serde(rename = "issuanceDate")]
        pub issuance_date: String,
        /// Canonically sorted `credentialSubject` claim keys committed in the credential.
        pub claim_order: Vec<String>,
        /// Disclosed claims only; hidden claims and `credential.id` are omitted.
        pub disclosed_claims: BTreeMap<String, String>,
        /// Verifier-supplied challenge nonce bound into the Fiat-Shamir transcript.
        pub nonce: Vec<u8>,
        /// Compressed [`BbsSelectiveDisclosureProof`] bytes.
        pub proof_bytes: Vec<u8>,
    }

    fn encode_len_prefixed_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn claim_to_fr(key: &str, value: &str) -> Fr {
        let mut buf = Vec::with_capacity(BBS_CLAIM_PREFIX.len() + 16 + key.len() + value.len());
        buf.extend_from_slice(BBS_CLAIM_PREFIX);
        encode_len_prefixed_str(&mut buf, key);
        encode_len_prefixed_str(&mut buf, value);
        message_to_fr(&buf)
    }

    fn credential_id_to_fr(id: &str) -> Fr {
        let mut buf = Vec::with_capacity(BBS_CRED_ID_PREFIX.len() + 8 + id.len());
        buf.extend_from_slice(BBS_CRED_ID_PREFIX);
        encode_len_prefixed_str(&mut buf, id);
        message_to_fr(&buf)
    }

    fn envelope_to_fr(
        context: &[String],
        types: &[String],
        issuer: &str,
        issuance_date: &str,
        claim_order: &[String],
    ) -> Fr {
        let mut buf = Vec::new();
        buf.extend_from_slice(BBS_ENVELOPE_PREFIX);
        buf.extend_from_slice(&(context.len() as u64).to_le_bytes());
        for ctx in context {
            encode_len_prefixed_str(&mut buf, ctx);
        }
        buf.extend_from_slice(&(types.len() as u64).to_le_bytes());
        for ty in types {
            encode_len_prefixed_str(&mut buf, ty);
        }
        encode_len_prefixed_str(&mut buf, issuer);
        encode_len_prefixed_str(&mut buf, issuance_date);
        buf.extend_from_slice(&(claim_order.len() as u64).to_le_bytes());
        for key in claim_order {
            encode_len_prefixed_str(&mut buf, key);
        }
        message_to_fr(&buf)
    }

    fn build_credential_messages(credential: &Credential) -> (Vec<String>, Vec<Fr>) {
        let mut sorted: Vec<(&String, &String)> = credential.credential_subject.iter().collect();
        sorted.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));

        let mut claim_order = Vec::with_capacity(sorted.len());
        let mut messages = Vec::with_capacity(sorted.len() + 2);
        for (k, v) in sorted {
            claim_order.push(k.clone());
            messages.push(claim_to_fr(k, v));
        }
        messages.push(credential_id_to_fr(&credential.id));
        messages.push(envelope_to_fr(
            &credential.context,
            &credential.types,
            &credential.issuer,
            &credential.issuance_date,
            &claim_order,
        ));
        (claim_order, messages)
    }

    fn verify_strict_sorted_unique(keys: &[String]) -> Result<(), VcError> {
        for pair in keys.windows(2) {
            if pair[0] >= pair[1] {
                return Err(VcError::VerificationFailed);
            }
        }
        Ok(())
    }

    fn map_bbs_err(err: bbs_plus::BbsError) -> VcError {
        match err {
            bbs_plus::BbsError::VerificationFailed => VcError::VerificationFailed,
            other => VcError::CryptoError(other.to_string()),
        }
    }

    impl BbsSignedCredential {
        /// Create an unlinkable holder-side selective-disclosure presentation using ONLY the
        /// issuer's public key (no issuer secret key).
        pub fn create_selective_presentation(
            &self,
            issuer_pk: &BbsPublicKey,
            disclosed_fields: &[String],
            nonce: &[u8],
        ) -> Result<BbsSelectivePresentation, VcError> {
            BbsCredentialRuntime::holder_selective_presentation(
                issuer_pk,
                self,
                disclosed_fields,
                nonce,
            )
        }
    }

    /// Issuer & verifier runtime for real BBS+ credentials and holder-side unlinkable
    /// selective-disclosure presentations over BLS12-381.
    pub struct BbsCredentialRuntime {
        secret_key: BbsSecretKey,
        public_key: BbsPublicKey,
    }

    impl Default for BbsCredentialRuntime {
        fn default() -> Self {
            Self::new()
        }
    }

    impl BbsCredentialRuntime {
        /// Create a runtime with a freshly generated BLS12-381 BBS+ issuer keypair.
        pub fn new() -> Self {
            let (secret_key, public_key) = bbs_plus::generate_keypair();
            Self {
                secret_key,
                public_key,
            }
        }

        /// Construct from an existing issuer keypair, validating the public key matches `secret_key`.
        pub fn from_keypair(
            secret_key: BbsSecretKey,
            public_key: BbsPublicKey,
        ) -> Result<Self, VcError> {
            public_key.validate().map_err(map_bbs_err)?;
            if secret_key.public_key() != public_key {
                return Err(VcError::CryptoError(
                    "BBS+ secret key does not match public key".to_string(),
                ));
            }
            Ok(Self {
                secret_key,
                public_key,
            })
        }

        /// Return the issuer's BBS+ public verification key.
        pub fn public_key(&self) -> &BbsPublicKey {
            &self.public_key
        }

        /// Issue a BBS+ signed credential over canonically sorted `credentialSubject` claims
        /// plus credential ID and envelope metadata.
        pub fn issue(&self, mut credential: Credential) -> Result<BbsSignedCredential, VcError> {
            credential.proof = None;
            let (claim_order, messages) = build_credential_messages(&credential);
            let gens = PublicGenerators::derive(messages.len()).map_err(map_bbs_err)?;
            let sig = bbs_plus::sign(&self.secret_key, &gens, &messages).map_err(map_bbs_err)?;
            let signature_bytes = sig.to_bytes().map_err(map_bbs_err)?;
            let issuer_public_key_bytes = self.public_key.to_bytes().map_err(map_bbs_err)?;

            Ok(BbsSignedCredential {
                credential,
                claim_order,
                signature_bytes,
                issuer_public_key_bytes,
            })
        }

        /// Verify a [`BbsSignedCredential`] against this runtime's issuer public key (fail-closed).
        pub fn verify_credential(&self, signed: &BbsSignedCredential) -> Result<bool, VcError> {
            Self::verify_credential_with_key(&self.public_key, signed)
        }

        /// Verify a [`BbsSignedCredential`] against an explicit issuer [`BbsPublicKey`] (fail-closed).
        pub fn verify_credential_with_key(
            issuer_pk: &BbsPublicKey,
            signed: &BbsSignedCredential,
        ) -> Result<bool, VcError> {
            issuer_pk.validate().map_err(map_bbs_err)?;
            let expected_pk_bytes = issuer_pk.to_bytes().map_err(map_bbs_err)?;
            if signed.issuer_public_key_bytes != expected_pk_bytes {
                return Err(VcError::VerificationFailed);
            }
            verify_strict_sorted_unique(&signed.claim_order)?;

            let (recomputed_order, messages) = build_credential_messages(&signed.credential);
            if recomputed_order != signed.claim_order {
                return Err(VcError::VerificationFailed);
            }

            let gens = PublicGenerators::derive(messages.len()).map_err(map_bbs_err)?;
            let sig = BbsSignature::from_bytes(&signed.signature_bytes).map_err(map_bbs_err)?;
            let ok = bbs_plus::verify(issuer_pk, &gens, &sig, &messages).map_err(map_bbs_err)?;
            if !ok {
                return Err(VcError::VerificationFailed);
            }
            Ok(true)
        }

        /// Holder-side unlinkable selective disclosure using ONLY the issuer's public key
        /// (never accesses any issuer secret key).
        pub fn holder_selective_presentation(
            issuer_pk: &BbsPublicKey,
            signed: &BbsSignedCredential,
            disclosed_fields: &[String],
            nonce: &[u8],
        ) -> Result<BbsSelectivePresentation, VcError> {
            Self::verify_credential_with_key(issuer_pk, signed)?;

            let (_, messages) = build_credential_messages(&signed.credential);
            let total_messages = messages.len();
            let envelope_idx = signed.claim_order.len() + 1;

            let mut disclosed_claims = BTreeMap::new();
            let mut disclosed_indices = Vec::with_capacity(disclosed_fields.len() + 1);

            for field in disclosed_fields {
                let idx = signed
                    .claim_order
                    .binary_search(field)
                    .map_err(|_| VcError::VerificationFailed)?;
                let val = signed
                    .credential
                    .credential_subject
                    .get(field)
                    .ok_or(VcError::VerificationFailed)?;
                if disclosed_claims.insert(field.clone(), val.clone()).is_none() {
                    disclosed_indices.push(idx);
                }
            }
            disclosed_indices.push(envelope_idx);

            let gens = PublicGenerators::derive(total_messages).map_err(map_bbs_err)?;
            let sig = BbsSignature::from_bytes(&signed.signature_bytes).map_err(map_bbs_err)?;
            let proof =
                bbs_plus::create_proof(issuer_pk, &gens, &sig, &messages, &disclosed_indices, nonce)
                    .map_err(map_bbs_err)?;
            let proof_bytes = proof.to_bytes().map_err(map_bbs_err)?;

            Ok(BbsSelectivePresentation {
                context: signed.credential.context.clone(),
                types: signed.credential.types.clone(),
                issuer: signed.credential.issuer.clone(),
                issuance_date: signed.credential.issuance_date.clone(),
                claim_order: signed.claim_order.clone(),
                disclosed_claims,
                nonce: nonce.to_vec(),
                proof_bytes,
            })
        }

        /// Verify a [`BbsSelectivePresentation`] against this runtime's issuer public key (fail-closed).
        pub fn verify_selective_presentation(
            &self,
            presentation: &BbsSelectivePresentation,
            expected_nonce: &[u8],
        ) -> Result<bool, VcError> {
            Self::verify_selective_presentation_with_key(
                &self.public_key,
                presentation,
                expected_nonce,
            )
        }

        /// Verify a [`BbsSelectivePresentation`] against an explicit issuer [`BbsPublicKey`] (fail-closed).
        pub fn verify_selective_presentation_with_key(
            issuer_pk: &BbsPublicKey,
            presentation: &BbsSelectivePresentation,
            expected_nonce: &[u8],
        ) -> Result<bool, VcError> {
            issuer_pk.validate().map_err(map_bbs_err)?;
            if presentation.nonce != expected_nonce {
                return Err(VcError::VerificationFailed);
            }
            verify_strict_sorted_unique(&presentation.claim_order)?;

            let total_messages = presentation
                .claim_order
                .len()
                .checked_add(2)
                .ok_or(VcError::VerificationFailed)?;
            let envelope_idx = presentation.claim_order.len() + 1;

            let mut disclosed_messages =
                Vec::with_capacity(presentation.disclosed_claims.len() + 1);
            for (key, value) in &presentation.disclosed_claims {
                let idx = presentation
                    .claim_order
                    .binary_search(key)
                    .map_err(|_| VcError::VerificationFailed)?;
                disclosed_messages.push((idx, claim_to_fr(key, value)));
            }
            let envelope_fr = envelope_to_fr(
                &presentation.context,
                &presentation.types,
                &presentation.issuer,
                &presentation.issuance_date,
                &presentation.claim_order,
            );
            disclosed_messages.push((envelope_idx, envelope_fr));

            let gens = PublicGenerators::derive(total_messages).map_err(map_bbs_err)?;
            let proof =
                BbsSelectiveDisclosureProof::from_bytes(&presentation.proof_bytes)
                    .map_err(map_bbs_err)?;

            let ok = bbs_plus::verify_proof(
                issuer_pk,
                &gens,
                &proof,
                &disclosed_messages,
                total_messages,
                expected_nonce,
            )
            .map_err(map_bbs_err)?;
            if !ok {
                return Err(VcError::VerificationFailed);
            }
            Ok(true)
        }
    }
}

#[cfg(feature = "zk-culling")]
pub use bbs_credentials::{
    BbsCredentialRuntime, BbsSelectivePresentation, BbsSignedCredential,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn test_credential() -> Credential {
        let mut subject = HashMap::new();
        subject.insert(
            "id".to_string(),
            "did:example:ebfeb1f712ebc6f1c276e12ec21".to_string(),
        );
        subject.insert(
            "degree".to_string(),
            "Bachelor of Science and Arts".to_string(),
        );
        subject.insert("gpa".to_string(), "3.85".to_string());
        subject.insert("age".to_string(), "24".to_string());
        Credential {
            context: vec!["https://www.w3.org/2018/credentials/v1".to_string()],
            id: "http://example.edu/credentials/3732".to_string(),
            types: vec![
                "VerifiableCredential".to_string(),
                "UniversityDegreeCredential".to_string(),
            ],
            issuer: "https://example.edu/issuers/565049".to_string(),
            issuance_date: "2010-01-01T19:23:24Z".to_string(),
            credential_subject: subject,
            proof: None,
        }
    }

    #[test]
    fn issue_verify_roundtrip() {
        let mut crypto = FiduciaryCrypto::new();
        crypto.generate_key("default".to_string()).unwrap();
        let runtime = VcRuntime::new(crypto);

        let issued = runtime
            .issue(test_credential(), Some("default"))
            .expect("issue");
        assert!(issued.proof.is_some());
        assert_eq!(runtime.verify_credential(&issued), Ok(true));
    }

    #[test]
    fn tampered_credential_fails_closed() {
        let mut crypto = FiduciaryCrypto::new();
        crypto.generate_key("default".to_string()).unwrap();
        let runtime = VcRuntime::new(crypto);

        let mut issued = runtime.issue(test_credential(), Some("default")).unwrap();
        issued.issuer = "https://hacker.com".to_string();
        assert!(matches!(
            runtime.verify_credential(&issued),
            Err(VcError::VerificationFailed) | Err(VcError::CryptoError(_))
        ));
    }

    #[test]
    fn unsigned_credential_fails_closed() {
        let runtime = VcRuntime::new(FiduciaryCrypto::new());
        assert_eq!(
            runtime.verify_credential(&test_credential()),
            Err(VcError::MissingProof)
        );
    }

    #[test]
    fn present_verify_roundtrip() {
        let mut crypto = FiduciaryCrypto::new();
        crypto.generate_key("default".to_string()).unwrap();
        let runtime = VcRuntime::new(crypto);

        let issued = runtime.issue(test_credential(), Some("default")).unwrap();
        let presentation = runtime.present(vec![issued], Some("default")).unwrap();
        assert_eq!(runtime.verify_presentation(&presentation), Ok(true));
    }

    #[test]
    fn selective_disclosure_roundtrip() {
        let mut crypto = FiduciaryCrypto::new();
        crypto.generate_key("default".to_string()).unwrap();
        let runtime = VcRuntime::new(crypto);

        let cred = runtime.issue(test_credential(), Some("default")).unwrap();
        let disclosed = vec!["degree".to_string()];
        let pres = runtime.generate_selective_presentation(&cred, &disclosed).unwrap();

        assert_eq!(pres.verifiable_credential.len(), 1);
        let subj = &pres.verifiable_credential[0].credential_subject;
        assert_eq!(subj.get("degree").map(|s| s.as_str()), Some("Bachelor of Science and Arts"));
        assert!(subj.get("age").is_none());
        assert!(subj.get("gpa").is_none());
        assert!(subj.contains_key("_hiddenFieldsDigest"));

        assert_eq!(runtime.verify_selective_presentation(&pres), Ok(true));
    }

    #[test]
    fn zk_predicate_disclosure_roundtrip() {
        let mut crypto = FiduciaryCrypto::new();
        crypto.generate_key("default".to_string()).unwrap();
        let runtime = VcRuntime::new(crypto);

        let cred = runtime.issue(test_credential(), Some("default")).unwrap();
        let predicates = vec!["age >= 21".to_string(), "gpa > 3.5".to_string()];
        let pres = runtime.generate_zk_proof(&cred, &predicates).unwrap();

        assert_eq!(pres.verifiable_credential.len(), 1);
        let subj = &pres.verifiable_credential[0].credential_subject;
        // Age and gpa values are NOT exposed!
        assert!(subj.get("age").is_none());
        assert!(subj.get("gpa").is_none());
        assert_eq!(subj.get("predicate_0_satisfied").map(|s| s.as_str()), Some("true"));
        assert_eq!(subj.get("predicate_1_satisfied").map(|s| s.as_str()), Some("true"));

        assert_eq!(runtime.verify_zk_proof(&pres), Ok(true));

        // False predicate fails closed
        let false_pred = vec!["age < 18".to_string()];
        assert_eq!(runtime.generate_zk_proof(&cred, &false_pred), Err(VcError::VerificationFailed));
    }

    #[test]
    fn credential_status_revocation() {
        let runtime = VcRuntime::new(FiduciaryCrypto::new());
        let cred_id = "http://example.edu/credentials/3732";
        assert_eq!(runtime.check_status(cred_id), Ok(StatusResult::Valid));

        runtime.suspend_credential(cred_id);
        assert_eq!(runtime.check_status(cred_id), Ok(StatusResult::Suspended));

        runtime.revoke_credential(cred_id);
        assert_eq!(runtime.check_status(cred_id), Ok(StatusResult::Revoked));
    }

    #[cfg(feature = "zk-culling")]
    #[test]
    fn bbs_plus_issue_holder_disclose_without_sk_and_verify() {
        let issuer = BbsCredentialRuntime::new();
        let issuer_pk = *issuer.public_key();
        let signed = issuer.issue(test_credential()).expect("bbs issue");

        assert_eq!(issuer.verify_credential(&signed), Ok(true));
        assert_eq!(
            BbsCredentialRuntime::verify_credential_with_key(&issuer_pk, &signed),
            Ok(true)
        );

        // Holder creates presentation WITHOUT issuer secret key.
        let nonce_a = b"verifier-challenge-1";
        let pres_a = BbsCredentialRuntime::holder_selective_presentation(
            &issuer_pk,
            &signed,
            &["degree".to_string()],
            nonce_a,
        )
        .expect("holder selective presentation A");

        assert_eq!(pres_a.disclosed_claims.len(), 1);
        assert_eq!(
            pres_a.disclosed_claims.get("degree").map(String::as_str),
            Some("Bachelor of Science and Arts")
        );
        assert!(!pres_a.disclosed_claims.contains_key("age"));
        assert!(!pres_a.disclosed_claims.contains_key("gpa"));
        assert!(!pres_a.disclosed_claims.contains_key("id"));

        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &pres_a,
                nonce_a
            ),
            Ok(true)
        );
        assert_eq!(
            issuer.verify_selective_presentation(&pres_a, nonce_a),
            Ok(true)
        );

        // Unlinkability: second presentation with same disclosed field & nonce yields distinct proof bytes.
        let pres_b = signed
            .create_selective_presentation(&issuer_pk, &["degree".to_string()], nonce_a)
            .expect("holder selective presentation B");
        assert_ne!(pres_a.proof_bytes, pres_b.proof_bytes);
        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &pres_b,
                nonce_a
            ),
            Ok(true)
        );

        // Disclosing zero subject fields still verifies issuer envelope proof.
        let pres_none = signed
            .create_selective_presentation(&issuer_pk, &[], nonce_a)
            .expect("zero-claim disclosure");
        assert!(pres_none.disclosed_claims.is_empty());
        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &pres_none,
                nonce_a
            ),
            Ok(true)
        );
    }

    #[cfg(feature = "zk-culling")]
    #[test]
    fn bbs_plus_credential_tampering_and_wrong_inputs_fail_closed() {
        let issuer = BbsCredentialRuntime::new();
        let other_issuer = BbsCredentialRuntime::new();
        let issuer_pk = *issuer.public_key();
        let signed = issuer.issue(test_credential()).expect("bbs issue");

        // Tampered credential subject fails credential verification.
        let mut tampered_cred = signed.clone();
        tampered_cred
            .credential
            .credential_subject
            .insert("gpa".to_string(), "4.00".to_string());
        assert_eq!(
            BbsCredentialRuntime::verify_credential_with_key(&issuer_pk, &tampered_cred),
            Err(VcError::VerificationFailed)
        );

        // Requesting nonexistent field fails closed.
        assert_eq!(
            signed.create_selective_presentation(
                &issuer_pk,
                &["nonexistent".to_string()],
                b"nonce"
            ),
            Err(VcError::VerificationFailed)
        );

        let nonce = b"nonce-check";
        let pres = signed
            .create_selective_presentation(&issuer_pk, &["degree".to_string()], nonce)
            .expect("presentation");

        // Wrong nonce fails closed.
        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &pres,
                b"wrong-nonce"
            ),
            Err(VcError::VerificationFailed)
        );

        // Wrong issuer key fails closed.
        assert_eq!(
            other_issuer.verify_selective_presentation(&pres, nonce),
            Err(VcError::VerificationFailed)
        );

        // Tampered disclosed claim fails closed.
        let mut tampered_claim = pres.clone();
        tampered_claim
            .disclosed_claims
            .insert("degree".to_string(), "Doctor of Philosophy".to_string());
        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &tampered_claim,
                nonce
            ),
            Err(VcError::VerificationFailed)
        );

        // Tampered issuer envelope metadata fails closed.
        let mut tampered_issuer = pres.clone();
        tampered_issuer.issuer = "https://forged.example/issuer".to_string();
        assert_eq!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &tampered_issuer,
                nonce
            ),
            Err(VcError::VerificationFailed)
        );

        // Forged claim injected into disclosed_claims fails closed.
        let mut injected_claim = pres.clone();
        injected_claim
            .disclosed_claims
            .insert("age".to_string(), "24".to_string());
        assert!(matches!(
            BbsCredentialRuntime::verify_selective_presentation_with_key(
                &issuer_pk,
                &injected_claim,
                nonce
            ),
            Err(VcError::VerificationFailed) | Err(VcError::CryptoError(_))
        ));
    }
}
