#![allow(unsafe_code)]
use crate::screen::{Shown, FRAMES};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

pub struct Counting;

impl Counting {
    pub fn a_frame(shown: &mut Shown) -> u64 {
        let mut counts: Vec<u64> = (0..FRAMES).map(|_| Self::during(|| shown.step())).collect();
        counts.sort_unstable();
        counts[counts.len() / 2]
    }

    pub fn during<T>(work: impl FnOnce() -> T) -> u64 {
        let before = Self::so_far();
        let _ = work();
        Self::so_far() - before
    }

    fn so_far() -> u64 {
        COUNT.with(Cell::get)
    }

    fn count() {
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::count();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        Self::count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}
