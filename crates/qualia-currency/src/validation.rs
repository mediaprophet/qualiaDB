// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Authenticated 24h history, Merkle consensus proofs, canonical trust-graph roots, and replay guards.

use hmc_kit::verify_tier_b_hmc;
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

use crate::{
    CurrencyError, PriorWindowEntry, TrustEdge, MAX_TRUST_EDGES, MAX_TRUST_NODES,
    WINDOW_24H_SECONDS,
};

pub const CTX_VITAL_WORK_WORKER: &[u8] = b"qualia:currency:vital-work-worker:v1";
pub const CTX_WINDOW_HISTORY: &[u8] = b"qualia:currency:window-history:v1";
pub const MAX_ENDORSEMENT_HISTORY: usize = 256;
pub const MAX_TRACKED_ANCHORS: usize = 64;
pub const MAX_TRACKED_WORKERS: usize = 64;
/// Maximum permitted staleness between `snapshot_epoch` and `issued_at_epoch` (seconds).
pub const MAX_HISTORY_STALENESS_SECS: u64 = 300;

/// Signed rolling 24h ledger history snapshot root authenticating `prior_window_entries`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthenticatedWindowHistory {
    pub history_root: [u8; 32],
    pub snapshot_epoch: u64,
    pub sequence_no: u64,
    pub prev_snapshot_digest: [u8; 32],
    pub ledger_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct UsedDigestEntry { digest: [u8; 32], recorded_epoch: u64 }
impl UsedDigestEntry { const EMPTY: Self = Self { digest: [0u8; 32], recorded_epoch: 0 }; }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct AnchorNonceEntry { anchor_id: [u8; 32], last_nonce: u64, last_epoch: u64 }
impl AnchorNonceEntry { const EMPTY: Self = Self { anchor_id: [0u8; 32], last_nonce: 0, last_epoch: 0 }; }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct WorkerHistoryEntry {
    worker_id: [u8; 32],
    last_sequence_no: u64,
    last_snapshot_digest: [u8; 32],
    last_snapshot_epoch: u64,
    recorded_epoch: u64,
}
impl WorkerHistoryEntry {
    const EMPTY: Self = Self {
        worker_id: [0u8; 32], last_sequence_no: 0, last_snapshot_digest: [0u8; 32],
        last_snapshot_epoch: 0, recorded_epoch: 0,
    };
}

/// Zero-heap replay guard tracking redeemed endorsements, monotonic per-anchor nonces,
/// and per-worker `(last_history_sequence, last_snapshot_digest)` with 24h epoch eviction.
///
/// Callers accepting anchor endorsements valid longer than `WINDOW_24H_SECONDS` should
/// pair this guard with persistent anchor nonce storage or enforce `<= 24h` endorsement lifetimes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndorsementReplayGuard {
    used_digests: [UsedDigestEntry; MAX_ENDORSEMENT_HISTORY],
    used_count: usize,
    anchor_nonces: [AnchorNonceEntry; MAX_TRACKED_ANCHORS],
    anchor_count: usize,
    worker_histories: [WorkerHistoryEntry; MAX_TRACKED_WORKERS],
    worker_count: usize,
}

impl Default for EndorsementReplayGuard {
    fn default() -> Self { Self::new() }
}

impl EndorsementReplayGuard {
    pub const fn new() -> Self {
        Self {
            used_digests: [UsedDigestEntry::EMPTY; MAX_ENDORSEMENT_HISTORY], used_count: 0,
            anchor_nonces: [AnchorNonceEntry::EMPTY; MAX_TRACKED_ANCHORS], anchor_count: 0,
            worker_histories: [WorkerHistoryEntry::EMPTY; MAX_TRACKED_WORKERS], worker_count: 0,
        }
    }

    #[inline] pub fn used_digest_count(&self) -> usize { self.used_count }
    #[inline] pub fn anchor_count(&self) -> usize { self.anchor_count }
    #[inline] pub fn worker_count(&self) -> usize { self.worker_count }

