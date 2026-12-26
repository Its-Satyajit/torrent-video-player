use crate::core::errors::{AppError, Result};
use crate::core::state::TorrentFileEntry;
use crate::torrent::files::{build_file_entries, safe_join};
use crate::torrent::metadata::{
    MAX_TORRENT_METADATA_BYTES, TorrentInput, fetch_limited_url, read_limited_file,
};
use crate::torrent::ownership::ManagedFileTracker;
use crate::torrent::storage::boxed_lazy_fs_factory;
use crate::torrent::trackers::{
    TrackerList, append_trackers_to_magnet, prepend_trackers_to_torrent,
};
use librqbit::api::TorrentIdOrHash;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, DhtSessionConfig, ListenerOptions, Session, SessionOptions,
    SessionPersistenceConfig,
};
use std::collections::HashSet;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::{Builder, Handle, Runtime};

#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub download_dir: PathBuf,
    pub enable_dht: bool,
    pub enable_lsd: bool,
    pub disable_trackers: bool,
    pub listen_addr: Option<SocketAddr>,
    pub persistence_folder: Option<PathBuf>,
    pub fastresume: bool,
}

impl SessionConfig {
    pub fn app(download_dir: PathBuf, persistence_folder: Option<PathBuf>) -> Self {
        Self {
            download_dir,
            enable_dht: true,
            enable_lsd: true,
            disable_trackers: false,
            listen_addr: Some(([0, 0, 0, 0], 0).into()),
            persistence_folder,
            fastresume: true,
        }
    }

    pub fn local_test(download_dir: PathBuf, listen_addr: Option<SocketAddr>) -> Self {
        Self {
            download_dir,
            enable_dht: false,
            enable_lsd: false,
            disable_trackers: true,
            listen_addr,
            persistence_folder: None,
            fastresume: false,
        }
    }
}

/// Long-lived Tokio runtime + librqbit session.
#[derive(Clone)]
pub struct TorrentSession {
    runtime: Arc<Runtime>,
    session: Arc<Session>,
    http: reqwest::Client,
    trackers: Arc<TrackerList>,
    trackers_enabled: bool,
    ownership_tracker: Option<Arc<dyn ManagedFileTracker>>,
}

impl TorrentSession {
    pub fn new(config: SessionConfig) -> Result<Self> {
        Self::new_with_tracker(config, None)
    }

    pub fn new_with_tracker(
        config: SessionConfig,
        ownership_tracker: Option<Arc<dyn ManagedFileTracker>>,
    ) -> Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("swarmio-torrent")
            .enable_all()
            .build()
            .map_err(|e| AppError::Torrent(format!("failed to create tokio runtime: {e}")))?;

        if let Some(folder) = &config.persistence_folder {
            std::fs::create_dir_all(folder).map_err(|e| {
                AppError::Persistence(format!(
                    "cannot create torrent persistence folder {}: {e}",
                    folder.display()
                ))
            })?;
        }

        let mut opts = SessionOptions {
            dht: if config.enable_dht {
                Some(DhtSessionConfig::default())
            } else {
                None
            },
            disable_trackers: config.disable_trackers,
            disable_local_service_discovery: !config.enable_lsd,
            persistence: config.persistence_folder.as_ref().map(|folder| {
                SessionPersistenceConfig::Json {
                    folder: Some(folder.clone()),
                }
            }),
            fastresume: config.fastresume,
            listen: config.listen_addr.map(|addr| ListenerOptions {
                listen_addr: addr,
                ..Default::default()
            }),
            ..Default::default()
        };
        if opts.persistence.is_none() {
            opts.fastresume = false;
        }

        let session = runtime
            .block_on(Session::new_with_opts(config.download_dir.clone(), opts))
            .map_err(|e| AppError::Torrent(format!("failed to start torrent session: {e:#}")))?;

        let http = reqwest::Client::builder()
            .user_agent("swarmio/0.1")
            .build()
            .map_err(|e| AppError::Torrent(format!("failed to build HTTP client: {e}")))?;

        let trackers = Arc::new(TrackerList::new(config.persistence_folder.as_deref()));
        let trackers_enabled = !config.disable_trackers;

