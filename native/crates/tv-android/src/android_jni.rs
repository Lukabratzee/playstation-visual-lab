//! Android JNI bridge (`com.lukabratzee.psvl.PsvlTvActivity` <-> `psvl-tv-android`).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use jni_sys::{JNI_FALSE, JNI_TRUE, JNIEnv, jboolean, jbyteArray, jfloatArray, jint, jlong, jobject, jstring};
use ndk_sys::{
    ANativeWindow, ANativeWindow_fromSurface, ANativeWindow_getHeight, ANativeWindow_getWidth, ANativeWindow_release,
};

use crate::audio_router::{ArtworkTile, TvAudioRouter, TvNowPlayingTrack};
use crate::gpu_tv::TvGpuRenderer;
use crate::osd::{KeyOutcome, TvController};

unsafe extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

const ANDROID_LOG_INFO: c_int = 4;
const ANDROID_LOG_ERROR: c_int = 6;

fn log_android(prio: c_int, msg: &str) {
    let Ok(tag) = CString::new("PSVL") else { return };
    let sanitized = msg.replace('\0', " ");
    let Ok(text) = CString::new(sanitized) else { return };
    unsafe {
        __android_log_write(prio, tag.as_ptr(), text.as_ptr());
    }
}

struct NativeSurfaceSlot {
    /// Field order guarantees `renderer` (and its VkSurfaceKHR / EGLSurface) drops BEFORE `ANativeWindow_release`.
    renderer: TvGpuRenderer,
    window: *mut ANativeWindow,
}

// Safety: accessed exclusively under the `TV_RUNTIME` mutex on the UI/Choreographer thread.
unsafe impl Send for NativeSurfaceSlot {}

impl Drop for NativeSurfaceSlot {
    fn drop(&mut self) {
        if !self.window.is_null() {
            unsafe {
                ANativeWindow_release(self.window);
            }
            self.window = std::ptr::null_mut();
        }
    }
}

struct TvRuntime {
    ctrl: TvController,
    audio: TvAudioRouter,
    surface_slot: Option<NativeSurfaceSlot>,
}

static TV_RUNTIME: OnceLock<Mutex<Option<TvRuntime>>> = OnceLock::new();

fn runtime_mutex() -> &'static Mutex<Option<TvRuntime>> {
    TV_RUNTIME.get_or_init(|| Mutex::new(None))
}

