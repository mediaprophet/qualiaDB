// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! 256-bit compact ticket radix prefix sync and asynchronous partition split/merge simulation.

use crate::{
    ct_eq_32, next_bounded, DagConflictSet, QuorumTicket, SIM_NODE_COUNT, SNOW_ALPHA, SNOW_K,
};

const EMPTY_TICKET: QuorumTicket = QuorumTicket {
    ticket_id: [0u8; 32],
    entity_class_commitment: [0u8; 32],
    pouw_epoch: 0,
    expiry_epoch: 0,
    coarse_bioregion_cb_usri: 0,
    ticket_flags: 0,
};

const PREFIX_PROBE_BYTES: usize = 32 + 2 + 68;
const TICKET_WIRE_BYTES: usize = 88;
const SYNC_LEAF_THRESHOLD: u32 = 4;
const MAX_DFS_STACK: usize = 260;

/// Order-independent radix subtree digest over matching 256-bit `ticket_id` prefixes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RadixPrefixDigest {
    pub count: u32,
    pub xor_fold: [u8; 32],
    pub blake3_root: [u8; 32],
}

/// Statistics emitted by [`sync_missing_tickets`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SyncStats {
    pub probes_exchanged: u32,
    pub max_depth_reached: u16,
    pub bytes_transferred: usize,
    pub tickets_added: usize,
    pub converged: bool,
}

/// Result of [`simulate_partition_split_merge`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PartitionMergeReport {
    pub sync_a_to_b: SyncStats,
    pub sync_b_to_a: SyncStats,
    pub merged_ticket_count: usize,
    pub rounds_executed: u16,
    pub total_elapsed_ms: u64,
    pub finalized_nodes: usize,
    pub winning_vertex: [u8; 32],
    pub double_spend_rejected: bool,
    pub all_agreed: bool,
}

#[inline]
fn prefix_matches(id: &[u8; 32], prefix: &[u8; 32], prefix_bits: u16) -> bool {
    let full_bytes = (prefix_bits / 8) as usize;
    let rem_bits = (prefix_bits % 8) as u8;
    let mut i = 0usize;
    while i < full_bytes {
        if id[i] != prefix[i] {
            return false;
        }
        i += 1;
    }
    if rem_bits > 0 && full_bytes < 32 {
        let mask = 0xFFu8 << (8 - rem_bits);
        return (id[full_bytes] & mask) == (prefix[full_bytes] & mask);
    }
    true
}

#[inline]
fn with_prefix_bit(prefix: &[u8; 32], bit_idx: u16, one: bool) -> [u8; 32] {
    let mut out = *prefix;
    let byte_idx = (bit_idx / 8) as usize;
    let shift = 7 - (bit_idx % 8);
    if one {
        out[byte_idx] |= 1u8 << shift;
    } else {
        out[byte_idx] &= !(1u8 << shift);
    }
    out
}

/// Zero-heap fixed-capacity sorted set of [`QuorumTicket`]s supporting 256-bit radix prefix sync.
pub struct RadixTicketSet<const CAP: usize> {
    tickets: [QuorumTicket; CAP],
    len: usize,
}

impl<const CAP: usize> Default for RadixTicketSet<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> RadixTicketSet<CAP> {
    #[inline]
    pub const fn new() -> Self {
        Self { tickets: [EMPTY_TICKET; CAP], len: 0 }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn as_slice(&self) -> &[QuorumTicket] {
        &self.tickets[..self.len]
    }

    /// Inserts `ticket` keeping `ticket_id` sorted; returns `Ok(true)` if newly inserted.
    pub fn insert(&mut self, ticket: QuorumTicket) -> Result<bool, ()> {
        let (mut lo, mut hi) = (0usize, self.len);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.tickets[mid].ticket_id < ticket.ticket_id {
                lo = mid + 1;
            } else if self.tickets[mid].ticket_id > ticket.ticket_id {
                hi = mid;
            } else {
                return Ok(false);
            }
        }
        if self.len >= CAP {
            return Err(());
        }
        let mut i = self.len;
        while i > lo {
            self.tickets[i] = self.tickets[i - 1];
            i -= 1;
        }
        self.tickets[lo] = ticket;
        self.len += 1;
        Ok(true)
    }

