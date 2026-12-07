//! Rust replacement for the logic of `tinywrapper/texcache.c` (phase 3). The C
//! file stays as a thin glue owning `current_context` access, the
//! `LTW_NO_TEXSTATE_CACHE` flag and `get_textarget_query_param`; it forwards to
//! the `ltw_texcache_*` entry points here. `tex_desc_t` is allocated and freed
//! exclusively by this module (mirroring the original `calloc`/`free`), so no
//! descriptor ever crosses allocators.

#![allow(unsafe_code)]
#![allow(clippy::missing_safety_doc)]

use std::os::raw::{c_int, c_void};

use crate::intmap::{unordered_map_get, unordered_map_put, unordered_map_remove, IntMap};

pub const TEXCACHE_MAX_LEVELS: c_int = 16;
pub const TEXCACHE_MAX_TEXTURE_ID: u32 = 1 << 25;

// Depth/stencil internal formats (GLES3), mirrored from texcache.c.
const GL_DEPTH_COMPONENT16: i32 = 0x81A5;
const GL_DEPTH_COMPONENT24: i32 = 0x81A6;
const GL_DEPTH_COMPONENT32F: i32 = 0x8CAC;
const GL_DEPTH24_STENCIL8: i32 = 0x88F0;
const GL_DEPTH32F_STENCIL8: i32 = 0x8CAD;
const GL_STENCIL_INDEX8: i32 = 0x8D48;

/// Mirror of `tex_desc_t` (texcache.h): `GLint` + 3 × `uint8_t` + padding.
#[repr(C)]
pub struct TexDesc {
    pub internalformat: i32,
    pub known_format: u8,
    pub known_depth: u8,
    pub depth_type: u8,
}

fn texcache_key(texture: u32, level: c_int) -> *mut c_void {
    (((texture as u64) << 6) | (level as u32) as u64) as usize as *mut c_void
}

fn is_depth_or_stencil(internalformat: i32) -> bool {
    matches!(
        internalformat,
        GL_DEPTH_COMPONENT16
            | GL_DEPTH_COMPONENT24
            | GL_DEPTH_COMPONENT32F
            | GL_DEPTH24_STENCIL8
            | GL_DEPTH32F_STENCIL8
            | GL_STENCIL_INDEX8
    )
}

/// SAFETY: `map` comes from `alloc_intmap{,_safe}` (may be NULL); the returned
/// pointer is owned by the texcache map until `ltw_texcache_invalidate` frees
/// it. C callers only read/write the fields.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ltw_texcache_get(
    map: *mut IntMap,
    texture: u32,
    level: c_int,
    create: bool,
) -> *mut TexDesc {
    if map.is_null()
        || !(0..TEXCACHE_MAX_LEVELS).contains(&level)
        || texture == 0
        || texture >= TEXCACHE_MAX_TEXTURE_ID
    {
        return std::ptr::null_mut();
    }
    let key = texcache_key(texture, level);
    let mut desc = unordered_map_get(map, key) as *mut TexDesc;
    if desc.is_null() && create {
        desc = Box::into_raw(Box::new(TexDesc {
            internalformat: 0,
            known_format: 0,
            known_depth: 0,
            depth_type: 0,
        }));
        unordered_map_put(map, key, desc.cast());
    }
    desc
}

/// SAFETY: `map` comes from `alloc_intmap{,_safe}` (may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ltw_texcache_invalidate(map: *mut IntMap, texture: u32) {
    if map.is_null() || texture == 0 || texture >= TEXCACHE_MAX_TEXTURE_ID {
        return;
    }
    for level in 0..TEXCACHE_MAX_LEVELS {
        let desc = unordered_map_remove(map, texcache_key(texture, level)) as *mut TexDesc;
        if !desc.is_null() {
            drop(Box::from_raw(desc));
        }
    }
}

/// SAFETY: `map` comes from `alloc_intmap{,_safe}` (may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ltw_texcache_record(
    map: *mut IntMap,
    texture: u32,
    level: c_int,
    internalformat: i32,
) {
    let desc = ltw_texcache_get(map, texture, level, true);
    if desc.is_null() {
        return;
    }
    (*desc).internalformat = internalformat;
    (*desc).known_format = 1;
    (*desc).known_depth = 1;
    (*desc).depth_type = is_depth_or_stencil(internalformat) as u8;
}

/// SAFETY: `map` comes from `alloc_intmap{,_safe}` (may be NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ltw_texcache_tracked_binding(map: *mut IntMap, query: u32) -> u32 {
    if map.is_null() {
        return 0;
    }
    unordered_map_get(map, query as usize as *mut c_void) as usize as u32
}