unsafe fn jstring_to_rust(env: *mut JNIEnv, s: jstring) -> Option<String> {
    if env.is_null() || s.is_null() {
        return None;
    }
    let get_fn = unsafe { (**env).GetStringUTFChars }?;
    let rel_fn = unsafe { (**env).ReleaseStringUTFChars }?;
    let ptr = unsafe { get_fn(env, s, std::ptr::null_mut()) };
    if ptr.is_null() {
        return None;
    }
    let owned = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    unsafe {
        rel_fn(env, s, ptr);
    }
    Some(owned)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeInit(
    env: *mut JNIEnv,
    _thiz: jobject,
    files_dir: jstring,
) {
    let dir = unsafe { jstring_to_rust(env, files_dir) }.map(PathBuf::from);
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut rt) = *guard {
        rt.audio.rebind_lan_if_needed();
        return;
    }
    log_android(ANDROID_LOG_INFO, "Initialising PlayStation Visual Lab v1.2.0 native TV engine");
    let ctrl = TvController::new(dir);
    let mut audio = TvAudioRouter::new(true);
    if !ctrl.plex_token.is_empty() {
        audio.configure_plex(&ctrl.plex_token, &ctrl.plex_servers);
        log_android(ANDROID_LOG_INFO, "Started background LAN Plex Now Playing watcher");
    }
    *guard = Some(TvRuntime { ctrl, audio, surface_slot: None });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeSetPlexConfig(
    env: *mut JNIEnv,
    _thiz: jobject,
    token: jstring,
    servers_csv: jstring,
) {
    let token = unsafe { jstring_to_rust(env, token) }.unwrap_or_default();
    let servers = unsafe { jstring_to_rust(env, servers_csv) }.unwrap_or_default();
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut rt) = *guard {
        rt.ctrl.set_plex_config(token.clone(), servers.clone());
        rt.audio.configure_plex(&token, &servers);
        log_android(ANDROID_LOG_INFO, "Updated LAN Plex hook configuration");
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeOnSurfaceCreated(
    env: *mut JNIEnv,
    _thiz: jobject,
    surface: jobject,
) {
    if env.is_null() || surface.is_null() {
        return;
    }
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let rt = guard.get_or_insert_with(|| TvRuntime {
        ctrl: TvController::new(None),
        audio: TvAudioRouter::new(true),
        surface_slot: None,
    });
    // Drop any previous swapchain & release previous ANativeWindow first.
    rt.surface_slot = None;

    let window = unsafe { ANativeWindow_fromSurface(env as *mut _, surface as *mut _) };
    let Some(non_null_win) = NonNull::new(window.cast::<c_void>()) else {
        log_android(ANDROID_LOG_ERROR, "ANativeWindow_fromSurface returned null");
        return;
    };
    let w = unsafe { ANativeWindow_getWidth(window) }.max(1) as u32;
    let h = unsafe { ANativeWindow_getHeight(window) }.max(1) as u32;

    match unsafe { TvGpuRenderer::from_android_native_window(non_null_win, w, h) } {
        Ok(renderer) => {
            log_android(
                ANDROID_LOG_INFO,
                &format!("TV GPU ready: backend={} viewport={}x{}", renderer.backend_summary(), w, h),
            );
            rt.surface_slot = Some(NativeSurfaceSlot { renderer, window });
        }
        Err(err) => {
            log_android(ANDROID_LOG_ERROR, &format!("Failed to initialise wgpu surface on TV: {err}"));
            unsafe {
                ANativeWindow_release(window);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeOnSurfaceChanged(
    _env: *mut JNIEnv,
    _thiz: jobject,
    width: jint,
    height: jint,
) {
    if width <= 0 || height <= 0 {
        return;
    }
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut rt) = *guard
        && let Some(ref mut slot) = rt.surface_slot
    {
        slot.renderer.resize(width as u32, height as u32);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeOnSurfaceDestroyed(
    _env: *mut JNIEnv,
    _thiz: jobject,
) {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut rt) = *guard {
        rt.surface_slot = None;
        log_android(ANDROID_LOG_INFO, "TV surface destroyed cleanly");
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeRenderFrame(_env: *mut JNIEnv, _thiz: jobject) {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let Some(ref mut rt) = *guard else { return };
    let TvRuntime { ctrl, audio, surface_slot } = rt;
    if let Some(slot) = surface_slot {
        slot.renderer.render_frame(ctrl, audio);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeOnKeyDown(
    _env: *mut JNIEnv,
    _thiz: jobject,
    keycode: jint,
) -> jboolean {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let Some(ref mut rt) = *guard else { return JNI_FALSE };
    match rt.ctrl.on_key_down(keycode) {
        KeyOutcome::Handled => JNI_TRUE,
        KeyOutcome::PassToSystem => JNI_FALSE,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeGetRequestedCaptureMode(
    _env: *mut JNIEnv,
    _thiz: jobject,
) -> jint {
    let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map_or(1, |rt| rt.ctrl.input_mode.requested_java_capture_mode())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeSetCaptureStatus(
    env: *mut JNIEnv,
    _thiz: jobject,
    label: jstring,
) {
    let Some(text) = (unsafe { jstring_to_rust(env, label) }) else { return };
    let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref rt) = *guard {
        rt.audio.shared_pcm.set_device_label(&text);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativePushPcm(
    env: *mut JNIEnv,
    _thiz: jobject,
    pcm: jfloatArray,
    count: jint,
    sample_rate: jint,
    device_label: jstring,
) {
    if env.is_null() || pcm.is_null() || count <= 0 {
        return;
    }
    let shared = {
        let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
        let Some(ref rt) = *guard else { return };
        rt.audio.shared_pcm.clone()
    };

    let Some(len_fn) = (unsafe { (**env).GetArrayLength }) else { return };
    let Some(region_fn) = (unsafe { (**env).GetFloatArrayRegion }) else { return };
    let arr_len = unsafe { len_fn(env, pcm) };
    let n = (count.min(arr_len)).clamp(0, 8192) as usize;
    if n == 0 {
        return;
    }
    let mut samples = vec![0.0_f32; n];
    unsafe {
        region_fn(env, pcm, 0, n as jint, samples.as_mut_ptr());
    }
    let label = unsafe { jstring_to_rust(env, device_label) };
    shared.push_samples(&samples, sample_rate.max(8_000) as u32, label.as_deref());
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn Java_com_lukabratzee_psvl_PsvlTvActivity_nativeUpdateNowPlaying(
    env: *mut JNIEnv,
    _thiz: jobject,
    has_track: jboolean,
    source_app: jstring,
    title: jstring,
    artist: jstring,
    album: jstring,
    position_ms: jlong,
    duration_ms: jlong,
    is_playing: jboolean,
    art_rgba64: jbyteArray,
) {
    let slot_arc = {
        let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
        let Some(ref rt) = *guard else { return };
        Arc::clone(&rt.audio.tv_media_track)
    };

    if has_track == JNI_FALSE {
        *slot_arc.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }

    let source_app = unsafe { jstring_to_rust(env, source_app) }.unwrap_or_else(|| "Android TV".into());
    let title = unsafe { jstring_to_rust(env, title) }.unwrap_or_default();
    if title.trim().is_empty() {
        *slot_arc.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let artist = unsafe { jstring_to_rust(env, artist) }.unwrap_or_default();
    let album = unsafe { jstring_to_rust(env, album) }.unwrap_or_default();

    let mut artwork = None;
    if !env.is_null()
        && !art_rgba64.is_null()
        && let (Some(len_fn), Some(region_fn)) =
            (unsafe { (**env).GetArrayLength }, unsafe { (**env).GetByteArrayRegion })
    {
        let byte_len = unsafe { len_fn(env, art_rgba64) };
        if byte_len == 64 * 64 * 4 {
            let mut rgba = vec![0u8; 64 * 64 * 4];
            unsafe {
                region_fn(env, art_rgba64, 0, byte_len, rgba.as_mut_ptr().cast());
            }
            artwork = Some(Arc::new(ArtworkTile { width: 64, height: 64, rgba }));
        }
    }

    let track_key = format!("tv|{}|{}|{}|{}|{}", source_app, title, artist, album, artwork.is_some());
    let next = TvNowPlayingTrack {
        source_app,
        title,
        artist,
        album,
        track_number: None,
        track_count: None,
        codec: Some("TV".into()),
        duration_secs: (duration_ms > 0).then(|| duration_ms as f64 / 1000.0),
        position_secs: (position_ms >= 0).then(|| position_ms as f64 / 1000.0),
        sampled_at: Instant::now(),
        is_playing: is_playing != JNI_FALSE,
        track_key,
        artwork,
    };
    *slot_arc.lock().unwrap_or_else(|e| e.into_inner()) = Some(next);
}
