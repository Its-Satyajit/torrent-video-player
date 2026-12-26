//! Auto-append a curated public BitTorrent tracker list to every added
//! torrent.
//!
//! The list comes from the `ngosang/trackerslist` `trackers_best_ip.txt` file.
//! The three URLs below are mirrors of the same file; they are raced in
//! parallel and the first valid response wins. The result is cached in memory
//! and on disk so later additions and offline starts reuse the last known
//! list without delaying torrent resolution.

use crate::core::errors::{AppError, Result};
use futures::FutureExt;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TRACKER_LIST_URLS: [&str; 3] = [
    "https://raw.githubusercontent.com/ngosang/trackerslist/master/trackers_best_ip.txt",
    "https://ngosang.github.io/trackerslist/trackers_best_ip.txt",
    "https://cdn.jsdelivr.net/gh/ngosang/trackerslist@master/trackers_best_ip.txt",
];

pub const TRACKER_CACHE_FILE: &str = "trackers_best_ip.txt";
const MAX_TRACKER_LIST_BYTES: u64 = 256 * 1024;
const MAX_TRACKERS: usize = 200;
const FETCH_TIMEOUT: Duration = Duration::from_secs(6);
const RETRY_FAILED_FETCH_AFTER: Duration = Duration::from_secs(300);

/// Parse one tracker URL per line, ignoring blank lines, comments, duplicate
/// entries, unsupported schemes and excess entries.
pub fn parse_tracker_list(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut trackers = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Ok(url) = url::Url::parse(line) else {
            continue;
        };
        if !matches!(url.scheme(), "udp" | "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            continue;
        }
        if seen.insert(line.to_string()) {
            trackers.push(line.to_string());
            if trackers.len() >= MAX_TRACKERS {
                break;
            }
        }
    }
    trackers
}

/// Trackers already present in a magnet URI, in their original order.
pub fn magnet_trackers(raw: &str) -> Vec<String> {
    let Ok(url) = url::Url::parse(raw) else {
        return Vec::new();
    };
    if url.scheme() != "magnet" {
        return Vec::new();
    }
    url.query_pairs()
        .filter_map(|(key, value)| (key == "tr").then(|| value.into_owned()))
        .collect()
}

/// Rewrite a .torrent payload so its tracker list starts with `trackers` and
/// keeps the embedded trackers after them. The raw `info` dictionary is copied
/// byte for byte, so the infohash is unchanged.
pub fn prepend_trackers_to_torrent(bytes: &[u8], trackers: &[String]) -> Vec<u8> {
    if trackers.is_empty() {
        return bytes.to_vec();
    }
    let Ok(meta) = librqbit::torrent_from_bytes(bytes) else {
        return bytes.to_vec();
    };
    let embedded: Vec<String> = meta
        .iter_announce()
        .filter_map(|tracker| std::str::from_utf8(tracker.as_ref()).ok())
        .map(str::to_string)
        .collect();
    let mut ordered: Vec<String> = Vec::new();
    for tracker in trackers.iter().chain(embedded.iter()) {
        if valid_tracker(tracker) && !ordered.contains(tracker) {
            ordered.push(tracker.clone());
        }
    }
    if ordered.is_empty() {
        return bytes.to_vec();
    }
    rewrite_torrent_trackers(bytes, &ordered).unwrap_or_else(|_| bytes.to_vec())
}

