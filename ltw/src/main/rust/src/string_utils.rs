//! C-ABI port of `tinywrapper/string_utils.c` (phase 1).
//!
//! SAFETY: every function mirrors the original C memory sequence byte-for-byte
//! (realloc only when the C `gl4es_resize_if_needed` would realloc, same
//! memmove/memcpy order, same scan-resume points) so that shader text written
//! through these functions stays identical to the C build, including its
//! edge-case behaviour (e.g. `InplaceReplaceByIndex` with `endIndex <
//! startIndex`). The unsafe surface is confined to this module. Differential
//! tests in `tests/golden_string_utils.rs` replay golden output generated from
//! the original C sources (`tools/oracle/`).

#![allow(unsafe_code)]
// The C-ABI surface documents the buffer contract once at module level (each
// function mirrors a string_utils.c function of the same name).
#![allow(clippy::missing_safety_doc)]
// Parameter names mirror the C ABI signatures byte-for-byte.
#![allow(non_snake_case)]

use std::os::raw::{c_char, c_int};

use libc::{memcpy, memmove, realloc, strcat, strchr, strlen, strstr};

/// Mirrors `AllSeparators` in string_utils.c, exported under the same symbol
/// name so existing C callers keep linking unchanged. The C symbol is a
/// `const char*` pointing at a NUL-terminated literal, so the exported static
/// must hold a pointer, not the array itself.
static SEPARATORS: [c_char; 31] = build_separators();

const SEPARATOR_BYTES: &[u8] = b" \t\n\r.,;()[]{}-<>+*/%&\\\"'^$=!:?";

const fn build_separators() -> [c_char; 31] {
    let mut out = [0 as c_char; 31];
    let mut i = 0;
    while i < SEPARATOR_BYTES.len() {
        out[i] = SEPARATOR_BYTES[i] as c_char;
        i += 1;
    }
    out
}

#[repr(transparent)]
pub struct CStrPtr(*const c_char);
// SAFETY: points at the immutable SEPARATORS literal.
unsafe impl Sync for CStrPtr {}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub static AllSeparators: CStrPtr = CStrPtr(SEPARATORS.as_ptr());

/// SAFETY: `p` points into the NUL-terminated buffer at `base`; mirrors the
/// C boundary check `strchr(AllSeparators, p[lS]) != NULL && (p == pBuffer ||
/// strchr(AllSeparators, p[-1]) != NULL)` (strchr also matches the NUL).
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
unsafe fn boundary_ok(base: *const c_char, p: *const c_char, ls: usize) -> bool {
    if strchr(SEPARATORS.as_ptr(), (*p.add(ls)).into()).is_null() {
        return false;
    }
    p == base || !strchr(SEPARATORS.as_ptr(), (*p.offset(-1)).into()).is_null()
}

/// SAFETY: `pBuffer` is a malloc'd buffer with an allocated size of at least
/// `*size` bytes, exactly as in string_utils.c.
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_resize_if_needed(
    pBuffer: *mut c_char,
    size: *mut c_int,
    addsize: c_int,
) -> *mut c_char {
    let newsize = strlen(pBuffer) as c_int + addsize + 1;
    if newsize > *size {
        let p = realloc(pBuffer.cast(), newsize as usize) as *mut c_char;
        *size = newsize;
        p
    } else {
        pBuffer
    }
}

/// SAFETY: `pBuffer`/`size` follow the string_utils.c convention (malloc'd,
/// NUL-terminated, `*size` = allocated size).
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_inplace_replace(
    pBuffer: *mut c_char,
    size: *mut c_int,
    s: *const c_char,
    d: *const c_char,
) -> *mut c_char {
    let ls = strlen(s);
    let ld = strlen(d);
    let count = gl4es_count_string(pBuffer, s);
    let buf = gl4es_resize_if_needed(
        pBuffer,
        size,
        (ld as c_int - ls as c_int).wrapping_mul(count as c_int),
    );
    let mut p = buf;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            break;
        }
        if boundary_ok(buf, p, ls) {
            memmove(p.add(ld).cast(), p.add(ls).cast(), strlen(p) - ls + 1);
            memcpy(p.cast(), d.cast(), ld);
            p = p.add(ld);
        } else {
            p = p.add(ls);
        }
    }
    buf
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_inplace_replace_simple(
    pBuffer: *mut c_char,
    size: *mut c_int,
    s: *const c_char,
    d: *const c_char,
) -> *mut c_char {
    let ls = strlen(s);
    let ld = strlen(d);
    let count = gl4es_countstring_simple(pBuffer, s);
    let buf = gl4es_resize_if_needed(
        pBuffer,
        size,
        (ld as c_int - ls as c_int).wrapping_mul(count as c_int),
    );
    let mut p = buf;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            break;
        }
        memmove(p.add(ld).cast(), p.add(ls).cast(), strlen(p) - ls + 1);
        memcpy(p.cast(), d.cast(), ld);
        p = p.add(ld);
    }
    buf
}

