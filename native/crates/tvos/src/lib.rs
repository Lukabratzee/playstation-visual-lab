//! PlayStation Visual Lab — Apple TV (`tvOS`) Native Metal Engine (`libpsvl_tvos.a`).

pub mod audio_tvos;
pub mod config_tvos;
pub mod gpu_tvos;
pub mod osd;
pub mod overlay;

use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;

use audio_tvos::TvosAudioRouter;
use gpu_tvos::TvosGpuRenderer;
use osd::TvosController;

/// Opaque engine handle owned by the Swift `PsvlTvOsViewController`.
pub struct PsvlTvosHandle {
    gpu: TvosGpuRenderer,
    ctrl: TvosController,
    audio: TvosAudioRouter,
}

unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

/// Initialise the native Metal visualiser engine on a `CAMetalLayer*`.
///
/// # Safety
/// `metal_layer` must be a valid `CAMetalLayer*` that outlives the returned handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psvl_tvos_create(
    metal_layer: *mut c_void,
    width: u32,
    height: u32,
    config_dir: *const c_char,
    plex_token: *const c_char,
    plex_servers: *const c_char,
) -> *mut PsvlTvosHandle {
    if metal_layer.is_null() {
        return std::ptr::null_mut();
    }
    let dir_str = unsafe { cstr_to_string(config_dir) };
    let dir = (!dir_str.is_empty()).then(|| PathBuf::from(dir_str));
    let token = unsafe { cstr_to_string(plex_token) };
    let servers = unsafe { cstr_to_string(plex_servers) };

    let Ok(gpu) = (unsafe { TvosGpuRenderer::from_metal_layer(metal_layer, width, height) }) else {
        return std::ptr::null_mut();
    };
    let ctrl = TvosController::new(dir, &token, &servers);
    let mut audio = TvosAudioRouter::new(true);
    if !ctrl.plex_token.is_empty() {
        audio.configure_plex(&ctrl.plex_token, &ctrl.plex_servers);
    }
    Box::into_raw(Box::new(PsvlTvosHandle { gpu, ctrl, audio }))
}

/// Resize the Metal swapchain when the Apple TV view bounds change.
///
/// # Safety
/// `handle` must be a valid pointer returned by [`psvl_tvos_create`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psvl_tvos_resize(handle: *mut PsvlTvosHandle, width: u32, height: u32) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.gpu.resize(width, height);
    }
}

/// Render one 60 FPS frame (visualiser + PSP LCD persistence + PS3/PSP Now Playing overlay + OSD).
///
/// # Safety
/// `handle` must be a valid pointer returned by [`psvl_tvos_create`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psvl_tvos_render_frame(handle: *mut PsvlTvosHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.gpu.render_frame(&mut h.ctrl, &mut h.audio);
    }
}

/// Dispatch a Siri Remote action (`1`=Left, `2`=Right, `3`=Up, `4`=Down, `5`=Select, `6`=Menu, `7`=PlayPause).
///
/// # Safety
/// `handle` must be a valid pointer returned by [`psvl_tvos_create`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psvl_tvos_on_action(handle: *mut PsvlTvosHandle, action: i32) -> bool {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return false;
    };
    h.ctrl.on_action(action)
}

/// Release the native Metal engine handle cleanly.
///
/// # Safety
/// `handle` must be null or a pointer returned by [`psvl_tvos_create`], called at most once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psvl_tvos_destroy(handle: *mut PsvlTvosHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}