    /// Returns `true` when `ticket_id` exists in this set (`O(log N)` binary search).
    pub fn contains_id(&self, ticket_id: &[u8; 32]) -> bool {
        let (mut lo, mut hi) = (0usize, self.len);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.tickets[mid].ticket_id < *ticket_id {
                lo = mid + 1;
            } else if self.tickets[mid].ticket_id > *ticket_id {
                hi = mid;
            } else {
                return true;
            }
        }
        false
    }

    /// Computes a deterministic radix prefix digest over all tickets matching `(prefix, prefix_bits)`.
    pub fn prefix_digest(&self, prefix: &[u8; 32], prefix_bits: u16) -> RadixPrefixDigest {
        let mut count = 0u32;
        let mut xor_fold = [0u8; 32];
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-snow/radix-prefix/v1\0");
        h.update(&prefix_bits.to_le_bytes());
        h.update(prefix);
        for i in 0..self.len {
            let id = &self.tickets[i].ticket_id;
            if prefix_matches(id, prefix, prefix_bits) {
                count = count.saturating_add(1);
                for b in 0..32 {
                    xor_fold[b] ^= id[b];
                }
                h.update(id);
            }
        }
        RadixPrefixDigest { count, xor_fold, blake3_root: *h.finalize().as_bytes() }
    }
}

/// Pulls missing tickets from `remote` into `local` via iterative 256-bit radix prefix bisection.
pub fn sync_missing_tickets<const CAP: usize>(
    local: &mut RadixTicketSet<CAP>,
    remote: &RadixTicketSet<CAP>,
) -> SyncStats {
    let mut stack = [([0u8; 32], 0u16); MAX_DFS_STACK];
    let mut sp = 1usize;
    let (mut probes, mut max_depth, mut bytes, mut added) = (0u32, 0u16, 0usize, 0usize);
    let mut overflowed = false;

    while sp > 0 {
        sp -= 1;
        let (prefix, bits) = stack[sp];
        if bits > max_depth {
            max_depth = bits;
        }
        let ld = local.prefix_digest(&prefix, bits);
        let rd = remote.prefix_digest(&prefix, bits);
        probes = probes.saturating_add(1);
        bytes = bytes.saturating_add(PREFIX_PROBE_BYTES);

        if ld == rd || rd.count == 0 {
            continue;
        }
        if rd.count <= SYNC_LEAF_THRESHOLD || bits >= 256 {
            for t in remote.as_slice() {
                if prefix_matches(&t.ticket_id, &prefix, bits) && !local.contains_id(&t.ticket_id) {
                    bytes = bytes.saturating_add(TICKET_WIRE_BYTES);
                    match local.insert(*t) {
                        Ok(true) => added += 1,
                        Ok(false) => {}
                        Err(()) => {
                            overflowed = true;
                        }
                    }
                }
            }
        } else if sp + 2 <= MAX_DFS_STACK {
            stack[sp] = (with_prefix_bit(&prefix, bits, true), bits + 1);
            stack[sp + 1] = (with_prefix_bit(&prefix, bits, false), bits + 1);
            sp += 2;
        } else {
            overflowed = true;
        }
    }

    let all_remote_present = remote.as_slice().iter().all(|t| local.contains_id(&t.ticket_id));
    let converged = !overflowed && all_remote_present;
    SyncStats { probes_exchanged: probes, max_depth_reached: max_depth, bytes_transferred: bytes, tickets_added: added, converged }
}

