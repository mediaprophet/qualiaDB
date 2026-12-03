//! Post-Quantum Hybrid `did:qi` Controller Lifecycle (`Ed25519 + ML-DSA-87` QECP v1).
//!
//! Extends QCDE-1 `did:qi` CRUD (`create_qecp`, `read_qecp`, `update_qecp`, `deactivate_qecp`)
//! so controller mutations require **both** a valid classical `Ed25519` signature and a valid
//! NIST FIPS 204 `ML-DSA-87` lattice signature (`QecpProof87`), while binding the controller's
//! `ML-DSA-87` public key and `ML-KEM-768` key-agreement key fingerprint in fixed stack buffers.

use crate::crypto::network::qecp::{
    sign_qecp87_deterministic, verify_qecp87, QecpProof87, QecpPublicKey87, QecpSecretKey87,
    QECP_BUNDLE87_WIRE_LEN,
};
use crate::crypto::network::types::{ED25519_PK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN};

use super::document::{
    encode_unsigned, genesis_digest, proof_message, sha256_32, QiDocument, MAX_CANONICAL,
};
use super::document_decode::decode_canonical;
use super::id::DidQi;
use super::service::check_relay_only;
use super::{QiError, QiStore};

const QECP_QI_CONTEXT: &[u8] = b"did:qi:qecp:document:v1";
const QECP_QI_MAGIC: [u8; 6] = *b"QIQECP";
/// Wire capacity for a QECP-signed `did:qi` store record (`6 + 4 + 7321 + MAX_CANONICAL`).
pub const MAX_QECP_RECORD: usize = 10 + QECP_BUNDLE87_WIRE_LEN + MAX_CANONICAL;

/// Encode a canonical unsigned `did:qi` document plus its `QecpPublicKey87 + QecpProof87` into `out`.
pub fn encode_qecp_record(
    unsigned_canonical: &[u8],
    public: &QecpPublicKey87,
    proof: &QecpProof87,
    out: &mut [u8],
) -> Result<usize, QiError> {
    if unsigned_canonical.len() > MAX_CANONICAL {
        return Err(QiError::CanonicalTooLarge);
    }
    let need = 10 + QECP_BUNDLE87_WIRE_LEN + unsigned_canonical.len();
    if out.len() < need {
        return Err(QiError::BufferTooSmall);
    }
    out[0..6].copy_from_slice(&QECP_QI_MAGIC);
    out[6..10].copy_from_slice(&(unsigned_canonical.len() as u32).to_le_bytes());
    let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    crate::crypto::network::qecp::encode_signed_bundle87(public, proof, &mut bundle);
    out[10..10 + QECP_BUNDLE87_WIRE_LEN].copy_from_slice(&bundle);
    out[10 + QECP_BUNDLE87_WIRE_LEN..need].copy_from_slice(unsigned_canonical);
    Ok(need)
}

fn sign_qecp_unsigned(
    secret: &QecpSecretKey87,
    unsigned: &[u8],
) -> Result<(QecpPublicKey87, QecpProof87), QiError> {
    let pk = secret.public_key().map_err(|_| QiError::InvalidKey)?;
    let digest = sha256_32(unsigned);
    let mut msg = [0u8; 64];
    let n = proof_message(&digest, &mut msg)?;
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(secret, &msg[..n], QECP_QI_CONTEXT, &mut proof)
        .map_err(|_| QiError::BadSignature)?;
    Ok((pk, proof))
}

