mod app;
mod data;
mod draw;
mod screens;
mod text;
mod theme;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use jni::objects::{JByteBuffer, JClass, JObject};
use jni::sys::{jboolean, jfloat, jint};
use jni::JNIEnv;

use app::App;

pub static PERMISSION_REQUESTED: AtomicBool = AtomicBool::new(false);
static APP: Mutex<Option<App>> = Mutex::new(None);
static VIEW_REF: Mutex<Option<jni::objects::GlobalRef>> = Mutex::new(None);

fn app_slot() -> MutexGuard<'static, Option<App>> {
    APP.lock().unwrap_or_else(|p| p.into_inner())
}

fn ensure_app() -> MutexGuard<'static, Option<App>> {
    let mut guard = app_slot();
    if guard.is_none() {
        *guard = Some(App::new());
    }
    guard
}

fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    let mut guard = ensure_app();
    guard.as_mut().map(f)
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeInit(
    env: JNIEnv,
    _class: JClass,
    view: JObject,
) -> jboolean {
    let ok = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(gr) = env.new_global_ref(&view) {
            if let Ok(mut v) = VIEW_REF.lock() {
                *v = Some(gr);
            }
        }
        {
            let mut guard = ensure_app();
            if let Some(app) = guard.as_mut() {
                app.dirty = true;
            }
        }
    }))
    .is_ok();
    ok as jboolean
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeSurfaceChanged(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
    density: jfloat,
) {
    with_app(|app| app.surface_changed(width, height, density));
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeRender(
    env: JNIEnv,
    _class: JClass,
    buffer: JByteBuffer,
) -> jboolean {
    let addr = match env.get_direct_buffer_address(&buffer) {
        Ok(a) if !a.is_null() => a,
        _ => return 0,
    };
    let cap = env.get_direct_buffer_capacity(&buffer).unwrap_or(0);
    let result = catch_unwind(AssertUnwindSafe(move || {
        let slice = unsafe { std::slice::from_raw_parts_mut(addr, cap) };
        with_app(|app| {
            let (w, h) = (app.w, app.h);
            if w <= 0 || h <= 0 {
                return;
            }
            if (w as usize) * (h as usize) * 4 > slice.len() {
                return;
            }
            app.render();
            app.surface.copy_into(slice);
        });
    }));
    result.is_ok() as jboolean
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeTouch(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    x: jfloat,
    y: jfloat,
) {
    with_app(|app| app.touch(action, x, y));
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeIsDirty(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    with_app(|app| app.wants_render()).unwrap_or(true) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeSetInsets(
    _env: JNIEnv,
    _class: JClass,
    top: jint,
    bottom: jint,
) {
    with_app(|app| app.set_insets(top, bottom));
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeOnResume(
    _env: JNIEnv,
    _class: JClass,
) {
    with_app(|app| app.on_resume());
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeOnPause(
    _env: JNIEnv,
    _class: JClass,
) {
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeConsumePermissionRequest(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    PERMISSION_REQUESTED
        .compare_exchange(true, false, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok() as jboolean
}

#[no_mangle]
pub extern "system" fn Java_git_artdeell_ltw_rendererplugin_RustUiView_nativeSetPermissionResult(
    _env: JNIEnv,
    _class: JClass,
    granted: jboolean,
) {
    if granted != 0 {
        with_app(|app| {
            app.reload_data();
        });
    }
}
