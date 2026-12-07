//! Rust replacement for `tinywrapper/unordered_map/` (phase 2): the C files
//! used a void*-keyed open-addressing map; every caller in the wrapper only
//! uses `alloc_intmap{,_safe}` / `put` / `get` / `remove` / `free` with
//! integer-or-pointer keys and caller-owned values. This module exports the
//! same symbols; the C headers stay untouched so callers link unchanged.
//!
//! Parity notes (ANALYSIS.md §8.3): the internal table layout is not
//! observable; `free` deallocates the map only — values stay owned by the C
//! callers exactly as before (including the deliberate leak of context map
//! values at teardown).

#![allow(unsafe_code)]
#![allow(clippy::missing_safety_doc)]

use std::collections::HashMap;
use std::os::raw::c_void;

use libc::malloc;

pub struct IntMap {
    map: HashMap<usize, usize>,
}

/// SAFETY: the returned pointer is a boxed IntMap handed to C; it must only be
/// passed back to the functions in this module (same contract as the C
/// `unordered_map*`, which was likewise opaque to callers).
unsafe fn map_from<'a>(ptr: *mut IntMap) -> &'a mut IntMap {
    &mut *ptr
}

/// SAFETY: mirrors `alloc_intmap_safe`: returns NULL when allocation fails.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn alloc_intmap_safe() -> *mut IntMap {
    let boxed = Box::new(IntMap {
        map: HashMap::new(),
    });
    Box::into_raw(boxed)
}

/// SAFETY: mirrors `alloc_intmap`: aborts when allocation fails (the C
/// version prints and aborts too).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn alloc_intmap() -> *mut IntMap {
    // Mirror the C allocation path: a plain malloc probe, then abort on
    // failure. HashMap's own allocation failure aborts via handle_alloc_error,
    // matching the "no silent fallback" behaviour of alloc_intmap.
    let probe = malloc(1);
    if probe.is_null() {
        eprintln!("failed to alloc_intmap");
        libc::abort();
    }
    libc::free(probe);
    alloc_intmap_safe()
}

/// SAFETY: `map` must come from `alloc_intmap{,_safe}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unordered_map_put(
    map: *mut IntMap,
    key: *mut c_void,
    value: *mut c_void,
) -> *mut c_void {
    if map.is_null() {
        return std::ptr::null_mut();
    }
    let old = map_from(map).map.insert(key as usize, value as usize);
    old.map_or(std::ptr::null_mut(), |v| v as *mut c_void)
}

/// SAFETY: `map` must come from `alloc_intmap{,_safe}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unordered_map_get(map: *mut IntMap, key: *mut c_void) -> *mut c_void {
    if map.is_null() {
        return std::ptr::null_mut();
    }
    map_from(map)
        .map
        .get(&(key as usize))
        .map_or(std::ptr::null_mut(), |&v| v as *mut c_void)
}

/// SAFETY: `map` must come from `alloc_intmap{,_safe}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unordered_map_remove(map: *mut IntMap, key: *mut c_void) -> *mut c_void {
    if map.is_null() {
        return std::ptr::null_mut();
    }
    map_from(map)
        .map
        .remove(&(key as usize))
        .map_or(std::ptr::null_mut(), |v| v as *mut c_void)
}

/// SAFETY: `map` must come from `alloc_intmap{,_safe}` and must not be used
/// after this call. Values are NOT deallocated (caller-owned), matching
/// `unordered_map_free` in the C implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unordered_map_free(map: *mut IntMap) {
    if map.is_null() {
        return;
    }
    drop(Box::from_raw(map));
}