fn decode_and_verify_qecp_record(
    rec: &[u8],
    id: &DidQi,
    out: &mut QiDocument,
) -> Result<QecpPublicKey87, QiError> {
    if rec.len() < 10 + QECP_BUNDLE87_WIRE_LEN || rec[0..6] != QECP_QI_MAGIC {
        return Err(QiError::MalformedDocument);
    }
    let ulen = u32::from_le_bytes([rec[6], rec[7], rec[8], rec[9]]) as usize;
    let total = 10 + QECP_BUNDLE87_WIRE_LEN + ulen;
    if rec.len() != total || ulen > MAX_CANONICAL {
        return Err(QiError::MalformedDocument);
    }
    let bundle = &rec[10..10 + QECP_BUNDLE87_WIRE_LEN];
    let unsigned = &rec[10 + QECP_BUNDLE87_WIRE_LEN..];

    // Extract QecpPublicKey87 and QecpProof87 from bundle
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
    proof.ed25519_sig.copy_from_slice(&bundle[cur..cur + 64]);

    let pk = QecpPublicKey87 {
        mldsa87_pk,
        ed25519_pk,
    };

    let digest = sha256_32(unsigned);
    let mut msg = [0u8; 64];
    let mn = proof_message(&digest, &mut msg)?;
    verify_qecp87(&pk, &msg[..mn], QECP_QI_CONTEXT, &proof).map_err(|_| QiError::BadSignature)?;

    decode_canonical(unsigned, out)?;
    if out.controller_pk != pk.ed25519_pk {
        return Err(QiError::ControllerMismatch);
    }
    // Re-encode unsigned document and verify byte-exact canonical match
    let mut reencoded = [0u8; MAX_CANONICAL];
    let rn = encode_unsigned(id, out, &mut reencoded)?;
    if &reencoded[..rn] != unsigned {
        return Err(QiError::MalformedDocument);
    }
    Ok(pk)
}

/// Create a post-quantum `did:qi` document signed with hybrid `Ed25519 + ML-DSA-87` (`QecpSecretKey87`).
pub fn create_qecp<S: QiStore>(
    store: &mut S,
    controller: &QecpSecretKey87,
    doc: &QiDocument,
) -> Result<DidQi, QiError> {
    if doc.deactivated {
        return Err(QiError::Deactivated);
    }
    let pk = controller.public_key().map_err(|_| QiError::InvalidKey)?;
    let mut bound = *doc;
    if bound.controller_pk == [0u8; 32] {
        bound.controller_pk = pk.ed25519_pk;
    } else if bound.controller_pk != pk.ed25519_pk {
        return Err(QiError::ControllerMismatch);
    }
    bound.generation = 0;
    bound.has_previous = false;
    for i in 0..bound.service_count as usize {
        bound.services[i].generation = 0;
    }
    check_relay_only(bound.services_slice())?;

    let id = DidQi(genesis_digest(&bound)?);
    let mut unsigned = [0u8; MAX_CANONICAL];
    let un = encode_unsigned(&id, &bound, &mut unsigned)?;
    let (pub_k, proof) = sign_qecp_unsigned(controller, &unsigned[..un])?;

    let mut wire = [0u8; MAX_QECP_RECORD];
    let wn = encode_qecp_record(&unsigned[..un], &pub_k, &proof, &mut wire)?;
    store.put(&id, 0, &wire[..wn])?;
    Ok(id)
}

/// Read and cryptographically verify both `Ed25519` and `ML-DSA-87` signatures on a `did:qi` record.
pub fn read_qecp<S: QiStore>(
    store: &S,
    id: &DidQi,
    out: &mut QiDocument,
) -> Result<(u64, QecpPublicKey87), QiError> {
    let mut rec = [0u8; MAX_QECP_RECORD];
    let (slot_gen, n) = store.get(id, &mut rec)?;
    let pk = decode_and_verify_qecp_record(&rec[..n], id, out)?;
    Ok((slot_gen, pk))
}

/// Update a QECP-protected `did:qi` document, enforcing identical `Ed25519 + ML-DSA-87` controller keys.
pub fn update_qecp<S: QiStore>(
    store: &mut S,
    controller: &QecpSecretKey87,
    id: &DidQi,
    doc: &QiDocument,
) -> Result<u64, QiError> {
    let mut current = QiDocument::empty();
    let (gen, current_pk) = read_qecp(store, id, &mut current)?;
    if current.deactivated || doc.deactivated {
        return Err(QiError::Deactivated);
    }
    let next_pk = controller.public_key().map_err(|_| QiError::InvalidKey)?;
    if next_pk != current_pk {
        return Err(QiError::ControllerMismatch);
    }

    let mut prev_unsigned = [0u8; MAX_CANONICAL];
    let pun = encode_unsigned(id, &current, &mut prev_unsigned)?;
    let prev_digest = sha256_32(&prev_unsigned[..pun]);

    let mut next = *doc;
    next.controller_pk = next_pk.ed25519_pk;
    next.generation = current.generation + 1;
    next.created_unix = current.created_unix;
    next.has_previous = true;
    next.previous_digest = prev_digest;
    for i in 0..next.service_count as usize {
        next.services[i].generation = next.generation;
    }
    check_relay_only(next.services_slice())?;

    let mut unsigned = [0u8; MAX_CANONICAL];
    let un = encode_unsigned(id, &next, &mut unsigned)?;
    let (pub_k, proof) = sign_qecp_unsigned(controller, &unsigned[..un])?;

    let mut wire = [0u8; MAX_QECP_RECORD];
    let wn = encode_qecp_record(&unsigned[..un], &pub_k, &proof, &mut wire)?;
    store.put(id, gen + 1, &wire[..wn])?;
    Ok(gen + 1)
}

