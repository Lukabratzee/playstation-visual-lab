//! PlayStation Visual Lab — Sony Bravia Android TV / Google TV Native Engine (`libpsvl_tv.so`).
//!
//! Shares 100% of `psvl-core`, `psvl-audio-core`, and `psvl-scenes` with the macOS and Windows
//! desktop releases, adding a 10-foot Sony Bravia remote OSD, zero-config LAN Sync receiver
//! (`UDP :5053`), Android PCM ring-buffer analyser, and `MediaSession` Now Playing HUD.

#[cfg(target_os = "android")]
mod android_jni;
pub mod audio_router;
pub mod config_tv;
pub mod gpu_tv;
pub mod osd;
pub mod overlay;