fn valid_tracker(raw: &str) -> bool {
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    matches!(url.scheme(), "udp" | "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn write_bencode_string(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(value.len().to_string().as_bytes());
    out.push(b':');
    out.extend_from_slice(value);
}

fn parse_bencode_string(bytes: &[u8], start: usize) -> std::result::Result<(String, usize), ()> {
    let mut pos = start;
    let mut len = 0usize;
    let mut saw_digit = false;
    while let Some(byte) = bytes.get(pos) {
        if byte.is_ascii_digit() {
            saw_digit = true;
            len = len
                .checked_mul(10)
                .and_then(|value| value.checked_add((byte - b'0') as usize))
                .ok_or(())?;
            pos += 1;
        } else {
            break;
        }
    }
    if !saw_digit || bytes.get(pos) != Some(&b':') {
        return Err(());
    }
    pos += 1;
    let end = pos.checked_add(len).ok_or(())?;
    let value = std::str::from_utf8(bytes.get(pos..end).ok_or(())?)
        .map_err(|_| ())?
        .to_string();
    Ok((value, end))
}

fn skip_bencode_value(bytes: &[u8], start: usize) -> std::result::Result<usize, ()> {
    match *bytes.get(start).ok_or(())? {
        b'i' => {
            let end = bytes
                .get(start + 1..)
                .and_then(|rest| rest.iter().position(|byte| *byte == b'e'))
                .ok_or(())?;
            Ok(start + 1 + end + 1)
        }
        b'l' | b'd' => {
            let mut pos = start + 1;
            while bytes.get(pos) != Some(&b'e') {
                if bytes.get(pos).is_none() {
                    return Err(());
                }
                pos = skip_bencode_value(bytes, pos)?;
            }
            Ok(pos + 1)
        }
        _ => {
            let (_, end) = parse_bencode_string(bytes, start)?;
            Ok(end)
        }
    }
}

fn rewrite_torrent_trackers(bytes: &[u8], trackers: &[String]) -> std::result::Result<Vec<u8>, ()> {
    if bytes.first() != Some(&b'd') {
        return Err(());
    }
    let mut entries: Vec<(&[u8], &[u8])> = Vec::new();
    let mut pos = 1;
    while bytes.get(pos) != Some(&b'e') {
        let key_start = pos;
        let (key, after_key) = parse_bencode_string(bytes, pos)?;
        let value_start = after_key;
        let value_end = skip_bencode_value(bytes, value_start)?;
        if key != "announce" && key != "announce-list" {
            entries.push((&bytes[key_start..after_key], &bytes[value_start..value_end]));
        }
        pos = value_end;
    }
    let mut out = Vec::with_capacity(bytes.len() + trackers.len() * 64);
    out.push(b'd');
    for (key, value) in entries {
        out.extend_from_slice(key);
        out.extend_from_slice(value);
    }
    out.extend_from_slice(b"8:announce");
    write_bencode_string(&mut out, trackers[0].as_bytes());
    out.extend_from_slice(b"13:announce-list");
    out.push(b'l');
    out.push(b'l');
    for tracker in trackers {
        write_bencode_string(&mut out, tracker.as_bytes());
    }
    out.extend_from_slice(b"ee");
    out.push(b'e');
    Ok(out)
}

/// Return a magnet URI with extra trackers appended after existing ones.
pub fn append_magnet_trackers(raw: &str, trackers: &[String]) -> Result<String> {
    rebuild_magnet(raw, &[], trackers)
}

/// Return a magnet URI with `trackers` placed before the magnet's own
/// trackers. Existing trackers keep their relative order and duplicates are
/// skipped.
pub fn append_trackers_to_magnet(raw: &str, trackers: &[String]) -> Result<String> {
    let existing = magnet_trackers(raw);
    rebuild_magnet(raw, trackers, &existing)
}

fn rebuild_magnet(raw: &str, leading: &[String], trailing: &[String]) -> Result<String> {
    let url = url::Url::parse(raw)
        .map_err(|e| AppError::InvalidInput(format!("invalid magnet link: {e}")))?;
    if url.scheme() != "magnet" {
        return Err(AppError::InvalidInput(
            "expected a magnet URI when appending trackers".into(),
        ));
    }
    let mut seen: HashSet<String> = HashSet::new();
    let other_pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| key != "tr")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let mut out = url;
    out.set_query(None);
    {
        let mut pairs = out.query_pairs_mut();
        for (key, value) in other_pairs {
            pairs.append_pair(&key, &value);
        }
        for tracker in leading.iter().chain(trailing.iter()) {
            if seen.insert(tracker.clone()) {
                pairs.append_pair("tr", tracker);
            }
        }
    }
    Ok(out.to_string())
}

struct TrackerCache {
    trackers: Option<Arc<Vec<String>>>,
    fetched_at: Option<Instant>,
}

/// Fetching + cached access to the public tracker list.
pub struct TrackerList {
    sources: Vec<String>,
    cache_path: Option<PathBuf>,
    timeout: Duration,
    cache: Mutex<TrackerCache>,
    fetch_lock: tokio::sync::Mutex<()>,
}