    /// Evicts entries recorded strictly before `now_epoch.saturating_sub(WINDOW_24H_SECONDS)`.
    pub fn evict_expired(&mut self, now_epoch: u64) -> usize {
        let cutoff = now_epoch.saturating_sub(WINDOW_24H_SECONDS);
        let mut evicted = 0usize;
        let mut i = 0usize;
        while i < self.used_count {
            if self.used_digests[i].recorded_epoch < cutoff {
                self.used_count -= 1;
                self.used_digests[i] = self.used_digests[self.used_count];
                self.used_digests[self.used_count] = UsedDigestEntry::EMPTY;
                evicted += 1;
            } else { i += 1; }
        }
        i = 0;
        while i < self.anchor_count {
            if self.anchor_nonces[i].last_epoch < cutoff {
                self.anchor_count -= 1;
                self.anchor_nonces[i] = self.anchor_nonces[self.anchor_count];
                self.anchor_nonces[self.anchor_count] = AnchorNonceEntry::EMPTY;
                evicted += 1;
            } else { i += 1; }
        }
        i = 0;
        while i < self.worker_count {
            if self.worker_histories[i].recorded_epoch < cutoff {
                self.worker_count -= 1;
                self.worker_histories[i] = self.worker_histories[self.worker_count];
                self.worker_histories[self.worker_count] = WorkerHistoryEntry::EMPTY;
                evicted += 1;
            } else { i += 1; }
        }
        evicted
    }

    pub fn check_available(
        &self,
        anchor_id: &[u8; 32],
        nonce: u64,
        endorsement_digest: &[u8; 32],
    ) -> Result<(), CurrencyError> {
        if nonce == 0 {
            return Err(CurrencyError::ReplayedEndorsementNonce);
        }
        if self.used_digests[..self.used_count]
            .iter()
            .any(|seen| ct_eq_32(&seen.digest, endorsement_digest))
        {
            return Err(CurrencyError::EndorsementAlreadyRedeemed);
        }
        if let Some(entry) = self.anchor_nonces[..self.anchor_count]
            .iter()
            .find(|e| ct_eq_32(&e.anchor_id, anchor_id))
        {
            if nonce <= entry.last_nonce {
                return Err(CurrencyError::ReplayedEndorsementNonce);
            }
        }
        Ok(())
    }

    pub fn record(
        &mut self,
        anchor_id: &[u8; 32],
        nonce: u64,
        endorsement_digest: &[u8; 32],
        now_epoch: u64,
    ) -> Result<(), CurrencyError> {
        self.evict_expired(now_epoch);
        self.check_available(anchor_id, nonce, endorsement_digest)?;
        let idx = self.anchor_nonces[..self.anchor_count]
            .iter()
            .position(|e| ct_eq_32(&e.anchor_id, anchor_id));
        if self.used_count >= MAX_ENDORSEMENT_HISTORY
            || (idx.is_none() && self.anchor_count >= MAX_TRACKED_ANCHORS)
        {
            return Err(CurrencyError::ReplayGuardCapacityFull);
        }
        self.used_digests[self.used_count] = UsedDigestEntry {
            digest: *endorsement_digest,
            recorded_epoch: now_epoch,
        };
        self.used_count += 1;
        match idx {
            Some(i) => {
                self.anchor_nonces[i].last_nonce = nonce;
                self.anchor_nonces[i].last_epoch = now_epoch;
            }
            None => {
                self.anchor_nonces[self.anchor_count] = AnchorNonceEntry {
                    anchor_id: *anchor_id,
                    last_nonce: nonce,
                    last_epoch: now_epoch,
                };
                self.anchor_count += 1;
            }
        }
        Ok(())
    }

    pub fn check_worker_history(
        &self,
        worker_id: &[u8; 32],
        history: &AuthenticatedWindowHistory,
    ) -> Result<[u8; 32], CurrencyError> {
        if history.sequence_no == 0 {
            return Err(CurrencyError::StaleWindowHistory);
        }
        let snap_digest = history_signing_digest(
            worker_id,
            history.snapshot_epoch,
            history.sequence_no,
            &history.prev_snapshot_digest,
            &history.history_root,
        );
        if let Some(entry) = self.worker_histories[..self.worker_count]
            .iter()
            .find(|e| ct_eq_32(&e.worker_id, worker_id))
        {
            if history.sequence_no <= entry.last_sequence_no
                || history.snapshot_epoch < entry.last_snapshot_epoch
            {
                return Err(CurrencyError::StaleWindowHistory);
            }
            if history.sequence_no == entry.last_sequence_no.saturating_add(1) {
                if !ct_eq_32(&history.prev_snapshot_digest, &entry.last_snapshot_digest) {
                    return Err(CurrencyError::StaleWindowHistory);
                }
            } else if ct_eq_32(&history.prev_snapshot_digest, &[0u8; 32]) {
                return Err(CurrencyError::StaleWindowHistory);
            }
        } else if history.sequence_no == 1 {
            if !ct_eq_32(&history.prev_snapshot_digest, &[0u8; 32]) {
                return Err(CurrencyError::StaleWindowHistory);
            }
        } else if ct_eq_32(&history.prev_snapshot_digest, &[0u8; 32]) {
            return Err(CurrencyError::StaleWindowHistory);
        }
        Ok(snap_digest)
    }