        Ok(Self {
            runtime: Arc::new(runtime),
            session,
            http,
            trackers,
            trackers_enabled,
            ownership_tracker,
        })
    }

    pub fn session(&self) -> &Arc<Session> {
        &self.session
    }

    /// Set the session-wide download cap in bytes per second. librqbit's only
    /// global limiter: every torrent shares it. `None` removes the cap.
    pub fn set_download_limit_bps(&self, bps: Option<u64>) {
        let bps = bps
            .and_then(|value| u32::try_from(value).ok())
            .and_then(std::num::NonZeroU32::new);
        self.session.ratelimits.set_download_bps(bps);
    }

    pub fn runtime_handle(&self) -> Handle {
        self.runtime.handle().clone()
    }

    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.runtime.block_on(future)
    }

    pub fn http_client(&self) -> &reqwest::Client {
        &self.http
    }

    /// Public tracker list appended to newly added torrents. Local/test
    /// sessions have trackers disabled and never perform this network lookup.
    pub async fn public_trackers(&self) -> Vec<String> {
        if !self.trackers_enabled {
            return Vec::new();
        }
        self.trackers.get_or_fetch(&self.http).await
    }

    /// Resolve metadata for any supported input and add it to the session in
    /// paused state, so no unrelated files are downloaded before selection.
    pub async fn add_paused(
        &self,
        input: &TorrentInput,
        download_dir: &Path,
        params: AddTorrentParams,
    ) -> Result<AddedTorrent> {
        std::fs::create_dir_all(download_dir).map_err(|e| {
            AppError::Io(format!(
                "cannot create download directory {}: {e}",
                download_dir.display()
            ))
        })?;
        // Fail early with an actionable error when the destination is not
        // writable, without creating any torrent files yet.
        let probe = download_dir.join(format!(
            ".swarmio-write-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        if let Err(e) = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&probe)
        {
            return Err(AppError::Io(format!(
                "download directory {} is not writable: {e}",
                download_dir.display()
            )));
        }
        let _ = std::fs::remove_file(&probe);

        let extra_trackers = if params.disable_trackers {
            Vec::new()
        } else {
            self.public_trackers().await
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
                let bytes = fetch_limited_url(&self.http, url, MAX_TORRENT_METADATA_BYTES).await?;
                let bytes = prepend_trackers_to_torrent(&bytes, &extra_trackers);
                AddTorrent::from_bytes(bytes)
            }
        };

        let opts = AddTorrentOptions {
            paused: true,
            output_folder: Some(download_dir.to_string_lossy().to_string()),
            overwrite: true,
            // Start with no selected files so librqbit does not preallocate
            // unselected entries. The lazy storage also avoids touching disk
            // until a specific file is opened; selection happens after the
            // user inspects the file list.
            only_files: Some(Vec::new()),
            storage_factory: Some(boxed_lazy_fs_factory(
                download_dir.to_path_buf(),
                self.ownership_tracker.clone(),
            )),
            disable_trackers: params.disable_trackers,
            ratelimits: params.ratelimits,
            initial_peers: params.initial_peers,
            trackers: (!extra_trackers.is_empty()).then_some(extra_trackers),
            ..Default::default()
        };

        let response = tokio::time::timeout(
            params.metadata_timeout,
            self.session.add_torrent(add, Some(opts)),
        )
        .await
        .map_err(|_| {
            AppError::Torrent(format!(
                "timed out after {:?} while resolving torrent metadata",
                params.metadata_timeout
            ))
        })?
        .map_err(|e| AppError::Torrent(format!("failed to add torrent: {e:#}")))?;

        let handle = response
            .into_handle()
            .ok_or_else(|| AppError::Torrent("torrent was added in list-only mode".into()))?;
        // The engine answers a duplicate infohash with the handle it already
        // manages, and that handle keeps writing to its own folder. Report the
        // folder the files actually land in instead of the one requested now.
        let output_folder = handle.output_folder().to_path_buf();

        match tokio::time::timeout(params.metadata_timeout, handle.wait_until_initialized()).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                let _ = self.session.delete(handle.info_hash().into(), false).await;
                return Err(AppError::Torrent(format!(
                    "torrent initialization failed: {e:#}"
                )));
            }
            Err(_) => {
                let _ = self.session.delete(handle.info_hash().into(), false).await;
                return Err(AppError::Torrent(format!(
                    "timed out after {:?} resolving torrent metadata",
                    params.metadata_timeout
                )));
            }
        }

        let info_hash = handle.info_hash().as_string();
        let name = handle
            .name()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Unnamed torrent".to_string());

        let metadata_result = handle.with_metadata(|metadata| {
            let file_list: Vec<(PathBuf, u64)> = metadata
                .file_infos
                .iter()
                .map(|fi| (fi.relative_filename.clone(), fi.len))
                .collect();
            let entries = build_file_entries(&file_list)?;
            for entry in &entries {
                safe_join(&output_folder, Path::new(&entry.relative_path))?;
            }
            let total = metadata.lengths().total_length();
            Ok::<_, AppError>((entries, total))
        });
        let (files, total_size) = match metadata_result {
            Ok(Ok(value)) => value,
            Ok(Err(e)) => {
                let _ = self.session.delete(handle.info_hash().into(), false).await;
                return Err(e);
            }
            Err(e) => {
                let _ = self.session.delete(handle.info_hash().into(), false).await;
                return Err(AppError::Torrent(format!("metadata unavailable: {e:#}")));
            }
        };

        Ok(AddedTorrent {
            handle,
            info_hash,
            name,
            files,
            total_size,
            download_dir: output_folder,
        })
    }

    pub async fn delete(
        &self,
        handle: &std::sync::Arc<librqbit::ManagedTorrent>,
        delete_files: bool,
    ) -> Result<()> {
        self.session
            .delete(TorrentIdOrHash::Hash(handle.info_hash()), delete_files)
            .await
            .map_err(|e| AppError::Torrent(format!("failed to remove torrent: {e:#}")))
    }

    pub async fn pause(&self, handle: &std::sync::Arc<librqbit::ManagedTorrent>) -> Result<()> {
        if handle.is_paused() {
            return Ok(());
        }
        self.session
            .pause(handle)
            .await
            .map_err(|e| AppError::Torrent(format!("failed to pause torrent: {e:#}")))
    }

    pub async fn unpause(&self, handle: &std::sync::Arc<librqbit::ManagedTorrent>) -> Result<()> {
        if !handle.is_paused() {
            return Ok(());
        }
        if let Err(error) = self.session.unpause(handle).await {
            // Another caller - playback opening a stream, a parallel artwork
            // fetch, the download queue - can make the torrent live between the
            // check above and this call. Reaching "running" is the goal, so that
            // race is not a failure.
            if !handle.is_paused() || format!("{error:#}").contains("already live") {
                return Ok(());
            }
            return Err(AppError::Torrent(format!(
                "failed to resume torrent: {error:#}"
            )));
        }
        Ok(())
    }

    pub async fn update_only_files(
        &self,
        handle: &std::sync::Arc<librqbit::ManagedTorrent>,
        file_indices: &[usize],
    ) -> Result<()> {
        handle
            .with_metadata(|metadata| {
                for &file_index in file_indices {
                    if file_index >= metadata.file_infos.len() {
                        return Err(AppError::InvalidInput(format!(
                            "file index {file_index} out of range"
                        )));
                    }
                }
                Ok(())
            })
            .map_err(|e| AppError::Torrent(format!("metadata unavailable: {e:#}")))??;
        let set: HashSet<usize> = file_indices.iter().copied().collect();
        self.session
            .update_only_files(handle, &set)
            .await
            .map_err(|e| AppError::Torrent(format!("failed to select files: {e:#}")))
    }
}

#[derive(Clone, Debug)]
pub struct AddTorrentParams {
    pub initial_peers: Option<Vec<SocketAddr>>,
    pub disable_trackers: bool,
    pub ratelimits: LimitsConfig,
    pub metadata_timeout: Duration,
}

impl Default for AddTorrentParams {
    fn default() -> Self {
        Self {
            initial_peers: None,
            disable_trackers: false,
            ratelimits: LimitsConfig::default(),
            metadata_timeout: Duration::from_secs(30),
        }
    }
}

pub struct AddedTorrent {
    pub handle: std::sync::Arc<librqbit::ManagedTorrent>,
    pub info_hash: String,
    pub name: String,
    pub files: Vec<TorrentFileEntry>,
    pub total_size: u64,
    pub download_dir: PathBuf,
}
