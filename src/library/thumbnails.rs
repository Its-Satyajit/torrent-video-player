use crate::core::errors::{AppError, Result};
use crate::playback::Mpv;
use crate::playback::events::PlayerEvent;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(6);

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn sanitize_component(value: &str) -> String {
    let mut out: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    if out.is_empty() {
        out.push_str("unknown");
    }
    out
}

/// Deterministic thumbnail path for a torrent file.
pub fn torrent_thumbnail_path(dir: &Path, info_hash: &str, file_index: usize) -> PathBuf {
    dir.join(format!(
        "torrent-{}-{}.png",
        sanitize_component(info_hash),
        file_index
    ))
}

/// Deterministic thumbnail path for a local file.
pub fn local_thumbnail_path(dir: &Path, source: &Path) -> PathBuf {
    let hash = fnv1a64(source.to_string_lossy().as_bytes());
    dir.join(format!("local-{hash:016x}.png"))
}

/// Deterministic cache path for the last frame played from a torrent.
pub fn torrent_last_frame_path(dir: &Path, info_hash: &str, file_index: usize) -> PathBuf {
    dir.join(format!(
        "last-frame-torrent-{}-{}.png",
        sanitize_component(info_hash),
        file_index
    ))
}

/// Deterministic cache path for the last frame played from a local file.
pub fn local_last_frame_path(dir: &Path, source: &Path) -> PathBuf {
    let hash = fnv1a64(source.to_string_lossy().as_bytes());
    dir.join(format!("last-frame-local-{hash:016x}.png"))
}

/// Generate a PNG thumbnail with a separate headless mpv instance.
///
/// Runs entirely off the playback player; callers should invoke it from a
/// background thread. Existing output files are left untouched. Failures are
/// reported as `Err` and never panic.
pub fn generate_thumbnail(source: &Path, output: &Path) -> Result<()> {
    if !source.is_file() {
        return Err(AppError::Player(format!(
            "thumbnail source is not a readable file: {}",
            source.display()
        )));
    }
    if output.exists() {
        return Ok(());
    }
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(AppError::from)?;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = output.with_file_name(format!(".thumb-{nanos}-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&tmp);

    let result = (|| -> Result<()> {
        let mpv = Mpv::new_headless(&[("screenshot-sw", "yes"), ("start", "10%")])?;
        mpv.load_path(source)?;
        let deadline = Instant::now() + THUMBNAIL_TIMEOUT;
        let mut loaded = false;
        while Instant::now() < deadline {
            for event in mpv.poll_events() {
                match event {
                    PlayerEvent::FileLoaded => loaded = true,
                    PlayerEvent::EndFile { .. } if !loaded => {
                        return Err(AppError::Player(format!(
                            "media engine could not open {} for a thumbnail",
                            source.display()
                        )));
                    }
                    _ => {}
                }
            }
            if loaded && mpv.duration().map(|d| d > 0.0).unwrap_or(false) {
                break;
            }
            if loaded && mpv.duration().is_none() && mpv.time_pos().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !loaded {
            return Err(AppError::Player(format!(
                "thumbnail generation timed out opening {}",
                source.display()
            )));
        }
        // Give the decoder a moment to produce the first frame at the start offset.
        std::thread::sleep(Duration::from_millis(120));
        while Instant::now() < deadline {
            let tmp_str = tmp.to_string_lossy().to_string();
            let _ = mpv.command(&["screenshot-to-file", &tmp_str, "video"]);
            std::thread::sleep(Duration::from_millis(150));
            if std::fs::metadata(&tmp)
                .map(|m| m.len() > 0)
                .unwrap_or(false)
            {
                std::fs::rename(&tmp, output).map_err(AppError::from)?;
                return Ok(());
            }
        }
        Err(AppError::Player(format!(
            "thumbnail generation timed out for {}",
            source.display()
        )))
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_deterministic_and_sanitized() {
        let dir = PathBuf::from("/tmp/thumbs");
        let a = torrent_thumbnail_path(&dir, "abc123", 2);
        let b = torrent_thumbnail_path(&dir, "abc123", 2);
        assert_eq!(a, b);
        assert!(a.ends_with("torrent-abc123-2.png"));
        let weird = torrent_thumbnail_path(&dir, "../evil/hash", 0);
        assert!(weird.ends_with("torrent-___evil_hash-0.png"));

        let source = PathBuf::from("/videos/movie.mp4");
        let local_a = local_thumbnail_path(&dir, &source);
        assert_eq!(local_a, local_thumbnail_path(&dir, &source));
        assert_ne!(
            local_a,
            local_thumbnail_path(&dir, Path::new("/videos/other.mp4"))
        );
        assert!(local_a.extension().and_then(|e| e.to_str()) == Some("png"));
        let frame = torrent_last_frame_path(&dir, "abc123", 2);
        assert_eq!(frame, torrent_last_frame_path(&dir, "abc123", 2));
        assert!(frame.ends_with("last-frame-torrent-abc123-2.png"));
        let local_frame = local_last_frame_path(&dir, &source);
        assert_eq!(local_frame, local_last_frame_path(&dir, &source));
        assert!(local_frame.to_string_lossy().contains("last-frame-local-"));
    }
}
