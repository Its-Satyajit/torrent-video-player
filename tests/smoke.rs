use librqbit::{AddTorrent, Session};
use std::path::PathBuf;

/// Headless smoke test for M0:
/// 1. Create a librqbit Session
/// 2. Parse a magnet link and resolve metadata
/// 3. Verify mpv client API version (no window needed for this check)
#[tokio::test]
async fn librqbit_metadata_and_mpv_api() {
    // --- librqbit: session + magnet metadata ---
    let tmp_dir = PathBuf::from("/tmp/torrent-video-player-smoke");
    let _ = std::fs::create_dir_all(&tmp_dir);

    let session = Session::new(tmp_dir.clone())
        .await
        .expect("librqbit session should start");

    // Small public-domain test magnet (Big Buck Bunny)
    let magnet = "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn=BigBuckBunny.mp4";

    let response = session
        .add_torrent(AddTorrent::from_url(magnet), None)
        .await
        .expect("magnet add should resolve");

    let handle = response
        .into_handle()
        .expect("handle should be available");

    // Wait until metadata is resolved (no download needed)
    handle
        .wait_until_initialized()
        .await
        .expect("metadata should resolve");

    handle.with_metadata(|metadata| {
        let info = &metadata.info;
        let total_size = metadata.lengths().total_length();
        eprintln!(
            "SMOKE: torrent name={:?} total_size={} num_files={}",
            info.name(),
            total_size,
            metadata.file_infos.len()
        );
        for f in &metadata.file_infos {
            eprintln!("SMOKE:   file {}: {} bytes", f.relative_filename.display(), f.len);
        }
    }).expect("metadata should be readable");

    session.stop().await;

    // --- mpv: verify client API version ---
    let api = torrent_video_player::mpv::Mpv::client_api_version();
    eprintln!("SMOKE: mpv client API version: {api}");
    assert!(api > 0);

    eprintln!("SMOKE: all checks passed");
}