impl TrackerList {
    pub fn new(persistence_folder: Option<&Path>) -> Self {
        let sources = TRACKER_LIST_URLS
            .iter()
            .map(|url| (*url).to_string())
            .collect();
        let cache_path = persistence_folder.map(|folder| folder.join(TRACKER_CACHE_FILE));
        Self::with_sources(sources, cache_path, FETCH_TIMEOUT)
    }

    fn with_sources(sources: Vec<String>, cache_path: Option<PathBuf>, timeout: Duration) -> Self {
        Self {
            sources,
            cache_path,
            timeout,
            cache: Mutex::new(TrackerCache {
                trackers: None,
                fetched_at: None,
            }),
            fetch_lock: tokio::sync::Mutex::new(()),
        }
    }

    fn memory_trackers(&self) -> Option<Arc<Vec<String>>> {
        self.cache
            .lock()
            .ok()
            .and_then(|cache| cache.trackers.clone())
    }

    fn should_retry(&self) -> bool {
        let Ok(cache) = self.cache.lock() else {
            return false;
        };
        match (&cache.trackers, cache.fetched_at) {
            (None, _) => true,
            (Some(trackers), Some(at)) => {
                trackers.is_empty() && at.elapsed() >= RETRY_FAILED_FETCH_AFTER
            }
            (Some(_), None) => true,
        }
    }

    /// Return the tracker list, fetching from the mirrors on first use. On
    /// network failure the last disk cache is used, and if there is none the
    /// list is empty so adding a torrent never fails because of this lookup.
    pub async fn get_or_fetch(&self, client: &reqwest::Client) -> Vec<String> {
        if let Some(trackers) = self.memory_trackers()
            && !self.should_retry()
        {
            return (*trackers).clone();
        }

        let _guard = self.fetch_lock.lock().await;
        if let Some(trackers) = self.memory_trackers()
            && !self.should_retry()
        {
            return (*trackers).clone();
        }

        let disk = self.read_cache();
        let list = match self.fetch_from_mirrors(client).await {
            Ok(list) if !list.is_empty() => {
                self.write_cache(&list);
                list
            }
            _ => disk.unwrap_or_default(),
        };
        let trackers = Arc::new(list);
        if let Ok(mut cache) = self.cache.lock() {
            cache.trackers = Some(trackers.clone());
            cache.fetched_at = Some(Instant::now());
        }
        (*trackers).clone()
    }

    async fn fetch_from_mirrors(&self, client: &reqwest::Client) -> Result<Vec<String>> {
        if self.sources.is_empty() {
            return Err(AppError::Torrent(
                "no tracker list mirrors configured".into(),
            ));
        }
        let futures = self.sources.iter().map(|source| {
            let client = client.clone();
            let source = source.clone();
            let timeout = self.timeout;
            async move { fetch_tracker_source(&client, &source, timeout).await }.boxed()
        });
        match futures::future::select_ok(futures).await {
            Ok((list, _)) => Ok(list),
            Err(error) => Err(error),
        }
    }

    fn read_cache(&self) -> Option<Vec<String>> {
        let path = self.cache_path.as_ref()?;
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_TRACKER_LIST_BYTES {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let trackers = parse_tracker_list(&text);
        (!trackers.is_empty()).then_some(trackers)
    }

    fn write_cache(&self, trackers: &[String]) {
        let Some(path) = self.cache_path.as_ref() else {
            return;
        };
        if let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return;
        }
        let mut content = trackers.join("\n");
        content.push('\n');
        let temp = path.with_extension("tmp");
        if std::fs::write(&temp, content).is_ok() && std::fs::rename(&temp, path).is_err() {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::rename(&temp, path);
        }
    }
}

