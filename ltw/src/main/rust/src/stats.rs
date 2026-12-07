//! C-ABI port of `tinywrapper/stats.c` (phase 4). All state moves into this
//! module; `stats.c` is no longer compiled. The original `__attribute__
//! ((constructor))` init becomes `ltw_rust_init`, called from `proc_init`
//! (PLAN.md §0: the plugin init line `Rust-LTW init: <version>` in logcat
//! distinguishes the Rust plugin). The printf summary must stay byte-identical
//! (BENCH.md consumers parse it), so the format string mirrors the C one.

#![allow(unsafe_code)]
#![allow(clippy::missing_safety_doc)]

use std::os::raw::{c_char, c_int};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};

use crate::env::env_istrue;

const STATS_DEFAULT_WINDOW_NS: i64 = 5_000_000_000;
const NS_PER_SEC: i64 = 1_000_000_000;

static STATS_ENABLED: AtomicBool = AtomicBool::new(false);
static GLERROR_WATCH: AtomicBool = AtomicBool::new(false);
static STATS_WINDOW_NS: AtomicI64 = AtomicI64::new(STATS_DEFAULT_WINDOW_NS);
static STATS_DRAW_COUNTS: AtomicU64 = AtomicU64::new(0);
static STATS_UPLOADS: AtomicU64 = AtomicU64::new(0);
static STATS_UPLOAD_BYTES: AtomicU64 = AtomicU64::new(0);
static STATS_RING_ALLOCS: AtomicU64 = AtomicU64::new(0);
static STATS_RING_WAITS: AtomicU64 = AtomicU64::new(0);
static STATS_RING_FALLBACKS: AtomicU64 = AtomicU64::new(0);
static STATS_TEXCACHE_HITS: AtomicU64 = AtomicU64::new(0);
static STATS_TEXCACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static STATS_DRAWBUFFERS_SAVED: AtomicU64 = AtomicU64::new(0);
static STATS_GL_ERRORS: AtomicU64 = AtomicU64::new(0);
static STATS_GL_ERROR_LAST: AtomicU32 = AtomicU32::new(0);
static STATS_WINDOW_START: AtomicI64 = AtomicI64::new(0);
static STATS_LAST_FRAME: AtomicI64 = AtomicI64::new(0);
static STATS_FRAMES: AtomicU64 = AtomicU64::new(0);
static STATS_FRAME_NS_TOTAL: AtomicI64 = AtomicI64::new(0);
static STATS_FRAME_NS_MIN: AtomicI64 = AtomicI64::new(0);
static STATS_FRAME_NS_MAX: AtomicI64 = AtomicI64::new(0);
static SCRIPTED_TIME_NS: AtomicI64 = AtomicI64::new(-1);

/// Mirror of `stats_env_seconds`: empty/missing/unparsable/out-of-range values
/// fall back to the default; valid range is 1..=3600 (strtol semantics).
// c_long is i32 on armv7, so the widening casts below are required there.
#[allow(clippy::unnecessary_cast)]
unsafe fn stats_env_seconds(name: &[u8], default_seconds: i64) -> i64 {
    let value = libc::getenv(name.as_ptr().cast());
    if value.is_null() || *value == 0 {
        return default_seconds;
    }
    let mut end: *mut c_char = std::ptr::null_mut();
    let parsed = libc::strtol(value, &mut end, 10);
    if end == value || !(1..=3600).contains(&parsed) {
        return default_seconds;
    }
    parsed as i64
}

