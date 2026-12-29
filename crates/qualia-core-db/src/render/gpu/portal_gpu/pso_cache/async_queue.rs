// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Bounded asynchronous PSO warm-up queue (`Queued -> Compiling -> Ready | FailedFallback`).
//!
//! Coordinates non-blocking pipeline compilation (`createRenderPipelineAsync` /
//! `KHR_parallel_shader_compile`) while exposing a deterministic fallback handle until ready.

use super::PsoCacheKey;
use std::collections::{BTreeMap, VecDeque};

/// Opaque handle referencing a resident compiled or fallback pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PipelineHandle(pub u64);

/// Lifecycle state of one pipeline compilation request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PsoCompileState {
    Queued,
    Compiling,
    Ready(PipelineHandle),
    FailedFallback {
        fallback: PipelineHandle,
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsoQueueError {
    CapacityExceeded,
    UnknownKey,
    InvalidTransition,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarmupStats {
    pub queued: usize,
    pub compiling: usize,
    pub ready: usize,
    pub failed_fallback: usize,
    pub total_entries: usize,
    pub in_flight_limit: usize,
}

struct QueueEntry {
    state: PsoCompileState,
    fallback: PipelineHandle,
}

/// Bounded state-machine queue scheduling asynchronous PSO warm-up work.
pub struct AsyncPsoWarmupQueue {
    max_in_flight: usize,
    max_total_entries: usize,
    in_flight: usize,
    fifo: VecDeque<PsoCacheKey>,
    entries: BTreeMap<PsoCacheKey, QueueEntry>,
}

impl AsyncPsoWarmupQueue {
    pub fn new(max_in_flight: usize, max_total_entries: usize) -> Self {
        Self {
            max_in_flight: max_in_flight.max(1),
            max_total_entries: max_total_entries.max(1),
            in_flight: 0,
            fifo: VecDeque::new(),
            entries: BTreeMap::new(),
        }
    }

    /// Enqueues `key` with its deterministic `fallback` handle (deduplicates existing keys).
    /// Returns `Ok(true)` if newly queued, `Ok(false)` if already tracked.
    pub fn enqueue(
        &mut self,
        key: PsoCacheKey,
        fallback: PipelineHandle,
    ) -> Result<bool, PsoQueueError> {
        if self.entries.contains_key(&key) {
            return Ok(false);
        }
        if self.entries.len() >= self.max_total_entries {
            return Err(PsoQueueError::CapacityExceeded);
        }
        self.entries.insert(
            key,
            QueueEntry {
                state: PsoCompileState::Queued,
                fallback,
            },
        );
        self.fifo.push_back(key);
        Ok(true)
    }

    /// Pops the next queued key into `Compiling` if `in_flight < max_in_flight`.
    pub fn begin_next(&mut self) -> Option<PsoCacheKey> {
        if self.in_flight >= self.max_in_flight {
            return None;
        }
        while let Some(key) = self.fifo.pop_front() {
            if let Some(entry) = self.entries.get_mut(&key) {
                if entry.state == PsoCompileState::Queued {
                    entry.state = PsoCompileState::Compiling;
                    self.in_flight += 1;
                    return Some(key);
                }
            }
        }
        None
    }

    /// Marks a `Compiling` entry as `Ready(handle)`.
    pub fn mark_ready(
        &mut self,
        key: &PsoCacheKey,
        handle: PipelineHandle,
    ) -> Result<(), PsoQueueError> {
        let entry = self.entries.get_mut(key).ok_or(PsoQueueError::UnknownKey)?;
        if entry.state != PsoCompileState::Compiling {
            return Err(PsoQueueError::InvalidTransition);
        }
        entry.state = PsoCompileState::Ready(handle);
        self.in_flight = self.in_flight.saturating_sub(1);
        Ok(())
    }

    /// Marks a `Compiling` entry as `FailedFallback`, preserving its deterministic fallback handle.
    pub fn mark_failed(
        &mut self,
        key: &PsoCacheKey,
        reason: impl Into<String>,
    ) -> Result<PipelineHandle, PsoQueueError> {
        let entry = self.entries.get_mut(key).ok_or(PsoQueueError::UnknownKey)?;
        if entry.state != PsoCompileState::Compiling {
            return Err(PsoQueueError::InvalidTransition);
        }
        let fallback = entry.fallback;
        entry.state = PsoCompileState::FailedFallback {
            fallback,
            reason: reason.into(),
        };
        self.in_flight = self.in_flight.saturating_sub(1);
        Ok(fallback)
    }

    /// Returns the compiled handle when `Ready`, or the deterministic fallback while
    /// `Queued`, `Compiling`, or `FailedFallback`.
    pub fn active_handle(&self, key: &PsoCacheKey) -> Option<PipelineHandle> {
        self.entries.get(key).map(|e| match e.state {
            PsoCompileState::Ready(h) => h,
            PsoCompileState::Queued
            | PsoCompileState::Compiling
            | PsoCompileState::FailedFallback { .. } => e.fallback,
        })
    }

    pub fn state(&self, key: &PsoCacheKey) -> Option<&PsoCompileState> {
        self.entries.get(key).map(|e| &e.state)
    }

    pub fn stats(&self) -> WarmupStats {
        let mut s = WarmupStats {
            total_entries: self.entries.len(),
            in_flight_limit: self.max_in_flight,
            ..WarmupStats::default()
        };
        for e in self.entries.values() {
            match e.state {
                PsoCompileState::Queued => s.queued += 1,
                PsoCompileState::Compiling => s.compiling += 1,
                PsoCompileState::Ready(_) => s.ready += 1,
                PsoCompileState::FailedFallback { .. } => s.failed_fallback += 1,
            }
        }
        s
    }
}