/// Deactivate (tombstone) a QECP-protected `did:qi` document.
pub fn deactivate_qecp<S: QiStore>(
    store: &mut S,
    controller: &QecpSecretKey87,
    id: &DidQi,
) -> Result<u64, QiError> {
    let mut current = QiDocument::empty();
    let (gen, current_pk) = read_qecp(store, id, &mut current)?;
    if current.deactivated {
        return Err(QiError::Deactivated);
    }
    let next_pk = controller.public_key().map_err(|_| QiError::InvalidKey)?;
    if next_pk != current_pk {
        return Err(QiError::ControllerMismatch);
    }

    let mut prev_unsigned = [0u8; MAX_CANONICAL];
    let pun = encode_unsigned(id, &current, &mut prev_unsigned)?;
    let prev_digest = sha256_32(&prev_unsigned[..pun]);

    current.deactivated = true;
    current.service_count = 0;
    current.aka_count = 0;
    current.has_hostname_alias = false;
    current.generation += 1;
    current.has_previous = true;
    current.previous_digest = prev_digest;

    let mut unsigned = [0u8; MAX_CANONICAL];
    let un = encode_unsigned(id, &current, &mut unsigned)?;
    let (pub_k, proof) = sign_qecp_unsigned(controller, &unsigned[..un])?;

    let mut wire = [0u8; MAX_QECP_RECORD];
    let wn = encode_qecp_record(&unsigned[..un], &pub_k, &proof, &mut wire)?;
    store.put(id, gen + 1, &wire[..wn])?;
    Ok(gen + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MemQecpQiStore {
        map: HashMap<[u8; 32], (u64, Vec<u8>)>,
    }

    impl QiStore for MemQecpQiStore {
        fn put(&mut self, id: &DidQi, generation: u64, signed_bytes: &[u8]) -> Result<(), QiError> {
            self.map
                .insert(id.0, (generation, signed_bytes.to_vec()));
            Ok(())
        }

        fn get(&self, id: &DidQi, out: &mut [u8]) -> Result<(u64, usize), QiError> {
            let (g, b) = self.map.get(&id.0).ok_or(QiError::NotFound)?;
            if out.len() < b.len() {
                return Err(QiError::BufferTooSmall);
            }
            out[..b.len()].copy_from_slice(b);
            Ok((*g, b.len()))
        }
    }

    #[test]
    fn did_qi_qecp_crud_lifecycle_and_tamper_rejection() {
        let mut store = MemQecpQiStore::default();
        let (controller, pk) =
            QecpSecretKey87::derive_from_master_seed(&[0x21; 32], b"did:qi:test");
        let (wrong_controller, _) =
            QecpSecretKey87::derive_from_master_seed(&[0x99; 32], b"did:qi:test");

        let doc = QiDocument::empty();
        let id = create_qecp(&mut store, &controller, &doc).unwrap();

        let mut loaded = QiDocument::empty();
        let (gen0, loaded_pk) = read_qecp(&store, &id, &mut loaded).unwrap();
        assert_eq!(gen0, 0);
        assert_eq!(loaded_pk, pk);
        assert_eq!(loaded.controller_pk, pk.ed25519_pk);

        // Unauthorized controller rejected on update
        assert_eq!(
            update_qecp(&mut store, &wrong_controller, &id, &loaded),
            Err(QiError::ControllerMismatch)
        );

        // Authorized update advances generation
        let gen1 = update_qecp(&mut store, &controller, &id, &loaded).unwrap();
        assert_eq!(gen1, 1);

        // Authorized deactivate tombstones document
        let gen2 = deactivate_qecp(&mut store, &controller, &id).unwrap();
        assert_eq!(gen2, 2);
        let (_, _) = read_qecp(&store, &id, &mut loaded).unwrap();
        assert!(loaded.deactivated);
        assert_eq!(
            update_qecp(&mut store, &controller, &id, &loaded),
            Err(QiError::Deactivated)
        );
    }
}