/// SAFETY: `startIndex`/`endIndex` are trusted exactly as in the C code, which
/// performs unchecked pointer arithmetic on them.
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn InplaceReplaceByIndex(
    pBuffer: *mut c_char,
    size: *mut c_int,
    startIndex: c_int,
    endIndex: c_int,
    replacement: *const c_char,
) -> *mut c_char {
    let lrepl = strlen(replacement) as c_int;
    let length_difference: c_int = if endIndex < startIndex {
        lrepl + (endIndex - startIndex)
    } else if endIndex == startIndex {
        lrepl - 1
    } else {
        lrepl - (endIndex - startIndex)
    };
    let buf = gl4es_resize_if_needed(pBuffer, size, length_difference);
    memmove(
        buf.offset(startIndex as isize + lrepl as isize).cast(),
        buf.offset(endIndex as isize + 1).cast(),
        strlen(buf).wrapping_sub(endIndex as usize).wrapping_add(1),
    );
    memcpy(
        buf.offset(startIndex as isize).cast(),
        replacement.cast(),
        lrepl as usize,
    );
    buf
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn InplaceInsertByIndex(
    source: *mut c_char,
    sourceLength: *mut c_int,
    insertPoint: c_int,
    insertedString: *const c_char,
) -> *mut c_char {
    let insertLength = strlen(insertedString);
    let buf = gl4es_resize_if_needed(source, sourceLength, insertLength as c_int);
    memmove(
        buf.offset(insertPoint as isize + insertLength as isize)
            .cast(),
        buf.offset(insertPoint as isize).cast(),
        strlen(buf) - insertPoint as usize + 1,
    );
    memcpy(
        buf.offset(insertPoint as isize).cast(),
        insertedString.cast(),
        insertLength,
    );
    buf
}

/// SAFETY: `master` is the buffer that owns the allocation; `pBuffer` points
/// somewhere inside it, exactly as in string_utils.c.
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_inplace_insert(
    pBuffer: *mut c_char,
    s: *const c_char,
    master: *mut c_char,
    size: *mut c_int,
) -> *mut c_char {
    let ls = strlen(s);
    let m = gl4es_resize_if_needed(master, size, ls as c_int);
    let mut p = pBuffer;
    if m != master {
        p = p.offset(m.offset_from(master));
    }
    let ll = strlen(p);
    memmove(p.add(ls).cast(), p.cast(), ll + 1);
    memcpy(p.cast(), s.cast(), ls);
    m
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_append(
    pBuffer: *mut c_char,
    size: *mut c_int,
    s: *const c_char,
) -> *mut c_char {
    let p = gl4es_resize_if_needed(pBuffer, size, strlen(s) as c_int);
    strcat(p, s);
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_getline(pBuffer: *mut c_char, num: c_int) -> *mut c_char {
    let mut p = pBuffer;
    let mut n = num;
    while n > 0 {
        n -= 1;
        p = strstr(p, c"\n".as_ptr());
        if p.is_null() {
            break;
        }
        p = p.add(1);
    }
    if p.is_null() {
        pBuffer
    } else {
        p
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_countline(pBuffer: *const c_char) -> c_int {
    let mut n: c_int = 0;
    let mut p = pBuffer;
    loop {
        p = strstr(p, c"\n".as_ptr());
        if p.is_null() {
            break;
        }
        p = p.add(1);
        n += 1;
    }
    n
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_getline_for(pBuffer: *const c_char, s: *const c_char) -> c_int {
    let mut n: c_int = 0;
    let end = gl4es_find_string(pBuffer, s);
    if end.is_null() {
        return 0;
    }
    let mut p = pBuffer;
    loop {
        p = strstr(p, c"\n".as_ptr());
        if p.is_null() {
            break;
        }
        p = p.add(1);
        n += 1;
        if p >= end {
            return n;
        }
    }
    n
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_count_string(pBuffer: *const c_char, s: *const c_char) -> c_int {
    let ls = strlen(s);
    let mut n: c_int = 0;
    let mut p = pBuffer;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            break;
        }
        if boundary_ok(pBuffer, p, ls) {
            n += 1;
        }
        p = p.add(ls);
    }
    n
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_find_string(
    pBuffer: *const c_char,
    s: *const c_char,
) -> *const c_char {
    let ls = strlen(s);
    let mut p = pBuffer;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            return std::ptr::null();
        }
        if boundary_ok(pBuffer, p, ls) {
            return p;
        }
        p = p.add(ls);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_find_string_nc(
    pBuffer: *mut c_char,
    s: *const c_char,
) -> *mut c_char {
    let ls = strlen(s);
    let mut p = pBuffer;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            return std::ptr::null_mut();
        }
        if boundary_ok(pBuffer, p, ls) {
            return p;
        }
        p = p.add(ls);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_countstring_simple(pBuffer: *mut c_char, s: *const c_char) -> c_int {
    let ls = strlen(s);
    let mut n: c_int = 0;
    let mut p = pBuffer;
    loop {
        p = strstr(p, s);
        if p.is_null() {
            break;
        }
        n += 1;
        p = p.add(ls);
    }
    n
}

/// SAFETY: `Str` is the start of the buffer and `pBuffer` points inside it,
/// as in string_utils.c.
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_prev_str(Str: *mut c_char, pBuffer: *mut c_char) -> *mut c_char {
    if pBuffer.is_null() {
        return std::ptr::null_mut();
    }
    if pBuffer == Str {
        return Str;
    }
    let mut p = pBuffer;
    loop {
        p = p.offset(-1);
        if !(is_blank(*p) && p != Str) {
            break;
        }
    }
    while p != Str && !is_blank(*p.offset(-1)) {
        p = p.offset(-1);
    }
    p
}

fn is_blank(c: c_char) -> bool {
    matches!(
        c as u8,
        b' ' | b'\t' | b'\n' | b'\r' | b':' | b',' | b';' | b'/'
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_str_next(pBuffer: *mut c_char, s: *const c_char) -> *mut c_char {
    if pBuffer.is_null() {
        return std::ptr::null_mut();
    }
    let p = strstr(pBuffer, s);
    if !p.is_null() {
        p
    } else {
        pBuffer.add(strlen(s))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_next_str(pBuffer: *mut c_char) -> *mut c_char {
    if pBuffer.is_null() {
        return std::ptr::null_mut();
    }
    let mut p = pBuffer;
    while is_blank(*p) {
        p = p.add(1);
    }
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_next_blank(pBuffer: *mut c_char) -> *mut c_char {
    if pBuffer.is_null() {
        return std::ptr::null_mut();
    }
    let mut p = pBuffer;
    while !is_blank(*p) {
        p = p.add(1);
    }
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_next_line(pBuffer: *mut c_char) -> *mut c_char {
    if pBuffer.is_null() {
        return std::ptr::null_mut();
    }
    let mut p = pBuffer;
    while *p != 0 && *p != b'\n' as c_char {
        p = p.add(1);
    }
    p
}

thread_local! {
    /// Mirrors the `static char buff[100]` in gl4es_get_next_str: one buffer
    /// per thread, allocated lazily, never freed, result valid until the next
    /// call on the same thread.
    static NEXT_STR_BUFF: std::cell::Cell<*mut u8> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gl4es_get_next_str(pBuffer: *mut c_char) -> *const c_char {
    NEXT_STR_BUFF.with(|cell| {
        let mut buff = cell.get();
        if buff.is_null() {
            buff = libc::malloc(100) as *mut u8;
            if buff.is_null() {
                return std::ptr::null();
            }
            std::ptr::write_bytes(buff, 0, 100);
            cell.set(buff);
        }
        *buff = 0;
        if pBuffer.is_null() {
            return buff as *const c_char;
        }
        let p1 = gl4es_next_str(pBuffer);
        if p1.is_null() {
            return buff as *const c_char;
        }
        let p2 = gl4es_next_blank(p1);
        if p2.is_null() {
            return buff as *const c_char;
        }
        let mut i = 0usize;
        let mut p = p1;
        while p != p2 && i < 99 {
            *buff.add(i) = *p as u8;
            i += 1;
            p = p.add(1);
        }
        *buff.add(i) = 0;
        buff as *const c_char
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn isDigit(value: c_char) -> c_int {
    (value as u8).is_ascii_digit() as c_int
}

#[unsafe(no_mangle)]
pub extern "C" fn isValidFunctionName(value: c_char) -> c_int {
    let c = value as u8;
    (c.is_ascii_lowercase() || c.is_ascii_uppercase() || c == b'_') as c_int
}
