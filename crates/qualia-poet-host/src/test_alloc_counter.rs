// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Thread-local allocation counter for `qualia-poet-host` unit tests, mirroring
//! `qualia-core-db`'s `allocation_counter` for zero-heap verification.

#![cfg(test)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static ALLOC_CALLS: Cell<u64> = const { Cell::new(0) };
    static DEALLOC_CALLS: Cell<u64> = const { Cell::new(0) };
    static BYTES_ALLOCATED: Cell<u64> = const { Cell::new(0) };
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MEASURING.with(|m| {
            if m.get() {
                ALLOC_CALLS.with(|c| c.set(c.get().wrapping_add(1)));
                BYTES_ALLOCATED.with(|b| b.set(b.get().wrapping_add(layout.size() as u64)));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        MEASURING.with(|m| {
            if m.get() {
                DEALLOC_CALLS.with(|c| c.set(c.get().wrapping_add(1)));
            }
        });
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        MEASURING.with(|m| {
            if m.get() {
                ALLOC_CALLS.with(|c| c.set(c.get().wrapping_add(1)));
                DEALLOC_CALLS.with(|c| c.set(c.get().wrapping_add(1)));
                BYTES_ALLOCATED.with(|b| b.set(b.get().wrapping_add(new_size as u64)));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

pub struct AllocGuard {
    label: &'static str,
    strict: bool,
    start_allocs: u64,
    start_deallocs: u64,
    start_bytes: u64,
    checked: bool,
}

impl AllocGuard {
    pub fn begin(label: &'static str, strict: bool) -> Self {
        let start_allocs = ALLOC_CALLS.with(Cell::get);
        let start_deallocs = DEALLOC_CALLS.with(Cell::get);
        let start_bytes = BYTES_ALLOCATED.with(Cell::get);
        MEASURING.with(|m| m.set(true));
        Self {
            label,
            strict,
            start_allocs,
            start_deallocs,
            start_bytes,
            checked: false,
        }
    }

    pub fn check(mut self) -> Result<(), String> {
        self.checked = true;
        MEASURING.with(|m| m.set(false));
        let allocs = ALLOC_CALLS.with(Cell::get).wrapping_sub(self.start_allocs);
        let deallocs = DEALLOC_CALLS
            .with(Cell::get)
            .wrapping_sub(self.start_deallocs);
        let bytes = BYTES_ALLOCATED
            .with(Cell::get)
            .wrapping_sub(self.start_bytes);
        let violated = if self.strict {
            allocs > 0 || deallocs > 0
        } else {
            allocs != deallocs
        };
        if violated {
            Err(format!(
                "zero-alloc violation in `{}`: allocs={allocs} deallocs={deallocs} bytes={bytes}",
                self.label
            ))
        } else {
            Ok(())
        }
    }
}

impl Drop for AllocGuard {
    fn drop(&mut self) {
        if !self.checked {
            MEASURING.with(|m| m.set(false));
        }
    }
}

pub fn assert_zero_alloc<R>(label: &'static str, f: impl FnOnce() -> R) -> R {
    let guard = AllocGuard::begin(label, true);
    let out = f();
    guard.check().unwrap_or_else(|msg| panic!("{msg}"));
    out
}