async fn fetch_tracker_source(
    client: &reqwest::Client,
    source: &str,
    timeout: Duration,
) -> Result<Vec<String>> {
    let response = client
        .get(source)
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| AppError::Torrent(format!("failed to fetch tracker list: {e}")))?;
    if !response.status().is_success() {
        return Err(AppError::Torrent(format!(
            "tracker list returned HTTP {}",
            response.status()
        )));
    }
    if let Some(length) = response.content_length()
        && length > MAX_TRACKER_LIST_BYTES
    {
        return Err(AppError::InvalidInput(format!(
            "tracker list is too large ({length} bytes, max {MAX_TRACKER_LIST_BYTES})"
        )));
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| AppError::Torrent(format!("failed reading tracker list: {e}")))?
    {
        if bytes.len() as u64 + chunk.len() as u64 > MAX_TRACKER_LIST_BYTES {
            return Err(AppError::InvalidInput(format!(
                "tracker list exceeded {MAX_TRACKER_LIST_BYTES} bytes"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.is_empty() {
        return Err(AppError::InvalidInput("tracker list is empty".into()));
    }
    let text = String::from_utf8_lossy(&bytes);
    let trackers = parse_tracker_list(&text);
    if trackers.is_empty() {
        return Err(AppError::InvalidInput(
            "tracker list contains no usable trackers".into(),
        ));
    }
    Ok(trackers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn http_server(body: &'static str, status: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://127.0.0.1:{port}/trackers.txt")
    }

    #[test]
    fn parses_deduplicates_and_filters_trackers() {
        let trackers = parse_tracker_list(
            "\n# comment\nudp://tracker.one:80/announce\n\nhttp://tracker.two:1337/announce\nudp://tracker.one:80/announce\nftp://ignored/announce\nnot a url\nhttps://tracker.three/announce\n",
        );
        assert_eq!(
            trackers,
            vec![
                "udp://tracker.one:80/announce",
                "http://tracker.two:1337/announce",
                "https://tracker.three/announce",
            ]
        );
    }

    #[test]
    fn appends_trackers_to_magnets_without_losing_existing_data() {
        let magnet = "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn=Big%20Buck%20Bunny&tr=udp://existing:80/announce";
        let trackers = vec![
            "udp://tracker.example:6969/announce".to_string(),
            "udp://existing:80/announce".to_string(),
        ];
        let appended = append_trackers_to_magnet(magnet, &trackers).unwrap();
        let parsed = librqbit::Magnet::parse(&appended).unwrap();
        assert_eq!(
            parsed.trackers,
            vec![
                "udp://tracker.example:6969/announce",
                "udp://existing:80/announce"
            ]
        );
        assert_eq!(parsed.name.as_deref(), Some("Big Buck Bunny"));
        assert_eq!(
            append_trackers_to_magnet(&appended, &trackers).unwrap(),
            appended,
            "appending twice must be idempotent"
        );
    }

    #[test]
    fn torrent_rewrite_keeps_info_bytes_and_puts_curated_first() {
        let original = b"d8:announce13:udp://old:80/4:infod4:name1:xee";
        let rewritten = rewrite_torrent_trackers(
            original,
            &["udp://curated:80/".to_string(), "udp://old:80/".to_string()],
        )
        .unwrap();
        let text = String::from_utf8_lossy(&rewritten);
        assert!(text.contains("4:infod4:name1:xe"));
        assert!(
            text.find("udp://curated:80/").unwrap() < text.find("udp://old:80/").unwrap(),
            "curated tracker must appear before the embedded tracker"
        );
    }

    #[test]
    fn tracker_list_races_mirrors_and_falls_back_to_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_path = tmp.path().join("cache").join(TRACKER_CACHE_FILE);
        let bad = "http://127.0.0.1:1/trackers.txt".to_string();
        let good = http_server(
            "udp://tracker.good:80/announce\n\nhttp://tracker.good:1337/announce\n",
            "200 OK",
        );
        let client = reqwest::Client::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let list = TrackerList::with_sources(
            vec![bad.clone(), good],
            Some(cache_path.clone()),
            Duration::from_millis(500),
        );
        let fetched = runtime.block_on(list.get_or_fetch(&client));
        assert_eq!(
            fetched,
            vec![
                "udp://tracker.good:80/announce",
                "http://tracker.good:1337/announce"
            ]
        );
        let cached = std::fs::read_to_string(&cache_path).unwrap();
        assert!(cached.contains("udp://tracker.good:80/announce"));

        // All mirrors unavailable: reuse the last disk cache.
        let offline =
            TrackerList::with_sources(vec![bad], Some(cache_path), Duration::from_millis(200));
        let fallback = runtime.block_on(offline.get_or_fetch(&client));
        assert_eq!(fallback, fetched);
    }

    #[test]
    fn tracker_list_failure_returns_empty_without_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let client = reqwest::Client::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let list = TrackerList::with_sources(
            vec!["http://127.0.0.1:1/trackers.txt".into()],
            Some(tmp.path().join("missing-trackers.txt")),
            Duration::from_millis(200),
        );
        assert!(runtime.block_on(list.get_or_fetch(&client)).is_empty());
    }
}
