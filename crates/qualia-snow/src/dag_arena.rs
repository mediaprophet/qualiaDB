// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Fixed-slab zero-heap Avalanche DAG conflict arena with iterative transitive chit accumulation.

use crate::{
    ct_eq_32, AvalancheVertexHeader, CONFLICT_FLAG_CONTESTED, CONFLICT_FLAG_FINALIZED, SNOW_BETA_1,
    SNOW_BETA_2,
};

const NONE_IDX: u16 = u16::MAX;

/// Errors returned by [`DagArena`] insertion and poll operations.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ArenaError {
    ArenaFull,
    InvalidVertexHeader,
    DuplicateVertex,
    InvalidVertexIndex,
    VertexRejected,
    CapacityOutOfRange,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct VertexSlot {
    header: AvalancheVertexHeader,
    domain_idx: u16,
    parent_indices: [u16; 4],
    chits: u32,
    confidence: u32,
    accepted: u8,
    rejected: u8,
    occupied: u8,
}

impl VertexSlot {
    const EMPTY: Self = Self {
        header: AvalancheVertexHeader {
            vertex_id: [0u8; 32],
            parent_vertices: [[0u8; 32]; 4],
            parent_count: 0,
            payload_kind: 0,
            reserved_align: [0u8; 6],
            pouw_epoch_ref: 0,
            shacl_policy_root: [0u8; 32],
        },
        domain_idx: NONE_IDX,
        parent_indices: [NONE_IDX; 4],
        chits: 0,
        confidence: 0,
        accepted: 0,
        rejected: 0,
        occupied: 0,
    };
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct ConflictDomainSlot {
    conflict_domain_id: [u8; 32],
    preferred_idx: u16,
    last_polled_idx: u16,
    preferred_confidence: u32,
    consecutive_counter: u16,
    state_flags: u16,
    member_count: u16,
    occupied: u8,
}

impl ConflictDomainSlot {
    const EMPTY: Self = Self {
        conflict_domain_id: [0u8; 32],
        preferred_idx: NONE_IDX,
        last_polled_idx: NONE_IDX,
        preferred_confidence: 0,
        consecutive_counter: 0,
        state_flags: 0,
        member_count: 0,
        occupied: 0,
    };

    #[inline]
    const fn is_finalized(&self) -> bool {
        (self.state_flags & CONFLICT_FLAG_FINALIZED) != 0
    }

    #[inline]
    const fn finality_threshold(&self) -> u16 {
        if (self.state_flags & CONFLICT_FLAG_CONTESTED) != 0 {
            SNOW_BETA_2
        } else {
            SNOW_BETA_1
        }
    }
}

/// Summary metrics for a [`DagArena`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DagArenaStats {
    pub vertex_count: usize,
    pub domain_count: usize,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub finalized_domains: usize,
}

/// Fixed-capacity zero-heap Avalanche DAG arena supporting transitive chit propagation and
/// conflict-set finality without recursion or dynamic allocation.
pub struct DagArena<const CAP: usize> {
    vertices: [VertexSlot; CAP],
    domains: [ConflictDomainSlot; CAP],
    vertex_count: usize,
    domain_count: usize,
}

