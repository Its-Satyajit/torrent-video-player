use torrent_video_player::torrent::TorrentSession;
use torrent_video_player::torrent::session::SessionConfig;

#[test]
fn mpv_library_and_torrent_session_smoke() {
    let api = torrent_video_player::mpv::Mpv::client_api_version();
    assert!(api > 0, "libmpv client API version must be positive");

    let tmp = tempfile::tempdir().unwrap();
    // Same offline session the other torrent tests use: no DHT, LSD or
    // trackers, so a running app instance cannot hold the socket first.
    let session =
        TorrentSession::new(SessionConfig::local_test(tmp.path().to_path_buf(), None)).unwrap();
    session.block_on(session.session().stop());
}
