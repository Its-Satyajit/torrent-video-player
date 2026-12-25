//! Link against a prebuilt Windows libmpv import library when one is present.
//!
//! Linux finds libmpv through pkg-config. On Windows `libmpv-sys` emits
//! `-lmpv`, so the MSVC linker needs `mpv.lib` plus a runtime `libmpv-2.dll`
//! next to the exe. Point `MPV_LIBS` at a directory containing `mpv.lib`, or
//! drop it in `target/mpv/` (see `scripts/fetch-mpv-windows.ps1`). Missing
//! libmpv is not an error here so the link still reports the plain "cannot
//! open input file 'mpv.lib'" message.
//!
//! The runtime DLL is copied next to the built executable (and into `deps/`
//! for test binaries) so `cargo run` and `cargo test` work without adding
//! `target/mpv` to `PATH`.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIBS");
    println!("cargo:rerun-if-changed=target/mpv");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Embed the executable's icon so Explorer and the taskbar show the app
    // mark instead of the default Windows executable icon.
    println!("cargo:rerun-if-changed=assets/torrent-video-player.rc");
    println!("cargo:rerun-if-changed=assets/icons/torrent-video-player.ico");
    if let Err(error) =
        embed_resource::compile("assets/torrent-video-player.rc", embed_resource::NONE)
            .manifest_optional()
    {
        println!("cargo:warning=could not embed the Windows app icon: {error:?}");
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("MPV_LIBS")
        && !dir.trim().is_empty()
    {
        candidates.push(PathBuf::from(dir));
    }
    candidates.push(PathBuf::from("target/mpv"));
    let mut lib_dir = None;
    for dir in candidates {
        if dir.join("mpv.lib").exists() {
            println!("cargo:rustc-link-search=native={}", dir.display());
            lib_dir = Some(dir);
            break;
        }
    }
    if let Some(dir) = lib_dir {
        copy_runtime_dll(&dir);
    }
}

/// Copy `libmpv-2.dll` (or the older `mpv-2.dll` name) beside the binary and
/// into `deps/` for test executables, skipping the copy when it is unchanged.
fn copy_runtime_dll(lib_dir: &Path) {
    let Some(dll) = ["libmpv-2.dll", "mpv-2.dll"]
        .iter()
        .map(|name| lib_dir.join(name))
        .find(|path| path.is_file())
    else {
        return;
    };
    println!("cargo:rerun-if-changed={}", dll.display());
    let Some(out_dir) = std::env::var_os("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    // OUT_DIR is <target>/<profile>/build/<pkg>-<hash>/out (or
    // build/<pkg>/<hash>/out in newer cargo layouts), so the profile directory
    // is the parent of the directory named `build`.
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|path| path.file_name().is_some_and(|name| name == "build"))
        .and_then(|path| path.parent())
    else {
        return;
    };
    let Some(file_name) = dll.file_name() else {
        return;
    };
    for dest_dir in [profile_dir.to_path_buf(), profile_dir.join("deps")] {
        let dest = dest_dir.join(file_name);
        // The `deps` directory only exists in the older cargo layout; do not
        // create it when it is absent.
        if dest_dir.ends_with("deps") && !dest_dir.is_dir() {
            continue;
        }
        if std::fs::create_dir_all(&dest_dir).is_err() {
            continue;
        }
        let up_to_date = match (std::fs::metadata(&dll), std::fs::metadata(&dest)) {
            (Ok(src), Ok(dst)) => src.len() == dst.len(),
            _ => false,
        };
        if !up_to_date && std::fs::copy(&dll, &dest).is_err() {
            println!(
                "cargo:warning=could not copy {} to {}",
                dll.display(),
                dest.display()
            );
        }
    }
}
