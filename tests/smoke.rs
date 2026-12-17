use librqbit::Session;

#[test]
fn mpv_library_and_torrent_session_smoke() {
    let api = torrent_video_player::mpv::Mpv::client_api_version();
    assert!(api > 0, "libmpv client API version must be positive");

    let tmp = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let session = Session::new(tmp.path().to_path_buf())
            .await
            .expect("librqbit session should start");
        session.stop().await;
    });
}