    pub fn record_worker_history(
        &mut self,
        worker_id: &[u8; 32],
        history: &AuthenticatedWindowHistory,
        issued_at_epoch: u64,
    ) -> Result<[u8; 32], CurrencyError> {
        self.evict_expired(issued_at_epoch);
        let snap_digest = self.check_worker_history(worker_id, history)?;
        let idx = self.worker_histories[..self.worker_count]
            .iter()
            .position(|e| ct_eq_32(&e.worker_id, worker_id));
        if idx.is_none() && self.worker_count >= MAX_TRACKED_WORKERS {
            return Err(CurrencyError::ReplayGuardCapacityFull);
        }
        let next = WorkerHistoryEntry {
            worker_id: *worker_id,
            last_sequence_no: history.sequence_no,
            last_snapshot_digest: snap_digest,
            last_snapshot_epoch: history.snapshot_epoch,
            recorded_epoch: issued_at_epoch,
        };
        match idx {
            Some(i) => self.worker_histories[i] = next,
            None => {
                self.worker_histories[self.worker_count] = next;
                self.worker_count += 1;
            }
        }
        Ok(snap_digest)
    }
}

#[inline]
pub(crate) fn is_pinned_digest(digest: &[u8; 32], trusted: &[[u8; 32]]) -> bool {
    let mut found = false;
    for candidate in trusted {
        found |= ct_eq_32(digest, candidate);
    }
    found
}

pub(crate) fn verify_mldsa65_sig(
    pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    msg: &[u8; 32],
    ctx: &[u8],
) -> Result<(), CurrencyError> {
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| CurrencyError::InvalidMlDsaKeyOrSignature)?;
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| CurrencyError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
        .ok_or(CurrencyError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(msg, ctx, &sig) {
        return Err(CurrencyError::InvalidMlDsaKeyOrSignature);
    }
    Ok(())
}

/// Computes the canonical BLAKE3 root committing a worker's rolling 24h prior entries.
pub fn compute_window_history_root(
    worker_id: &[u8; 32],
    snapshot_epoch: u64,
    entries: &[PriorWindowEntry],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/window-history-root/v1\0");
    h.update(worker_id);
    h.update(&snapshot_epoch.to_le_bytes());
    h.update(&(entries.len() as u64).to_le_bytes());
    for entry in entries {
        h.update(&entry.issued_at_epoch.to_le_bytes());
        h.update(&entry.duration_minutes.to_le_bytes());
    }
    *h.finalize().as_bytes()
}

/// Computes the domain-separated signing digest for `AuthenticatedWindowHistory` (`v2`).
pub fn history_signing_digest(
    worker_id: &[u8; 32],
    snapshot_epoch: u64,
    sequence_no: u64,
    prev_snapshot_digest: &[u8; 32],
    history_root: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/window-history-sig/v2\0");
    h.update(worker_id);
    h.update(&snapshot_epoch.to_le_bytes());
    h.update(&sequence_no.to_le_bytes());
    h.update(prev_snapshot_digest);
    h.update(history_root);
    *h.finalize().as_bytes()
}

pub(crate) fn verify_authenticated_history(
    worker_id: &[u8; 32],
    issued_at_epoch: u64,
    entries: &[PriorWindowEntry],
    history: &AuthenticatedWindowHistory,
    trusted_ledger_pk_digests: &[[u8; 32]],
) -> Result<(), CurrencyError> {
    if history.snapshot_epoch > issued_at_epoch
        || issued_at_epoch - history.snapshot_epoch > MAX_HISTORY_STALENESS_SECS
    {
        return Err(CurrencyError::InvalidWindowTimestamp);
    }
    if history.sequence_no == 0 {
        return Err(CurrencyError::StaleWindowHistory);
    }
    let pk_digest = *blake3::hash(&history.ledger_pk).as_bytes();
    if !is_pinned_digest(&pk_digest, trusted_ledger_pk_digests) {
        return Err(CurrencyError::UntrustedLedgerHistoryKey);
    }
    let expected_root = compute_window_history_root(worker_id, history.snapshot_epoch, entries);
    if !ct_eq_32(&expected_root, &history.history_root) {
        return Err(CurrencyError::InvalidLedgerHistoryRoot);
    }
    let msg = history_signing_digest(
        worker_id,
        history.snapshot_epoch,
        history.sequence_no,
        &history.prev_snapshot_digest,
        &history.history_root,
    );
    verify_mldsa65_sig(&history.ledger_pk, &history.signature, &msg, CTX_WINDOW_HISTORY)
}