/// Simulates a 2-island partition split (conflicting double-spend vertices `v_a`/`v_b` plus
/// diverging quorum ticket sets) followed by asynchronous radix sync and Snowball convergence.
pub fn simulate_partition_split_merge<const CAP: usize>(
    conflict_domain_id: [u8; 32],
    vertex_a: [u8; 32],
    vertex_b: [u8; 32],
    island_a_count: usize,
    island_a_tickets: &mut RadixTicketSet<CAP>,
    island_b_tickets: &mut RadixTicketSet<CAP>,
    max_rounds: u16,
    seed: u64,
) -> PartitionMergeReport {
    let mut prng = seed;
    let sync_a_to_b = sync_missing_tickets(island_b_tickets, island_a_tickets);
    let sync_b_to_a = sync_missing_tickets(island_a_tickets, island_b_tickets);
    let max_sync_depth = sync_a_to_b.max_depth_reached.max(sync_b_to_a.max_depth_reached).max(1) as u64;
    let mut elapsed_ms = max_sync_depth * (15 + next_bounded(&mut prng, 11) as u64);

    let a_init = island_a_count.min(SIM_NODE_COUNT);
    let mut nodes = [DagConflictSet::new(conflict_domain_id, vertex_a); SIM_NODE_COUNT];
    let (mut confidence, mut pref_idx) = ([[0u16; 2]; SIM_NODE_COUNT], [0usize; SIM_NODE_COUNT]);
    for i in 0..SIM_NODE_COUNT {
        let init_idx = usize::from(i >= a_init);
        pref_idx[i] = init_idx;
        confidence[i][init_idx] = 1;
        nodes[i].preferred_vertex = if init_idx == 0 { vertex_a } else { vertex_b };
        nodes[i].mark_contested();
    }

    let (mut rounds_executed, mut peer_pool) = (0u16, [0usize; SIM_NODE_COUNT - 1]);
    for round in 1..=max_rounds {
        rounds_executed = round;
        let round_rtt_ms = 15 + next_bounded(&mut prng, 11) as u64;
        elapsed_ms = elapsed_ms.saturating_add(round_rtt_ms);
        let snapshot = pref_idx;
        for i in 0..SIM_NODE_COUNT {
            if nodes[i].is_finalized() { continue; }
            let mut p_cursor = 0usize;
            for p in 0..SIM_NODE_COUNT { if p != i { peer_pool[p_cursor] = p; p_cursor += 1; } }
            let (mut votes_a, mut votes_b) = (0usize, 0usize);
            for s in 0..SNOW_K {
                let pick = s + next_bounded(&mut prng, (SIM_NODE_COUNT - 1) - s);
                peer_pool.swap(s, pick);
                if snapshot[peer_pool[s]] == 0 { votes_a += 1; } else { votes_b += 1; }
            }
            let winner_idx = if votes_a >= SNOW_ALPHA { Some(0) } else if votes_b >= SNOW_ALPHA { Some(1) } else { None };
            let (winner_vertex, switch_pref) = match winner_idx {
                Some(w) => {
                    confidence[i][w] = confidence[i][w].saturating_add(1);
                    let sw = w != pref_idx[i] && confidence[i][w] > confidence[i][pref_idx[i]];
                    if sw { pref_idx[i] = w; }
                    (Some(if w == 0 { vertex_a } else { vertex_b }), sw)
                }
                None => (None, false),
            };
            nodes[i].apply_poll_winner(winner_vertex, switch_pref);
        }
        if nodes.iter().all(DagConflictSet::is_finalized) { break; }
    }

    let winning_vertex = nodes[0].preferred_vertex;
    let losing_vertex = if ct_eq_32(&winning_vertex, &vertex_a) { vertex_b } else { vertex_a };
    let finalized_nodes = nodes.iter().filter(|n| n.is_finalized()).count();
    let all_agreed = nodes.iter().all(|n| ct_eq_32(&n.preferred_vertex, &winning_vertex));
    let double_spend_rejected = all_agreed
        && !nodes.iter().any(|n| n.is_finalized() && ct_eq_32(&n.preferred_vertex, &losing_vertex));

    PartitionMergeReport {
        sync_a_to_b,
        sync_b_to_a,
        merged_ticket_count: island_a_tickets.len(),
        rounds_executed,
        total_elapsed_ms: elapsed_ms,
        finalized_nodes,
        winning_vertex,
        double_spend_rejected,
        all_agreed,
    }
}