impl<const CAP: usize> Default for DagArena<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> DagArena<CAP> {
    /// Creates an empty fixed-slab DAG arena (`CAP < u16::MAX`).
    #[inline]
    pub const fn new() -> Self {
        assert!(CAP > 0 && CAP < (u16::MAX as usize), "DagArena CAP must be in 1..65535");
        Self {
            vertices: [VertexSlot::EMPTY; CAP],
            domains: [ConflictDomainSlot::EMPTY; CAP],
            vertex_count: 0,
            domain_count: 0,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.vertex_count
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.vertex_count == 0
    }

    /// Looks up the slot index of `vertex_id`, returning `None` if absent.
    pub fn find_vertex(&self, vertex_id: &[u8; 32]) -> Option<usize> {
        let mut i = 0usize;
        while i < self.vertex_count {
            if self.vertices[i].occupied != 0 && ct_eq_32(&self.vertices[i].header.vertex_id, vertex_id) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn find_or_create_domain(&mut self, domain_id: &[u8; 32], first_vertex_idx: u16) -> Result<usize, ArenaError> {
        let mut i = 0usize;
        while i < self.domain_count {
            if ct_eq_32(&self.domains[i].conflict_domain_id, domain_id) {
                return Ok(i);
            }
            i += 1;
        }
        if self.domain_count >= CAP {
            return Err(ArenaError::ArenaFull);
        }
        let idx = self.domain_count;
        self.domains[idx] = ConflictDomainSlot {
            conflict_domain_id: *domain_id,
            preferred_idx: first_vertex_idx,
            last_polled_idx: NONE_IDX,
            preferred_confidence: 0,
            consecutive_counter: 0,
            state_flags: 0,
            member_count: 0,
            occupied: 1,
        };
        self.domain_count += 1;
        Ok(idx)
    }

    /// Inserts a structurally valid vertex into `conflict_domain`, linking any in-arena parents.
    pub fn insert_vertex(
        &mut self,
        header: AvalancheVertexHeader,
        conflict_domain: [u8; 32],
    ) -> Result<usize, ArenaError> {
        if CAP >= u16::MAX as usize {
            return Err(ArenaError::CapacityOutOfRange);
        }
        if !header.verify_structure() {
            return Err(ArenaError::InvalidVertexHeader);
        }
        if self.find_vertex(&header.vertex_id).is_some() {
            return Err(ArenaError::DuplicateVertex);
        }
        if self.vertex_count >= CAP {
            return Err(ArenaError::ArenaFull);
        }

        let idx = self.vertex_count;
        let domain_idx = self.find_or_create_domain(&conflict_domain, idx as u16)?;
        let mut parent_indices = [NONE_IDX; 4];
        let mut p = 0usize;
        while p < header.parent_count as usize {
            if let Some(p_idx) = self.find_vertex(&header.parent_vertices[p]) {
                parent_indices[p] = p_idx as u16;
            }
            p += 1;
        }

        let domain = &mut self.domains[domain_idx];
        domain.member_count = domain.member_count.saturating_add(1);
        let rejected = if domain.is_finalized() {
            1
        } else {
            if domain.member_count > 1 {
                domain.state_flags |= CONFLICT_FLAG_CONTESTED;
            }
            0
        };

        self.vertices[idx] = VertexSlot {
            header,
            domain_idx: domain_idx as u16,
            parent_indices,
            chits: 0,
            confidence: 0,
            accepted: 0,
            rejected,
            occupied: 1,
        };
        self.vertex_count += 1;
        Ok(idx)
    }

    /// Returns `true` when `vertex_idx` and every in-arena ancestor are preferred in their domains.
    pub fn is_strongly_preferred(&self, vertex_idx: usize) -> bool {
        if vertex_idx >= self.vertex_count || self.vertices[vertex_idx].rejected != 0 {
            return false;
        }
        let mut worklist = [0u16; CAP];
        let mut visited = [0u8; CAP];
        let mut sp = 1usize;
        worklist[0] = vertex_idx as u16;
        visited[vertex_idx] = 1;

        while sp > 0 {
            sp -= 1;
            let cur = worklist[sp] as usize;
            let v = &self.vertices[cur];
            if v.rejected != 0 {
                return false;
            }
            let d = &self.domains[v.domain_idx as usize];
            if d.preferred_idx != cur as u16 {
                return false;
            }
            for &p_idx in &v.parent_indices {
                if p_idx != NONE_IDX && visited[p_idx as usize] == 0 {
                    visited[p_idx as usize] = 1;
                    worklist[sp] = p_idx;
                    sp += 1;
                }
            }
        }
        true
    }

    fn reject_conflicting_siblings(&mut self, domain_idx: u16, winner_idx: usize) {
        let mut i = 0usize;
        while i < self.vertex_count {
            if i != winner_idx && self.vertices[i].domain_idx == domain_idx {
                self.vertices[i].rejected = 1;
                self.vertices[i].accepted = 0;
            }
            i += 1;
        }
    }

    /// Records a Snowball poll outcome on `vertex_idx` and iteratively propagates transitive chits
    /// through all in-arena ancestors (cycle-safe; each ancestor increments at most once per poll).
    pub fn record_poll_chit(&mut self, vertex_idx: usize, strongly_preferred: bool) -> Result<(), ArenaError> {
        if vertex_idx >= self.vertex_count {
            return Err(ArenaError::InvalidVertexIndex);
        }
        if self.vertices[vertex_idx].rejected != 0 {
            return Err(ArenaError::VertexRejected);
        }
        if !strongly_preferred {
            let d_idx = self.vertices[vertex_idx].domain_idx as usize;
            if !self.domains[d_idx].is_finalized() {
                self.domains[d_idx].consecutive_counter = 0;
            }
            return Ok(());
        }

        self.vertices[vertex_idx].chits = self.vertices[vertex_idx].chits.saturating_add(1);
        let mut worklist = [0u16; CAP];
        let mut visited = [0u8; CAP];
        let mut sp = 1usize;
        worklist[0] = vertex_idx as u16;
        visited[vertex_idx] = 1;

        while sp > 0 {
            sp -= 1;
            let cur = worklist[sp] as usize;
            self.vertices[cur].confidence = self.vertices[cur].confidence.saturating_add(1);
            let cur_conf = self.vertices[cur].confidence;
            let d_idx = self.vertices[cur].domain_idx;
            let mut finalize_winner = false;
            {
                let d = &mut self.domains[d_idx as usize];
                if !d.is_finalized() {
                    if cur_conf > d.preferred_confidence {
                        d.preferred_confidence = cur_conf;
                        d.preferred_idx = cur as u16;
                    }
                    if d.preferred_idx == cur as u16 {
                        if d.last_polled_idx == cur as u16 {
                            d.consecutive_counter = d.consecutive_counter.saturating_add(1);
                        } else {
                            d.last_polled_idx = cur as u16;
                            d.consecutive_counter = 1;
                        }
                        if d.consecutive_counter >= d.finality_threshold() {
                            d.state_flags |= CONFLICT_FLAG_FINALIZED;
                            finalize_winner = true;
                        }
                    }
                }
            }
            if finalize_winner {
                self.vertices[cur].accepted = 1;
                self.reject_conflicting_siblings(d_idx, cur);
            }
            let parents = self.vertices[cur].parent_indices;
            for p_idx in parents {
                if p_idx != NONE_IDX && visited[p_idx as usize] == 0 {
                    visited[p_idx as usize] = 1;
                    worklist[sp] = p_idx;
                    sp += 1;
                }
            }
        }
        Ok(())
    }

    #[inline]
    pub fn vertex_chits(&self, vertex_idx: usize) -> Option<u32> {
        self.vertices.get(vertex_idx).filter(|v| v.occupied != 0).map(|v| v.chits)
    }

    #[inline]
    pub fn vertex_confidence(&self, vertex_idx: usize) -> Option<u32> {
        self.vertices.get(vertex_idx).filter(|v| v.occupied != 0).map(|v| v.confidence)
    }

    #[inline]
    pub fn is_accepted(&self, vertex_idx: usize) -> bool {
        vertex_idx < self.vertex_count && self.vertices[vertex_idx].accepted != 0
    }

    #[inline]
    pub fn is_rejected(&self, vertex_idx: usize) -> bool {
        vertex_idx < self.vertex_count && self.vertices[vertex_idx].rejected != 0
    }

    /// Returns arena-wide counters covering vertices, domains, accepted, and rejected entries.
    pub fn stats(&self) -> DagArenaStats {
        let mut accepted_count = 0usize;
        let mut rejected_count = 0usize;
        for i in 0..self.vertex_count {
            accepted_count += usize::from(self.vertices[i].accepted != 0);
            rejected_count += usize::from(self.vertices[i].rejected != 0);
        }
        let mut finalized_domains = 0usize;
        for i in 0..self.domain_count {
            finalized_domains += usize::from(self.domains[i].is_finalized());
        }
        DagArenaStats {
            vertex_count: self.vertex_count,
            domain_count: self.domain_count,
            accepted_count,
            rejected_count,
            finalized_domains,
        }
    }
}
