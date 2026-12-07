//! C-ABI port of `tinywrapper/env.c` (phase 1).
//!
//! Parity contract (ANALYSIS.md §8.2.5): names, semantics and default values of
//! the `LTW_*`/`LIBGL_*` environment switches must not change.

use std::os::raw::c_char;

/// SAFETY: `name` must be a valid NUL-terminated C string (same contract as
/// the C implementation, which passes it straight to getenv).
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn env_istrue(name: *const c_char) -> bool {
    let value = libc::getenv(name);
    !value.is_null() && *value == b'1' as c_char
}

/// SAFETY: same contract as `env_istrue`.
///
/// # Safety
///
/// See the SAFETY note above; the C caller must uphold the same
/// buffer contract as the original implementation.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn env_istrue_d(name: *const c_char, default_value: bool) -> bool {
    let value = libc::getenv(name);
    if value.is_null() {
        default_value
    } else {
        *value == b'1' as c_char
    }
}
