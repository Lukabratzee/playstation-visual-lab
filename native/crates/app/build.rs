//! Build script for `psvl-app`.
//!
//! On macOS, compiles `src/macos_tap.m` (Core Audio `CATapDescription` /
//! `AudioHardwareCreateProcessTap` global system-audio loopback tap, macOS 14.2+)
//! using Apple's system `clang` with zero extra Cargo crate dependencies.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src/macos_tap.m");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "macos" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let obj_path = out_dir.join("macos_tap.o");
    let lib_path = out_dir.join("libpsvl_macos_tap.a");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "aarch64".to_owned());
    let clang_arch = match target_arch.as_str() {
        "x86_64" => "x86_64",
        _ => "arm64",
    };

    let status = Command::new("clang")
        .args([
            "-c",
            "-O2",
            "-fobjc-arc",
            "-fPIC",
            "-Wall",
            "-Wextra",
            "-arch",
            clang_arch,
            "-mmacosx-version-min=14.2",
            "src/macos_tap.m",
            "-o",
        ])
        .arg(&obj_path)
        .status()
        .expect("failed to invoke `clang` to compile src/macos_tap.m");
    assert!(status.success(), "clang failed compiling src/macos_tap.m");

    let ar_status = Command::new("ar")
        .args(["crus"])
        .arg(&lib_path)
        .arg(&obj_path)
        .status()
        .expect("failed to invoke `ar` for libpsvl_macos_tap.a");
    assert!(ar_status.success(), "ar failed creating libpsvl_macos_tap.a");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=psvl_macos_tap");
    println!("cargo:rustc-link-lib=framework=CoreAudio");
    println!("cargo:rustc-link-lib=framework=AudioToolbox");
    println!("cargo:rustc-link-lib=framework=Foundation");
}
