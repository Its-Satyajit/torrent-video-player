//! Metadata-only torrent inspection through the existing librqbit session.
//!
//! Uses librqbit's `list_only` mode: metadata is resolved (for magnets, from
//! peers/trackers) and the file list is returned without adding the torrent to
//! the session and without downloading any content.

use crate::core::errors::{AppError, Result};
use crate::media::MediaFile;
use crate::torrent::metadata::{
    MAX_TORRENT_METADATA_BYTES, TorrentInput, fetch_limited_url, read_limited_file,
};
use crate::torrent::session::TorrentSession;
use crate::torrent::trackers::{append_trackers_to_magnet, prepend_trackers_to_torrent};
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse};
use std::net::SocketAddr;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct InspectOptions {
    pub timeout: Duration,
    pub initial_peers: Option<Vec<SocketAddr>>,
    pub disable_trackers: bool,
}

impl InspectOptions {
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            initial_peers: None,
            disable_trackers: false,
        }
    }
}

/// Raw metadata resolved from a magnet, torrent file or URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawTorrentMetadata {
    pub info_hash: String,
    pub name: String,
    pub files: Vec<MediaFile>,
    pub total_size: u64,
}

/// Resolve torrent metadata without downloading content or joining the
/// session's torrent list.
pub async fn inspect_list_only(
    session: &TorrentSession,
    input: &TorrentInput,
    opts: &InspectOptions,
) -> Result<RawTorrentMetadata> {
    let extra_trackers = if opts.disable_trackers {
        Vec::new()
    } else {
        session.public_trackers().await
    };
    let add = match input {
        TorrentInput::Magnet(raw) => {
            let magnet = if extra_trackers.is_empty() {
                raw.clone()
            } else {
                match append_trackers_to_magnet(raw, &extra_trackers) {
                    Ok(magnet) => magnet,
                    Err(error) => {
                        tracing::warn!(%error, "could not append public trackers to magnet");
                        raw.clone()
                    }
                }
            };
            AddTorrent::from_url(magnet)
        }
        TorrentInput::TorrentFile(path) => {
            let bytes = read_limited_file(path, MAX_TORRENT_METADATA_BYTES)?;
            let bytes = prepend_trackers_to_torrent(&bytes, &extra_trackers);
            AddTorrent::from_bytes(bytes)
        }
        TorrentInput::Url(url) => {
            let bytes =
                fetch_limited_url(session.http_client(), url, MAX_TORRENT_METADATA_BYTES).await?;
            let bytes = prepend_trackers_to_torrent(&bytes, &extra_trackers);
            AddTorrent::from_bytes(bytes)
        }
    };
    let list_opts = AddTorrentOptions {
        list_only: true,
        paused: true,
        output_folder: None,
        disable_trackers: opts.disable_trackers,
        initial_peers: opts.initial_peers.clone(),
        trackers: (!extra_trackers.is_empty()).then_some(extra_trackers),
        ..Default::default()
    };
    let response = tokio::time::timeout(
        opts.timeout,
        session.session().add_torrent(add, Some(list_opts)),
    )
    .await
    .map_err(|_| {
        AppError::Torrent(format!(
            "timed out after {:?} while resolving torrent metadata",
            opts.timeout
        ))
    })?
    .map_err(|e| AppError::Torrent(format!("failed to resolve torrent metadata: {e:#}")))?;

    match response {
        AddTorrentResponse::ListOnly(list) => {
            let info_hash = list.info_hash.as_string();
            let name = list
                .info
                .name()
                .map(|n| n.to_string())
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| "Unnamed torrent".to_string());
            let mut files = Vec::new();
            let mut total_size = 0u64;
            for (index, details) in list.info.iter_file_details().enumerate() {
                if details.attrs().padding {
                    continue;
                }
                total_size += details.len;
                // Torrent file lists use `/` as the separator everywhere else
                // (`build_file_entries`); Windows paths come back with `\\`.
                files.push(MediaFile::new(
                    index,
                    details.filename.to_string().replace('\\', "/"),
                    details.len,
                ));
            }
            Ok(RawTorrentMetadata {
                info_hash,
                name,
                files,
                total_size,
            })
        }
        _ => Err(AppError::Torrent(
            "torrent engine returned an unexpected response for a list-only request".into(),
        )),
    }
}

/// Blocking wrapper used by background worker threads.
pub fn inspect_list_only_blocking(
    session: &TorrentSession,
    input: &TorrentInput,
    opts: InspectOptions,
) -> Result<RawTorrentMetadata> {
    session.block_on(inspect_list_only(session, input, &opts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent::session::SessionConfig;

    #[test]
    fn list_only_reads_a_torrent_file_without_downloading() {
        let tmp = tempfile::tempdir().unwrap();
        let content = tmp.path().join("source").join("clip.mp4");
        std::fs::create_dir_all(content.parent().unwrap()).unwrap();
        std::fs::write(&content, vec![7u8; 4096]).unwrap();
        let torrent = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let spawner = librqbit::spawn_utils::BlockingSpawner::new(1);
                librqbit::create_torrent(
                    &content,
                    librqbit::CreateTorrentOptions::default(),
                    &spawner,
                )
                .await
            })
            .unwrap();
        let torrent_path = tmp.path().join("clip.torrent");
        std::fs::write(&torrent_path, torrent.as_bytes().unwrap()).unwrap();

        let session = TorrentSession::new(SessionConfig::local_test(
            tmp.path().join("dl"),
            Some(([127, 0, 0, 1], 0).into()),
        ))
        .unwrap();
        let raw = session
            .block_on(inspect_list_only(
                &session,
                &TorrentInput::TorrentFile(torrent_path),
                &InspectOptions::new(Duration::from_secs(10)),
            ))
            .unwrap();
        assert_eq!(raw.files.len(), 1);
        assert_eq!(raw.files[0].path, "clip.mp4");
        assert_eq!(raw.files[0].size, 4096);
        assert_eq!(raw.total_size, 4096);
        assert_eq!(raw.info_hash.len(), 40);
        // List-only inspection must not add the torrent to the session.
        let count = session.session().with_torrents(|torrents| torrents.count());
        assert_eq!(count, 0, "list-only mode must not register the torrent");
        // Nothing was downloaded.
        let downloaded = tmp.path().join("dl").join("clip.mp4");
        assert!(!downloaded.exists());
    }

    #[test]
    fn unavailable_magnet_times_out_with_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let mut config =
            SessionConfig::local_test(tmp.path().join("dl"), Some(([127, 0, 0, 1], 0).into()));
        config.enable_dht = false;
        let session = TorrentSession::new(config).unwrap();
        let magnet = "magnet:?xt=urn:btih:0000000000000000000000000000000000000001&dn=Nothing";
        let opts = InspectOptions {
            timeout: Duration::from_millis(600),
            initial_peers: Some(vec![]),
            disable_trackers: true,
        };
        let start = std::time::Instant::now();
        let result = session.block_on(inspect_list_only(
            &session,
            &TorrentInput::Magnet(magnet.into()),
            &opts,
        ));
        assert!(result.is_err(), "unavailable magnet must not resolve");
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
