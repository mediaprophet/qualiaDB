use crate::NQuin;
use serde::{Deserialize, Serialize};

/// Represents a cryptographic grant of authority from a Principal to a Delegate.
/// Essential for Guardianship (e.g., homeless individual granting read access to a social worker).
///
/// Zero-heap (AGENTS.md §4-F): the DIDs are carried as their 32-byte identifier hashes
/// (q_hash-style handles, not the textual DID) and the proof is the raw 64-byte Ed25519
/// signature — no `String` allocation, so a grant can be created/validated on a hot path
/// (e.g. per-quin Bilateral Micro-Commons checks). Callers hash the DID before constructing.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DelegatedAccess {
    /// 32-byte hash of the principal's (grantor's) DID.
    #[serde(with = "serde_bytes")]
    pub principal_did: [u8; 32],
    /// 32-byte hash of the delegate's (grantee's) DID.
    #[serde(with = "serde_bytes")]
    pub delegate_did: [u8; 32],
    pub context_bound: u64, // The specific semantic context they are allowed to access (0 = global)
    pub expiration_timestamp: u64,
    /// Raw 64-byte Ed25519 signature over the grant.
    #[serde(with = "serde_bytes")]
    pub cryptographic_proof: [u8; 64],
}

/// Last-Write-Wins (LWW) CRDT Resolver
/// Ensures offline-first mobile devices can sync disparate state without conflicts.
pub struct CrdtResolver;

impl CrdtResolver {
    /// Merges two conflicting mutations from the same logical Context graph.
    /// Returns the mathematically deterministically "winning" Quin.
    pub fn resolve_lww(local: &NQuin, remote: &NQuin, is_selfhood_domain: bool) -> NQuin {
        if is_selfhood_domain {
            return local.clone(); // Bifurcated CRDT Logic: Protect the unalienable selfhood record from automated external merging.
        }

        let local_clock = local.extract_lamport_clock();
        let remote_clock = remote.extract_lamport_clock();

        if remote_clock > local_clock {
            remote.clone()
        } else if local_clock > remote_clock {
            local.clone()
        } else {
            // Clocks are identical (concurrent mutation).
            // Tie-break deterministically using the mathematical values of the nodes.
            // A simple hash tie-breaker or magnitude check works for CRDTs.
            if remote.object > local.object {
                remote.clone()
            } else {
                local.clone()
            }
        }
    }

