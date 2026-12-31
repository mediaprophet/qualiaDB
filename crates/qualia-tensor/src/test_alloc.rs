// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Test-only thread-local counting allocator for zero-heap hot-path checks.

#![cfg(test)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static ALLOC_CALLS: Cell<u64> = const { Cell::new(0) };
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

#[inline]
fn count_alloc() {
    MEASURING.with(|m| {
        if m.get() {
            ALLOC_CALLS.with(|c| c.set(c.get().wrapping_add(1)));
        }
    });
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_alloc();
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_alloc();
        System.alloc_zeroed(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, old_layout: Layout, new_size: usize) -> *mut u8 {
        count_alloc();
        System.realloc(ptr, old_layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

pub struct AllocGuard {
    start_allocs: u64,
    label: &'static str,
    checked: Cell<bool>,
}

impl AllocGuard {
    pub fn begin(label: &'static str) -> Self {
        let start_allocs = ALLOC_CALLS.with(|c| c.get());
        MEASURING.with(|m| m.set(true));
        Self {
            start_allocs,
            label,
            checked: Cell::new(false),
        }
    }

    pub fn check(&self) -> Result<(), String> {
        self.checked.set(true);
        MEASURING.with(|m| m.set(false));
        let end_allocs = ALLOC_CALLS.with(|c| c.get());
        let delta = end_allocs.saturating_sub(self.start_allocs);
        if delta != 0 {
            return Err(format!(
                "{}: {delta} heap alloc call(s) detected — hot path must be zero-heap",
                self.label
            ));
        }
        Ok(())
    }
}

impl Drop for AllocGuard {
    fn drop(&mut self) {
        if !self.checked.get() {
            MEASURING.with(|m| m.set(false));
            if !std::thread::panicking() {
                if let Err(msg) = self.check() {
                    panic!("{msg}");
                }
            }
        }
    }
}

/// Assert that `f` performs zero raw heap allocations on the current thread.
pub fn assert_zero_alloc<F: FnOnce()>(label: &'static str, f: F) {
    let guard = AllocGuard::begin(label);
    f();
    guard.check().expect("zero-alloc assertion failed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec_push_triggers_alloc_failure() {
        let guard = AllocGuard::begin("vec_push_probe");
        let mut v = Vec::new();
        v.push(1u32);
        let err = guard.check().expect_err("Vec::push must be caught");
        assert!(err.contains("vec_push_probe"));
        assert!(err.contains("zero-heap"));
    }

    #[test]
    fn stack_only_passes_zero_alloc() {
        assert_zero_alloc("stack_only_probe", || {
            let mut acc = 0u64;
            for i in 0..8u64 {
                acc = acc.wrapping_add(i);
            }
            assert_eq!(acc, 28);
        });
    }
}
