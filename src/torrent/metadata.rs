use crate::core::errors::{AppError, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MAX_TORRENT_METADATA_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_MAGNET_LEN: usize = 8 * 1024;
pub const MAX_TORRENT_FILES: usize = 10_000;
pub const MAX_PATH_LEN: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TorrentInput {
    Magnet(String),
    TorrentFile(PathBuf),
    Url(String),
}

impl TorrentInput {
    pub fn raw(&self) -> String {
        match self {
            TorrentInput::Magnet(s) => s.clone(),
            TorrentInput::TorrentFile(p) => p.to_string_lossy().to_string(),
            TorrentInput::Url(s) => s.clone(),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            TorrentInput::Magnet(_) => "magnet",
            TorrentInput::TorrentFile(_) => "torrent file",
            TorrentInput::Url(_) => "torrent URL",
        }
    }
}

/// Validate and classify user input as a magnet URI, local .torrent file, or
/// HTTP(S) .torrent URL.
pub fn parse_torrent_input(input: &str) -> Result<TorrentInput> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput("torrent input is empty".into()));
    }
    if trimmed.len() > MAX_MAGNET_LEN
        && !trimmed.starts_with("http://")
        && !trimmed.starts_with("https://")
    {
        return Err(AppError::InvalidInput(format!(
            "torrent input is too long ({} bytes, max {})",
            trimmed.len(),
            MAX_MAGNET_LEN
        )));
    }

    if let Some(rest) = trimmed.strip_prefix("magnet:") {
        let full = format!("magnet:{rest}");
        librqbit::Magnet::parse(&full)
            .map_err(|e| AppError::InvalidInput(format!("invalid magnet link: {e:#}")))?;
        return Ok(TorrentInput::Magnet(full));
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let url = url::Url::parse(trimmed)
            .map_err(|e| AppError::InvalidInput(format!("invalid torrent URL: {e}")))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(AppError::InvalidInput(format!(
                "unsupported URL scheme: {}",
                url.scheme()
            )));
        }
        if url.host_str().is_none() {
            return Err(AppError::InvalidInput("torrent URL has no host".into()));
        }
        if url.path().to_ascii_lowercase().ends_with(".torrent") {
            return Ok(TorrentInput::Url(url.to_string()));
        }
        // URLs are still allowed for tracker-style metadata endpoints, but the
        // response is size-limited when fetched.
        return Ok(TorrentInput::Url(url.to_string()));
    }

    // Any other scheme such as ftp:// or file:// is rejected explicitly.
    if let Some(colon) = trimmed.find("://") {
        let scheme = &trimmed[..colon];
        if !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        {
            return Err(AppError::InvalidInput(format!(
                "unsupported torrent scheme: {scheme}://"
            )));
        }
    }

    let path = PathBuf::from(trimmed);
    validate_local_torrent_file(&path)?;
    Ok(TorrentInput::TorrentFile(path))
}

pub fn validate_local_torrent_file(path: &Path) -> Result<()> {
    let meta = std::fs::metadata(path).map_err(|e| {
        AppError::InvalidInput(format!("cannot open torrent file {}: {e}", path.display()))
    })?;
    if !meta.is_file() {
        return Err(AppError::InvalidInput(format!(
            "torrent path is not a file: {}",
            path.display()
        )));
    }
    if meta.len() == 0 {
        return Err(AppError::InvalidInput("torrent file is empty".into()));
    }
    if meta.len() > MAX_TORRENT_METADATA_BYTES {
        return Err(AppError::InvalidInput(format!(
            "torrent file is too large ({} bytes, max {})",
            meta.len(),
            MAX_TORRENT_METADATA_BYTES
        )));
    }
    Ok(())
}

pub fn read_limited_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    if meta.len() > max_bytes {
        return Err(AppError::InvalidInput(format!(
            "torrent metadata is too large ({} bytes, max {})",
            meta.len(),
            max_bytes
        )));
    }
    let bytes = std::fs::read(path)?;
    if bytes.len() as u64 > max_bytes {
        return Err(AppError::InvalidInput(format!(
            "torrent metadata is too large ({} bytes, max {})",
            bytes.len(),
            max_bytes
        )));
    }
    Ok(bytes)
}

/// The infohash of raw `.torrent` bytes, computed without touching the
/// session. Used to recognise a torrent the app already manages.
pub fn infohash_from_torrent_bytes(bytes: &[u8]) -> Option<String> {
    librqbit::torrent_from_bytes(bytes)
        .ok()
        .map(|meta| meta.info_hash.as_string())
}

/// The infohash of a local `.torrent` file, or `None` when it cannot be read or
/// parsed (the normal add path reports those errors with detail).
pub fn torrent_file_infohash(path: &Path) -> Option<String> {
    let bytes = read_limited_file(path, MAX_TORRENT_METADATA_BYTES).ok()?;
    infohash_from_torrent_bytes(&bytes)
}

pub async fn fetch_limited_url(
    client: &reqwest::Client,
    url: &str,
    max_bytes: u64,
) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::Torrent(format!("failed to fetch torrent URL: {e}")))?;
    if !response.status().is_success() {
        return Err(AppError::Torrent(format!(
            "torrent URL returned HTTP {}",
            response.status()
        )));
    }
    if let Some(len) = response.content_length()
        && len > max_bytes
    {
        return Err(AppError::InvalidInput(format!(
            "remote torrent metadata is too large ({len} bytes, max {max_bytes})"
        )));
    }
    let mut bytes = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| AppError::Torrent(format!("failed reading torrent URL: {e}")))?
    {
        if bytes.len() as u64 + chunk.len() as u64 > max_bytes {
            return Err(AppError::InvalidInput(format!(
                "remote torrent metadata exceeded {max_bytes} bytes"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.is_empty() {
        return Err(AppError::InvalidInput(
            "remote torrent file is empty".into(),
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_magnet() {
        let input = "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn=BigBuckBunny";
        let parsed = parse_torrent_input(input).unwrap();
        assert!(matches!(parsed, TorrentInput::Magnet(_)));
    }

    #[test]
    fn rejects_magnet_without_info_hash() {
        let err = parse_torrent_input("magnet:?dn=NoHash").unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }

    #[test]
    fn rejects_unsupported_scheme() {
        let err = parse_torrent_input("ftp://example.com/a.torrent").unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }

    #[test]
    fn rejects_oversized_input() {
        let huge = format!(
            "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn={}",
            "a".repeat(MAX_MAGNET_LEN + 10)
        );
        assert!(parse_torrent_input(&huge).is_err());
    }

    #[test]
    fn accepts_existing_torrent_file_and_rejects_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.torrent");
        std::fs::write(&path, b"d4:infod4:name1:aee").unwrap();
        let parsed = parse_torrent_input(path.to_str().unwrap()).unwrap();
        assert_eq!(parsed, TorrentInput::TorrentFile(path));
        assert!(parse_torrent_input("/nonexistent/nope.torrent").is_err());
    }

    #[test]
    fn validates_urls() {
        let parsed = parse_torrent_input("https://example.com/test.torrent").unwrap();
        assert!(matches!(parsed, TorrentInput::Url(_)));
        assert!(parse_torrent_input("http://").is_err());
    }
}