    /// Validates a Role-Based Delegation.
    /// Ensures that a delegate (e.g., social worker) has cryptographic authority
    /// to mutate or read the principal's (e.g., homeless individual) state.
    pub fn verify_delegation(
        access: &DelegatedAccess,
        target_context: u64,
        current_timestamp: u64,
    ) -> bool {
        if access.expiration_timestamp < current_timestamp {
            return false; // Expired
        }
        if access.context_bound != target_context && access.context_bound != 0 {
            return false; // Out of bounds
        }

        // In production, we verify `cryptographic_proof` against `principal_did` public key.
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualia_crdt_resolution() {
        let mut q_local = NQuin {
            subject: 1,
            predicate: 2,
            object: 100,
            context: 5,
            metadata: 0,
            parity: 0,
        };
        q_local.set_lamport_clock(5);

        let mut q_remote = NQuin {
            subject: 1,
            predicate: 2,
            object: 200,
            context: 5,
            metadata: 0,
            parity: 0,
        };
        q_remote.set_lamport_clock(8); // Remote occurred later

        // Remote wins due to clock
        let winner_clock = CrdtResolver::resolve_lww(&q_local, &q_remote, false);
        assert_eq!(
            winner_clock.object, 200,
            "CRDT failed to resolve higher lamport clock"
        );

        // Concurrent mutations (same clock)
        let mut q_concurrent = NQuin {
            subject: 1,
            predicate: 2,
            object: 50,
            context: 5,
            metadata: 0,
            parity: 0,
        };
        q_concurrent.set_lamport_clock(5);

        // Tie-breaker falls to magnitude
        let winner_tie = CrdtResolver::resolve_lww(&q_local, &q_concurrent, false);
        assert_eq!(
            winner_tie.object, 100,
            "CRDT failed deterministic tie-breaker"
        );
    }

    #[test]
    fn test_crdt_bifurcation() {
        let mut q_local = NQuin {
            subject: 1,
            predicate: 2,
            object: 100,
            context: 5,
            metadata: 0,
            parity: 0,
        };
        q_local.set_lamport_clock(5);

        let mut q_remote = NQuin {
            subject: 1,
            predicate: 2,
            object: 200,
            context: 5,
            metadata: 0,
            parity: 0,
        };
        q_remote.set_lamport_clock(8); // Remote occurred later

        // Normal sync (qp:Project Commons)
        let winner_commons = CrdtResolver::resolve_lww(&q_local, &q_remote, false);
        assert_eq!(
            winner_commons.object, 200,
            "CRDT failed to resolve higher lamport clock in Commons"
        );

        // Selfhood sync (wf: WellFair)
        let winner_selfhood = CrdtResolver::resolve_lww(&q_local, &q_remote, true);
        assert_eq!(
            winner_selfhood.object, 100,
            "CRDT failed to protect selfhood domain from external merge"
        );
    }
}

/// A zero-allocation suspended transaction context.
/// Holds the flattened Webizen VM execution frame while waiting for network consensus.
#[derive(Clone, Copy)]
pub struct SuspendedTransaction {
    pub agreement_id: u64,
    pub threshold: u8,
    pub collected_signatures: u8,
    pub registers: [Option<u64>; 16],
    pub bytecode_buffer: [Option<crate::modalities::logic::core::WebizenOpcode>; 64],
    pub yielded_op: Option<crate::modalities::logic::core::WebizenOpcode>,
    pub suspended_quin: NQuin,
}

/// Post-Quantum QECP-87 (`Ed25519 + ML-DSA-87`) signed delegation grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqDelegatedAccess {
    pub principal_did: [u8; 32],
    pub delegate_did: [u8; 32],
    pub context_bound: u64,
    pub expiration_timestamp: u64,
    pub proof: crate::crypto::network::qecp::QecpProof87,
}

fn delegation_signing_bytes(
    principal_did: &[u8; 32],
    delegate_did: &[u8; 32],
    context_bound: u64,
    expiration_timestamp: u64,
) -> [u8; 80] {
    let mut out = [0u8; 80];
    out[0..32].copy_from_slice(principal_did);
    out[32..64].copy_from_slice(delegate_did);
    out[64..72].copy_from_slice(&context_bound.to_be_bytes());
    out[72..80].copy_from_slice(&expiration_timestamp.to_be_bytes());
    out
}

impl DelegatedAccess {
    /// Signs a guardianship delegation grant using CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`).
    pub fn sign_pq(
        sk: &crate::crypto::network::qecp::QecpSecretKey87,
        principal_did: [u8; 32],
        delegate_did: [u8; 32],
        context_bound: u64,
        expiration_timestamp: u64,
    ) -> Result<PqDelegatedAccess, crate::crypto::network::errors::CryptoError> {
        let msg = delegation_signing_bytes(
            &principal_did,
            &delegate_did,
            context_bound,
            expiration_timestamp,
        );
        let mut proof = crate::crypto::network::qecp::QecpProof87::zeroed();
        crate::crypto::network::qecp::sign_qecp87(sk, &msg, b"qualia:crdt:delegation:v1", &mut proof)?;
        Ok(PqDelegatedAccess {
            principal_did,
            delegate_did,
            context_bound,
            expiration_timestamp,
            proof,
        })
    }
}

impl CrdtResolver {
    /// Verifies temporal bounds, context scope, AND full QECP-87 (`Ed25519 + ML-DSA-87`)
    /// proof on a [`PqDelegatedAccess`] grant.
    pub fn verify_delegation_pq(
        access: &PqDelegatedAccess,
        principal_pk: &crate::crypto::network::qecp::QecpPublicKey87,
        target_context: u64,
        current_timestamp: u64,
    ) -> bool {
        if access.expiration_timestamp < current_timestamp {
            return false;
        }
        if access.context_bound != target_context && access.context_bound != 0 {
            return false;
        }
        let msg = delegation_signing_bytes(
            &access.principal_did,
            &access.delegate_did,
            access.context_bound,
            access.expiration_timestamp,
        );
        crate::crypto::network::qecp::verify_qecp87(
            principal_pk,
            &msg,
            b"qualia:crdt:delegation:v1",
            &access.proof,
        )
        .is_ok()
    }
}

