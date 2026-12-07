//! Rust core of Rust-LTW (fork of LTW, LGPL-3.0).
//!
//! Port plan and parity contract live in `docs/rust-port/`. The C shim in
//! `ltw/src/main/tinywrapper/` owns the exported `gl*`/`egl*` symbols and the
//! `proc_init` constructor; modules migrate into this crate phase by phase.

#![deny(unsafe_code)]

use std::os::raw::c_char;

pub mod env;
pub mod intmap;
pub mod stats;
pub mod string_utils;
pub mod texcache;

pub const VERSION: &str = concat!("rust-ltw ", env!("CARGO_PKG_VERSION"));

/// ABI probe exported from the final `librustltw.so`. The C shim logs this on
/// init; its presence in logcat (`Rust-LTW init: ...`) distinguishes the Rust
/// plugin from upstream LTW when both renderers are compared on a device.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn ltw_rust_version() -> *const c_char {
    VERSION.as_ptr() as *const c_char
}

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_string_is_prefixed() {
        assert!(VERSION.starts_with("rust-ltw "));
    }
}
