//! Link against a prebuilt Windows libmpv import library when one is present.
//!
//! Linux finds libmpv through pkg-config. On Windows `libmpv-sys` emits
//! `-lmpv`, so the MSVC linker needs `mpv.lib` plus a runtime `libmpv-2.dll`
//! next to the exe. Point `MPV_LIBS` at a directory containing `mpv.lib`, or
//! drop it in `target/mpv/`. Missing libmpv is not an error here so the link
//! still reports the plain "cannot open input file 'mpv.lib'" message.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIBS");
    println!("cargo:rerun-if-changed=target/mpv");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("MPV_LIBS") {
        if !dir.trim().is_empty() {
            candidates.push(PathBuf::from(dir));
        }
    }
    candidates.push(PathBuf::from("target/mpv"));
    for dir in candidates {
        if dir.join("mpv.lib").exists() {
            println!("cargo:rustc-link-search=native={}", dir.display());
            return;
        }
    }
}