/// Plugin init, called from `proc_init`. Replaces the original
/// `stats_init_env` constructor; env parity is covered by the stats golden.
pub fn init() {
    unsafe {
        let enabled = env_istrue(c"LTW_STATS".as_ptr());
        let watch = env_istrue(c"LTW_GLERROR_WATCH".as_ptr());
        STATS_ENABLED.store(enabled, Ordering::Relaxed);
        GLERROR_WATCH.store(watch, Ordering::Relaxed);
        if enabled {
            let window_ns = stats_env_seconds(b"LTW_STATS_INTERVAL\0", 5) * NS_PER_SEC;
            STATS_WINDOW_NS.store(window_ns, Ordering::Relaxed);
            println!(
                "LTW stats: enabled, printing a summary every {} seconds",
                window_ns / NS_PER_SEC
            );
        }
        if watch {
            println!("LTW glerror watch: enabled");
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_rust_init() {
    init();
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_enabled() -> bool {
    STATS_ENABLED.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_glerror_watch() -> bool {
    GLERROR_WATCH.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_draw(draws: c_int) {
    if ltw_stats_enabled() && draws > 0 {
        STATS_DRAW_COUNTS.fetch_add(draws as u64, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_upload(bytes: i64) {
    if ltw_stats_enabled() && bytes > 0 {
        STATS_UPLOADS.fetch_add(1, Ordering::Relaxed);
        STATS_UPLOAD_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_ring_alloc() {
    if ltw_stats_enabled() {
        STATS_RING_ALLOCS.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_ring_wait() {
    if ltw_stats_enabled() {
        STATS_RING_WAITS.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_ring_fallback() {
    if ltw_stats_enabled() {
        STATS_RING_FALLBACKS.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_texcache_hit() {
    if ltw_stats_enabled() {
        STATS_TEXCACHE_HITS.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_texcache_miss() {
    if ltw_stats_enabled() {
        STATS_TEXCACHE_MISSES.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_count_drawbuffers_saved() {
    if ltw_stats_enabled() {
        STATS_DRAWBUFFERS_SAVED.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_gl_error(err: u32) {
    if !ltw_glerror_watch() {
        return;
    }
    STATS_GL_ERRORS.fetch_add(1, Ordering::Relaxed);
    STATS_GL_ERROR_LAST.store(err, Ordering::Relaxed);
}

// time_t/c_long width differs between 32- and 64-bit targets.
#[allow(clippy::unnecessary_cast)]
fn stats_now_ns() -> i64 {
    let scripted = SCRIPTED_TIME_NS.load(Ordering::Relaxed);
    if scripted >= 0 {
        return scripted;
    }
    unsafe {
        let mut ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
        ts.tv_sec as i64 * NS_PER_SEC + ts.tv_nsec as i64
    }
}

/// Test hook for the differential golden replay: fixes the monotonic clock.
#[doc(hidden)]
pub fn set_scripted_time_ns(ns: i64) {
    SCRIPTED_TIME_NS.store(ns, Ordering::Relaxed);
}

#[doc(hidden)]
pub fn frame_and_capture() -> Option<String> {
    if !ltw_stats_enabled() {
        return None;
    }
    let now = stats_now_ns();
    let last_frame = STATS_LAST_FRAME.load(Ordering::Relaxed);
    if last_frame != 0 {
        let dt = now - last_frame;
        if dt > 0 && dt < NS_PER_SEC {
            STATS_FRAME_NS_TOTAL.fetch_add(dt, Ordering::Relaxed);
            let min = STATS_FRAME_NS_MIN.load(Ordering::Relaxed);
            if min == 0 || dt < min {
                STATS_FRAME_NS_MIN.store(dt, Ordering::Relaxed);
            }
            let max = STATS_FRAME_NS_MAX.load(Ordering::Relaxed);
            if dt > max {
                STATS_FRAME_NS_MAX.store(dt, Ordering::Relaxed);
            }
        }
    }
    STATS_LAST_FRAME.store(now, Ordering::Relaxed);
    if STATS_WINDOW_START.load(Ordering::Relaxed) == 0 {
        STATS_WINDOW_START.store(now, Ordering::Relaxed);
    }
    STATS_FRAMES.fetch_add(1, Ordering::Relaxed);

    let window = now - STATS_WINDOW_START.load(Ordering::Relaxed);
    if window < STATS_WINDOW_NS.load(Ordering::Relaxed) {
        return None;
    }
    let frames = STATS_FRAMES.load(Ordering::Relaxed);
    let fps = if frames > 0 {
        frames as f64 * 1_000_000_000.0 / window as f64
    } else {
        0.0
    };
    let avg_frame_ms = if frames > 1 {
        STATS_FRAME_NS_TOTAL.load(Ordering::Relaxed) as f64 / (frames - 1) as f64 / 1_000_000.0
    } else {
        0.0
    };
    let min_ns = STATS_FRAME_NS_MIN.load(Ordering::Relaxed);
    let min_frame_ms = if min_ns > 0 {
        min_ns as f64 / 1_000_000.0
    } else {
        0.0
    };
    let max_frame_ms = STATS_FRAME_NS_MAX.load(Ordering::Relaxed) as f64 / 1_000_000.0;
    let draws = STATS_DRAW_COUNTS.swap(0, Ordering::Relaxed);
    let uploads = STATS_UPLOADS.swap(0, Ordering::Relaxed);
    let upload_bytes = STATS_UPLOAD_BYTES.swap(0, Ordering::Relaxed);
    let ring_allocs = STATS_RING_ALLOCS.swap(0, Ordering::Relaxed);
    let ring_waits = STATS_RING_WAITS.swap(0, Ordering::Relaxed);
    let ring_fallbacks = STATS_RING_FALLBACKS.swap(0, Ordering::Relaxed);
    let texcache_hits = STATS_TEXCACHE_HITS.swap(0, Ordering::Relaxed);
    let texcache_misses = STATS_TEXCACHE_MISSES.swap(0, Ordering::Relaxed);
    let drawbuffers_saved = STATS_DRAWBUFFERS_SAVED.swap(0, Ordering::Relaxed);
    let gl_errors = STATS_GL_ERRORS.swap(0, Ordering::Relaxed);
    let gl_error_last = STATS_GL_ERROR_LAST.load(Ordering::Relaxed);
    let summary = format!(
        "LTW stats: {:.1} fps, frame min/avg/max {:.2}/{:.2}/{:.2} ms, {} draws, ring {} allocs ({} waits, {} fallback), texcache {} hits/{} misses, drawbuffers skipped {}, {} tex uploads ({:.1} MB), GLerr {} last=0x{:x}\n",
        fps,
        min_frame_ms,
        avg_frame_ms,
        max_frame_ms,
        draws,
        ring_allocs,
        ring_waits,
        ring_fallbacks,
        texcache_hits,
        texcache_misses,
        drawbuffers_saved,
        uploads,
        upload_bytes as f64 / (1024.0 * 1024.0),
        gl_errors,
        gl_error_last
    );
    STATS_WINDOW_START.store(now, Ordering::Relaxed);
    STATS_FRAMES.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_TOTAL.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_MIN.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_MAX.store(0, Ordering::Relaxed);
    Some(summary)
}

#[unsafe(no_mangle)]
pub extern "C" fn ltw_stats_frame() {
    if let Some(summary) = frame_and_capture() {
        print!("{summary}");
    }
}

/// Test hook: resets every stat to post-init state for the golden replay.
#[doc(hidden)]
pub fn reset_for_tests(enabled: bool, watch: bool, window_ns: i64) {
    STATS_ENABLED.store(enabled, Ordering::Relaxed);
    GLERROR_WATCH.store(watch, Ordering::Relaxed);
    STATS_WINDOW_NS.store(window_ns, Ordering::Relaxed);
    STATS_DRAW_COUNTS.store(0, Ordering::Relaxed);
    STATS_UPLOADS.store(0, Ordering::Relaxed);
    STATS_UPLOAD_BYTES.store(0, Ordering::Relaxed);
    STATS_RING_ALLOCS.store(0, Ordering::Relaxed);
    STATS_RING_WAITS.store(0, Ordering::Relaxed);
    STATS_RING_FALLBACKS.store(0, Ordering::Relaxed);
    STATS_TEXCACHE_HITS.store(0, Ordering::Relaxed);
    STATS_TEXCACHE_MISSES.store(0, Ordering::Relaxed);
    STATS_DRAWBUFFERS_SAVED.store(0, Ordering::Relaxed);
    STATS_GL_ERRORS.store(0, Ordering::Relaxed);
    STATS_GL_ERROR_LAST.store(0, Ordering::Relaxed);
    STATS_WINDOW_START.store(0, Ordering::Relaxed);
    STATS_LAST_FRAME.store(0, Ordering::Relaxed);
    STATS_FRAMES.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_TOTAL.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_MIN.store(0, Ordering::Relaxed);
    STATS_FRAME_NS_MAX.store(0, Ordering::Relaxed);
    SCRIPTED_TIME_NS.store(-1, Ordering::Relaxed);
}
