#![allow(dead_code)]

use librqbit::spawn_utils::BlockingSpawner;
use librqbit::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, ListenerOptions, Session, SessionOptions,
    create_torrent,
};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Generate a small deterministic video fixture.
/// `kind` is "mp4" or "mkv" or "webm".
pub fn generate_video(
    dir: &Path,
    name: &str,
    kind: &str,
    duration_secs: f32,
    video_bitrate_kbps: Option<u32>,
) -> PathBuf {
    assert!(ffmpeg_available(), "ffmpeg is required for media fixtures");
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=24",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100",
            "-t",
            &format!("{duration_secs}"),
        ]);
    if let Some(kbps) = video_bitrate_kbps {
        cmd.args([
            "-b:v",
            &format!("{kbps}k"),
            "-minrate",
            &format!("{kbps}k"),
            "-maxrate",
            &format!("{kbps}k"),
            "-bufsize",
            &format!("{}k", kbps * 2),
        ]);
    }
    match kind {
        "mp4" => {
            cmd.args([
                "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac",
                "-shortest", "-movflags", "+faststart",
            ]);
        }
        "mkv" => {
            cmd.args([
                "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac",
                "-shortest",
            ]);
        }
        "webm" => {
            cmd.args([
                "-c:v", "libvpx-vp9", "-b:v", "300k", "-deadline", "realtime", "-cpu-used", "8",
                "-c:a", "libopus", "-shortest",
            ]);
        }
        _ => panic!("unsupported fixture kind {kind}"),
    }
    cmd.arg(&path);
    let output = cmd.output().expect("run ffmpeg");
    assert!(
        output.status.success(),
        "ffmpeg failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    path
}

/// Larger fixture with a more complex pattern (about 1 MB for 4 seconds).
pub fn generate_large_video(dir: &Path, name: &str, duration_secs: f32) -> PathBuf {
    assert!(ffmpeg_available(), "ffmpeg is required for media fixtures");
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    let status = Command::new("ffmpeg")
        .args([
            "-hide_banner", "-loglevel", "error", "-y",
            "-f", "lavfi", "-i", "testsrc2=size=640x480:rate=24",
            "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100",
            "-t", &format!("{duration_secs}"),
            "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-shortest", "-movflags", "+faststart",
        ])
        .arg(&path)
        .status()
        .expect("run ffmpeg");
    assert!(status.success(), "ffmpeg large fixture failed");
    path
}

pub struct TorrentFixture {
    pub torrent_path: PathBuf,
    pub torrent_bytes: Vec<u8>,
    pub info_hash: String,
    pub magnet: String,
    pub files: Vec<(PathBuf, u64)>,
}

pub fn create_torrent_fixture(
    source_path: &Path,
    torrent_path: &Path,
    piece_length: Option<u32>,
) -> TorrentFixture {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt
        .block_on(async {
            create_torrent(
                source_path,
                CreateTorrentOptions {
                    name: None,
                    trackers: vec![],
                    piece_length,
                },
                &BlockingSpawner::new(1),
            )
            .await
        })
        .expect("create torrent");
    let bytes = result.as_bytes().expect("torrent bytes").to_vec();
    std::fs::write(torrent_path, &bytes).unwrap();
    let validated = result
        .as_info()
        .info
        .data
        .clone()
        .validate()
        .expect("validate created torrent");
    let files: Vec<(PathBuf, u64)> = validated
        .iter_file_details()
        .map(|fd| (fd.filename.to_pathbuf(), fd.len))
        .collect();
    TorrentFixture {
        torrent_path: torrent_path.to_path_buf(),
        torrent_bytes: bytes,
        info_hash: result.info_hash().as_string(),
        magnet: result.as_magnet().to_string(),
        files,
    }
}

pub struct Seeder {
    pub runtime: tokio::runtime::Runtime,
    pub session: Arc<Session>,
    pub addr: SocketAddr,
}

impl Seeder {
    pub fn start(source_dir: &Path, torrent_bytes: Vec<u8>, overwrite: bool) -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let session = runtime.block_on(async {
            let opts = SessionOptions {
                dht: None,
                disable_trackers: true,
                disable_local_service_discovery: true,
                listen: Some(ListenerOptions {
                    listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let session = Session::new_with_opts(source_dir.to_path_buf(), opts)
                .await
                .expect("start seeder session");
            let handle = session
                .add_torrent(
                    AddTorrent::from_bytes(torrent_bytes),
                    Some(AddTorrentOptions {
                        paused: false,
                        output_folder: Some(source_dir.to_string_lossy().to_string()),
                        overwrite,
                        ..Default::default()
                    }),
                )
                .await
                .expect("seeder add torrent")
                .into_handle()
                .expect("seeder handle");
            handle
                .wait_until_initialized()
                .await
                .expect("seeder initialize");
            handle
                .wait_until_completed()
                .await
                .expect("seeder completed/verified");
            session
        });
        let addr = session.listen_addr().expect("seeder listen address");
        Self {
            runtime,
            session,
            addr,
        }
    }

    pub fn stop(self) {
        let session = self.session.clone();
        self.runtime.block_on(async move {
            session.stop().await;
        });
    }
}

impl Drop for Seeder {
    fn drop(&mut self) {
        let session = self.session.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.runtime.block_on(async move {
                session.stop().await;
            });
        }));
    }
}
