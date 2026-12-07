//! LTW hot-path kernels: FNV-1a hashing, shader conversion cache and
//! GL_UNSIGNED_BYTE texture conversion. Exposed to the C wrapper through a
//! stable C ABI; the same symbols are also provided by ltwperf_fallback.c
//! when the toolchain cannot build this crate.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SHADER_CACHE_MAX_ENTRIES: usize = 4096;

struct ShaderCache {
    map: HashMap<u64, &'static [u8]>,
}

static SHADER_CACHE: OnceLock<Mutex<ShaderCache>> = OnceLock::new();

fn shader_cache() -> &'static Mutex<ShaderCache> {
    SHADER_CACHE.get_or_init(|| Mutex::new(ShaderCache { map: HashMap::new() }))
}

const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a(data: &[u8], seed: u64) -> u64 {
    let mut hash = seed;
    for &byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[no_mangle]
pub extern "C" fn ltwperf_fnv1a(data: *const u8, len: usize, seed: u64) -> u64 {
    if data.is_null() {
        return seed;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    fnv1a(bytes, seed)
}

/// Returns a pointer to the cached converted source for `key`, or NULL.
/// The returned pointer stays valid for the lifetime of the process.
#[no_mangle]
pub extern "C" fn ltwperf_shader_cache_get(key: u64) -> *const std::os::raw::c_char {
    let cache = match shader_cache().lock() {
        Ok(cache) => cache,
        Err(poisoned) => poisoned.into_inner(),
    };
    match cache.map.get(&key) {
        Some(value) => value.as_ptr() as *const std::os::raw::c_char,
        None => std::ptr::null(),
    }
}

/// Copies `value` into the cache under `key`. Insertions stop once the cache
/// is full; existing entries are never evicted.
#[no_mangle]
pub extern "C" fn ltwperf_shader_cache_put(key: u64, value: *const std::os::raw::c_char, len: usize) {
    if value.is_null() || len == 0 {
        return;
    }
    let bytes = unsafe { std::slice::from_raw_parts(value as *const u8, len) };
    let cache = match shader_cache().lock() {
        Ok(cache) => cache,
        Err(poisoned) => poisoned.into_inner(),
    };
    if cache.map.contains_key(&key) {
        return;
    }
    if cache.map.len() >= SHADER_CACHE_MAX_ENTRIES {
        return;
    }
    let mut owned = Vec::with_capacity(len + 1);
    owned.extend_from_slice(bytes);
    owned.push(0);
    let leaked: &'static [u8] = Box::leak(owned.into_boxed_slice());
    let mut cache = cache;
    cache.map.insert(key, leaked);
}

#[repr(C)]
pub struct LtwSwizzle {
    pub indices: [u8; 4],
}

fn row_stride(unpack_row_length: u32, in_channels: u32, alignment: u32) -> u32 {
    let raw = unpack_row_length * in_channels;
    if alignment <= 1 {
        raw
    } else {
        raw.div_ceil(alignment) * alignment
    }
}

/// GL_UNSIGNED_BYTE input conversion into tightly packed GLubyte output.
///
/// Replicates the CONVERT(GLubyte, ...) macro from conversion.h:
/// output width is `width_out` pixels, rows are read with the unpack-aligned
/// stride. `in_channels` must be 3 (RGB) or 4 (RGBA). Returns 1 when the
/// conversion was performed, 0 when the caller should use its own path.
#[no_mangle]
pub extern "C" fn ltwperf_convert_ubyte(
    in_ptr: *const u8,
    unpack_row_length: u32,
    height: u32,
    width_out: u32,
    out_ptr: *mut u8,
    swizzle_ptr: *const LtwSwizzle,
    in_channels: u32,
    alignment: u32,
) -> i32 {
    if in_ptr.is_null() || out_ptr.is_null() || swizzle_ptr.is_null() {
        return 0;
    }
    if unpack_row_length == 0 || height == 0 || width_out == 0 {
        return 1;
    }
    if in_channels != 3 && in_channels != 4 {
        return 0;
    }
    let swizzle = unsafe { &*swizzle_ptr };
    let stride = row_stride(unpack_row_length, in_channels, alignment.max(1)) as usize;
    let in_rows =
        unsafe { std::slice::from_raw_parts(in_ptr, stride * (height as usize - 1) + unpack_row_length as usize * in_channels as usize) };
    let out_rows = unsafe { std::slice::from_raw_parts_mut(out_ptr, width_out as usize * 4 * height as usize) };
    let indices = &swizzle.indices;

    if in_channels == 4 {
        let row_bytes = unpack_row_length as usize * 4;
        let identity = indices[0] == 0 && indices[1] == 1 && indices[2] == 2 && indices[3] == 3;
        for y in 0..height as usize {
            let in_row = &in_rows[y * stride..y * stride + row_bytes];
            let out_row = &mut out_rows[y * width_out as usize * 4..(y + 1) * width_out as usize * 4];
            if identity {
                let copy_len = width_out as usize * 4;
                out_row[..copy_len].copy_from_slice(&in_row[..copy_len]);
            } else {
                for x in 0..width_out as usize {
                    let base = x * 4;
                    out_row[base] = in_row[base + indices[0] as usize];
                    out_row[base + 1] = in_row[base + indices[1] as usize];
                    out_row[base + 2] = in_row[base + indices[2] as usize];
                    out_row[base + 3] = in_row[base + indices[3] as usize];
                }
            }
        }
    } else {
        for y in 0..height as usize {
            let in_row = &in_rows[y * stride..y * stride + unpack_row_length as usize * 3];
            let out_row = &mut out_rows[y * width_out as usize * 4..(y + 1) * width_out as usize * 4];
            for x in 0..width_out as usize {
                let in_base = x * 3;
                let out_base = x * 4;
                out_row[out_base] = in_row[in_base + indices[0] as usize];
                out_row[out_base + 1] = in_row[in_base + indices[1] as usize];
                out_row[out_base + 2] = in_row[in_base + indices[2] as usize];
                out_row[out_base + 3] = 255;
            }
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_reference_vectors() {
        assert_eq!(fnv1a(b"", 0xcbf2_9ce4_8422_2325), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a", 0xcbf2_9ce4_8422_2325), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar", 0xcbf2_9ce4_8422_2325), 0x85944171f73967e8);
    }

    #[test]
    fn shader_cache_roundtrip() {
        let key = 0x1234_5678_9abc_def0u64;
        let value = b"void main() {}";
        ltwperf_shader_cache_put(key, value.as_ptr() as *const _, value.len());
        let got = ltwperf_shader_cache_get(key);
        assert!(!got.is_null());
        let got_bytes = unsafe { std::slice::from_raw_parts(got as *const u8, value.len() + 1) };
        assert_eq!(&got_bytes[..value.len()], value);
        assert_eq!(got_bytes[value.len()], 0);
        assert!(ltwperf_shader_cache_get(0xdead_beef_dead_beef).is_null());
    }

    #[test]
    fn convert_rgba_identity_is_copy() {
        let swizzle = LtwSwizzle { indices: [0, 1, 2, 3] };
        let input: [u8; 8] = [10, 20, 30, 40, 50, 60, 70, 80];
        let mut output = [0u8; 8];
        let rc = ltwperf_convert_ubyte(
            input.as_ptr(), 2, 1, 2, output.as_mut_ptr(), &swizzle, 4, 4,
        );
        assert_eq!(rc, 1);
        assert_eq!(output, input);
    }

    #[test]
    fn convert_bgra_swizzle() {
        let swizzle = LtwSwizzle { indices: [2, 1, 0, 3] };
        let input: [u8; 4] = [1, 2, 3, 4];
        let mut output = [0u8; 4];
        let rc = ltwperf_convert_ubyte(
            input.as_ptr(), 1, 1, 1, output.as_mut_ptr(), &swizzle, 4, 4,
        );
        assert_eq!(rc, 1);
        assert_eq!(output, [3, 2, 1, 4]);
    }

    #[test]
    fn convert_rgb_expands_alpha() {
        let swizzle = LtwSwizzle { indices: [0, 1, 2, 3] };
        let input: [u8; 6] = [1, 2, 3, 4, 5, 6];
        let mut output = [9u8; 8];
        let rc = ltwperf_convert_ubyte(
            input.as_ptr(), 2, 1, 2, output.as_mut_ptr(), &swizzle, 3, 4,
        );
        assert_eq!(rc, 1);
        assert_eq!(output, [1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn convert_rgb_honors_row_stride() {
        // unpack_row_length 4 (padded row of 12 bytes), width_out 2, height 2
        let swizzle = LtwSwizzle { indices: [0, 1, 2, 3] };
        let input: [u8; 24] = [
            1, 2, 3, 4, 5, 6, 9, 9, 9, 9, 9, 9,
            7, 8, 9, 10, 11, 12, 9, 9, 9, 9, 9, 9,
        ];
        let mut output = [0u8; 16];
        let rc = ltwperf_convert_ubyte(
            input.as_ptr(), 4, 2, 2, output.as_mut_ptr(), &swizzle, 3, 4,
        );
        assert_eq!(rc, 1);
        assert_eq!(output, [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]);
    }

    #[test]
    fn convert_unsupported_channels() {
        let swizzle = LtwSwizzle { indices: [0, 1, 2, 3] };
        let input = [0u8; 2];
        let mut output = [0u8; 8];
        let rc = ltwperf_convert_ubyte(
            input.as_ptr(), 1, 1, 1, output.as_mut_ptr(), &swizzle, 2, 4,
        );
        assert_eq!(rc, 0);
    }
}