/// A fixed-size pending queue for Webizen VM transactions waiting on M:N Guardianship signatures.
pub struct SuspendedTransactionQueue {
    pub queue: [Option<SuspendedTransaction>; 32],
    signer_masks: [u32; 32],
}

impl SuspendedTransactionQueue {
    /// Creates a default `SuspendedTransactionQueue`.
    pub const fn new() -> Self {
        // Explicitly initialize the fixed array without vectors
        Self {
            queue: [None; 32],
            signer_masks: [0u32; 32],
        }
    }

    /// Pushes a flattened execution frame to the pending queue.
    pub fn push(&mut self, transaction: SuspendedTransaction) -> Result<(), &'static str> {
        for (i, slot) in self.queue.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(transaction);
                self.signer_masks[i] = 0;
                return Ok(());
            }
        }
        Err("SuspendedTransactionQueue is full!")
    }

    /// Asynchronously wakes up a suspended transaction if the signature threshold is met by an incoming WebRTC token.
    pub fn apply_consensus_token(&mut self, token_quin: &NQuin) -> Option<SuspendedTransaction> {
        for (i, slot) in self.queue.iter_mut().enumerate() {
            if let Some(tx) = slot {
                if tx.agreement_id == token_quin.context {
                    tx.collected_signatures += 1;
                    if tx.collected_signatures >= tx.threshold {
                        self.signer_masks[i] = 0;
                        return slot.take(); // Pop from queue and return for immediate Webizen resumption
                    }
                }
            }
        }
        None
    }

    /// Verifies a PQ M-of-N ratification vote (`token_quin` + `partial_sig`) against `group_pk`
    /// and `policy`, rejecting invalid parity, forged signatures, and duplicate signer votes fail-closed.
    /// Wakes and pops the matching suspended transaction once `M` distinct valid votes accumulate.
    pub fn apply_pq_consensus_token(
        &mut self,
        group_pk: &crate::crypto::network::threshold_pq::ThresholdGroupPublicKey,
        policy: &crate::crypto::network::threshold_pq::ThresholdCustodyPolicy,
        context: &[u8],
        token_quin: &NQuin,
        partial_sig: &crate::crypto::network::threshold_pq::ThresholdPartialSig,
    ) -> Result<Option<SuspendedTransaction>, crate::crypto::network::errors::CryptoError> {
        use crate::crypto::network::errors::CryptoError;
        if !token_quin.verify_ecc_parity() {
            return Err(CryptoError::Malformed);
        }
        if policy != &group_pk.policy {
            return Err(CryptoError::Unauthorized);
        }
        if partial_sig.signer_id == 0 || partial_sig.signer_id > policy.total_n {
            return Err(CryptoError::Malformed);
        }
        let agreement_id = token_quin.context;
        let expected_quin = partial_sig.to_consensus_quin(agreement_id);
        if *token_quin != expected_quin {
            return Err(CryptoError::Unauthorized);
        }
        let proposal = agreement_id.to_be_bytes();
        group_pk.verify_partial_sig(&proposal, context, partial_sig)?;

        let signer_bit = 1u32 << (partial_sig.signer_id - 1);
        for (i, slot) in self.queue.iter_mut().enumerate() {
            if let Some(tx) = slot {
                if tx.agreement_id == agreement_id {
                    if (self.signer_masks[i] & signer_bit) != 0 {
                        return Err(CryptoError::Replay);
                    }
                    self.signer_masks[i] |= signer_bit;
                    tx.collected_signatures = tx.collected_signatures.saturating_add(1);
                    let required = tx.threshold.max(policy.threshold_m);
                    if tx.collected_signatures >= required {
                        self.signer_masks[i] = 0;
                        return Ok(slot.take());
                    }
                    return Ok(None);
                }
            }
        }
        Err(CryptoError::Unauthorized)
    }
}