/// Domain-separated consensus Merkle leaf for `.hmc` or `PeerEpistemicMerge` receipts.
pub fn compute_consensus_leaf(receipt_digest: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/merkle-leaf/v1\0");
    h.update(receipt_digest);
    *h.finalize().as_bytes()
}

/// Position-independent sorted-pair consensus Merkle node hash.
pub fn hash_consensus_pair(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/merkle-node/v1\0");
    h.update(lo);
    h.update(hi);
    *h.finalize().as_bytes()
}

pub fn verify_consensus_receipt_proof(
    receipt_digest: &[u8; 32],
    branch: &[[u8; 32]],
    consensus_root: &[u8; 32],
    trusted_consensus_roots: &[[u8; 32]],
) -> Result<(), CurrencyError> {
    if ct_eq_32(receipt_digest, &[0u8; 32]) || ct_eq_32(consensus_root, &[0u8; 32]) {
        return Err(CurrencyError::InvalidConsensusProof);
    }
    if !is_pinned_digest(consensus_root, trusted_consensus_roots) {
        return Err(CurrencyError::UntrustedConsensusRoot);
    }
    let mut acc = compute_consensus_leaf(receipt_digest);
    for sibling in branch {
        acc = hash_consensus_pair(&acc, sibling);
    }
    if !ct_eq_32(&acc, consensus_root) {
        return Err(CurrencyError::InvalidConsensusProof);
    }
    Ok(())
}

pub(crate) fn verify_hmc_container_binding(
    bytes: &[u8],
    issuer_pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    expected_digest: &[u8; 32],
    trusted_peer_pk_digests: &[[u8; 32]],
) -> Result<(), CurrencyError> {
    let pk_digest = *blake3::hash(issuer_pk_bytes).as_bytes();
    if !is_pinned_digest(&pk_digest, trusted_peer_pk_digests) {
        return Err(CurrencyError::UntrustedCoSignerKey);
    }
    let vk = decode_mldsa65_vk(issuer_pk_bytes).map_err(|_| CurrencyError::InvalidMlDsaKeyOrSignature)?;
    let verified = verify_tier_b_hmc(bytes, &vk).map_err(|_| CurrencyError::MissingHmcSiteProof)?;
    if !ct_eq_32(&verified.header.merkle_root, expected_digest) {
        return Err(CurrencyError::InvalidConsensusProof);
    }
    Ok(())
}

/// Computes the canonical sorted BLAKE3 commitment over node identities and directed trust edges.
pub fn compute_trust_graph_root(
    node_count: usize,
    node_ids: &[[u8; 32]],
    edges: &[TrustEdge],
) -> Result<[u8; 32], CurrencyError> {
    if node_count == 0
        || node_count > MAX_TRUST_NODES
        || node_ids.len() != node_count
        || edges.len() > MAX_TRUST_EDGES
    {
        return Err(CurrencyError::InvalidTrustGraph);
    }
    for (i, id) in node_ids.iter().enumerate() {
        if ct_eq_32(id, &[0u8; 32]) || node_ids[..i].iter().any(|p| ct_eq_32(p, id)) {
            return Err(CurrencyError::InvalidTrustGraph);
        }
    }
    let mut sorted = [TrustEdge { from: 0, to: 0, capacity: 0 }; MAX_TRUST_EDGES];
    for (i, e) in edges.iter().enumerate() {
        if (e.from as usize) >= node_count || (e.to as usize) >= node_count {
            return Err(CurrencyError::InvalidTrustGraph);
        }
        sorted[i] = *e;
    }
    let slice = &mut sorted[..edges.len()];
    // Canonical insertion sort by (from, to, capacity) with zero heap allocation.
    for i in 1..slice.len() {
        let mut j = i;
        while j > 0 {
            let a = (slice[j - 1].from, slice[j - 1].to, slice[j - 1].capacity);
            let b = (slice[j].from, slice[j].to, slice[j].capacity);
            if a <= b {
                break;
            }
            slice.swap(j - 1, j);
            j -= 1;
        }
    }
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/trust-graph-root/v1\0");
    h.update(&(node_count as u32).to_le_bytes());
    for id in node_ids {
        h.update(id);
    }
    h.update(&(slice.len() as u32).to_le_bytes());
    for e in slice.iter() {
        h.update(&[e.from, e.to]);
        h.update(&e.capacity.to_le_bytes());
    }
    Ok(*h.finalize().as_bytes())
}
