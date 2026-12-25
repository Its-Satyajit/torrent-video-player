//! Self-update support backed by GitHub Releases.
//!
//! Checks the latest release, downloads the matching platform archive, stages
//! the executable under the app data directory, and swaps it in on the next
//! launch. Nothing is deleted or replaced while the current process is running.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::Path;

pub const UPDATE_API_URL: &str =
    "https://api.github.com/repos/Its-Satyajit/torrent-video-player/releases/latest";

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A newer release that has a downloadable asset for this platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRelease {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub notes: Option<String>,
    pub checksum_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PendingUpdate {
    version: String,
    executable: String,
}

fn api_url() -> String {
    std::env::var("TVP_UPDATE_API_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| UPDATE_API_URL.to_string())
}

fn user_agent() -> String {
    format!("torrent-video-player/{CURRENT_VERSION}")
}

/// True when `latest` is a strictly newer dotted numeric version than
/// `current`. Leading `v` is ignored; non-numeric suffixes are ignored.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |value: &str| -> Vec<u64> {
        value
            .trim()
            .trim_start_matches(['v', 'V'])
            .split('.')
            .map(|part| {
                part.chars()
                    .take_while(|ch| ch.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let latest = parse(latest);
    let current = parse(current);
    for index in 0..latest.len().max(current.len()) {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

fn matches_platform_asset(name: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        name.starts_with("torrent-video-player-")
            && name.ends_with(".tar.gz")
            && name.contains(&format!("-linux-{}.tar.gz", std::env::consts::ARCH))
    }
    #[cfg(target_os = "windows")]
    {
        name.starts_with("torrent-video-player-")
            && name.ends_with(".zip")
            && name.contains(&format!("-windows-{}.zip", std::env::consts::ARCH))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = name;
        false
    }
}

/// Parse a GitHub `/releases/latest` payload into an available update for this
/// platform. Returns `Ok(None)` when the release is not newer.
pub fn parse_latest_release(body: &str, current: &str) -> Result<Option<UpdateRelease>, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("invalid release response: {e}"))?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "release response has no tag_name".to_string())?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if !is_newer_version(&version, current) {
        return Ok(None);
    }
    let html_url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let notes = value
        .get("body")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|body| !body.is_empty())
        .map(str::to_string);
    let assets = value
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut selected: Option<(String, String)> = None;
    let mut checksum_url: Option<String> = None;
    for asset in &assets {
        let Some(name) = asset.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(url) = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
        else {
            continue;
        };
        if name.eq_ignore_ascii_case("SHA256SUMS")
            || name.eq_ignore_ascii_case("SHA256SUMS.txt")
            || name.eq_ignore_ascii_case("sha256sums.txt")
        {
            checksum_url = Some(url);
        } else if matches_platform_asset(name) {
            selected = Some((name.to_string(), url));
        }
    }
    let Some((asset_name, asset_url)) = selected else {
        return Err(format!(
            "release {tag} has no package for this platform ({} {})",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    };
    Ok(Some(UpdateRelease {
        version,
        tag: tag.to_string(),
        html_url,
        asset_name,
        asset_url,
        notes,
        checksum_url,
    }))
}

fn block_on<F: std::future::Future>(future: F) -> Result<F::Output, String> {
    let runtime = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;
    Ok(runtime.block_on(future))
}

/// Query GitHub releases for a newer build. Returns `Ok(None)` when up to date.
pub fn check_latest_release() -> Result<Option<UpdateRelease>, String> {
    let client = reqwest::Client::builder()
        .user_agent(user_agent())
        .build()
        .map_err(|e| format!("update HTTP client: {e}"))?;
    let url = api_url();
    let response = block_on(async move {
        let response = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("update check failed: {e}"))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| format!("update check read failed: {e}"))?;
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(format!("update check returned HTTP {status}: {body}"));
        }
        Ok(Some(body))
    })??;
    let Some(response) = response else {
        return Ok(None);
    };
    parse_latest_release(&response, CURRENT_VERSION)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn expected_checksum(checksums: &str, asset_name: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == asset_name).then(|| hash.to_ascii_lowercase())
    })
}

fn download_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let url = url.to_string();
    let client = client.clone();
    block_on(async move {
        let response = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("download failed: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("download returned HTTP {status}"));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| format!("download read failed: {e}"))?;
        Ok(bytes.to_vec())
    })?
}

/// Download the release archive, verify its checksum when the release provides
/// `SHA256SUMS`, extract the executable, and stage it for the next launch.
pub fn download_and_stage(data_dir: &Path, release: &UpdateRelease) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent(user_agent())
        .build()
        .map_err(|e| format!("update HTTP client: {e}"))?;
    let archive = download_bytes(&client, &release.asset_url)?;
    if let Some(checksum_url) = &release.checksum_url {
        let text = String::from_utf8(download_bytes(&client, checksum_url)?)
            .map_err(|_| "checksum file is not UTF-8".to_string())?;
        let Some(expected) = expected_checksum(&text, &release.asset_name) else {
            return Err(format!(
                "checksum file has no entry for {}",
                release.asset_name
            ));
        };
        let actual = sha256_hex(&archive);
        if actual != expected {
            return Err(format!(
                "checksum mismatch for {}: expected {expected}, got {actual}",
                release.asset_name
            ));
        }
    }
    let updates_dir = data_dir.join("updates");
    let download_dir = updates_dir.join("download");
    let staged_dir = updates_dir.join("staged");
    let _ = std::fs::remove_dir_all(&download_dir);
    std::fs::create_dir_all(&download_dir)
        .map_err(|e| format!("create update directory failed: {e}"))?;
    std::fs::create_dir_all(&staged_dir)
        .map_err(|e| format!("create staged directory failed: {e}"))?;

    let archive_path = download_dir.join(&release.asset_name);
    std::fs::write(&archive_path, &archive)
        .map_err(|e| format!("save update archive failed: {e}"))?;
    let executable_name = if cfg!(target_os = "windows") {
        "torrent-video-player.exe"
    } else {
        "torrent-video-player"
    };
    let staged_path = staged_dir.join(executable_name);
    let _ = std::fs::remove_file(&staged_path);
    if release.asset_name.ends_with(".tar.gz") {
        extract_tar_gz(&archive_path, executable_name, &staged_path)?;
    } else if release.asset_name.ends_with(".zip") {
        extract_zip(&archive_path, executable_name, &staged_path)?;
    } else {
        return Err(format!(
            "unsupported update archive format: {}",
            release.asset_name
        ));
    }
    validate_executable(&staged_path)?;
    let pending = PendingUpdate {
        version: release.version.clone(),
        executable: executable_name.to_string(),
    };
    let pending_path = updates_dir.join("pending.json");
    std::fs::write(
        pending_path,
        serde_json::to_vec(&pending).map_err(|e| format!("serialize pending update: {e}"))?,
    )
    .map_err(|e| format!("write pending update: {e}"))?;
    let _ = std::fs::remove_dir_all(&download_dir);
    Ok(())
}

fn validate_executable(path: &Path) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| format!("open staged executable: {e}"))?;
    let mut magic = [0u8; 4];
    let read = file
        .read(&mut magic)
        .map_err(|e| format!("read staged executable: {e}"))?;
    if read < 2 {
        return Err("staged executable is empty or truncated".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if magic != [0x7f, b'E', b'L', b'F'] {
            return Err("downloaded Linux archive did not contain an ELF executable".to_string());
        }
    }
    #[cfg(target_os = "windows")]
    {
        if &magic[..2] != b"MZ" {
            return Err("downloaded Windows archive did not contain an executable".to_string());
        }
    }
    Ok(())
}

fn parse_octal(field: &[u8]) -> u64 {
    let text = String::from_utf8_lossy(field);
    let text = text.trim_matches(|ch: char| ch == '\0' || ch == ' ');
    u64::from_str_radix(text, 8).unwrap_or(0)
}

fn extract_tar_gz(archive: &Path, executable_name: &str, staged_path: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| format!("open update archive: {e}"))?;
    let decoder = flate2::read::GzDecoder::new(BufReader::new(file));
    let mut reader = BufReader::new(decoder);
    let mut header = [0u8; 512];
    loop {
        reader
            .read_exact(&mut header)
            .map_err(|e| format!("read update archive header: {e}"))?;
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let name_end = header[..100]
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(100);
        let name = String::from_utf8_lossy(&header[..name_end]).to_string();
        let size = parse_octal(&header[124..136]);
        let typeflag = header[156];
        let padded = size.div_ceil(512) * 512;
        let is_regular = typeflag == 0 || typeflag == b'0';
        if is_regular
            && Path::new(&name).file_name().and_then(|part| part.to_str()) == Some(executable_name)
        {
            let mut contents = vec![0u8; size as usize];
            reader
                .read_exact(&mut contents)
                .map_err(|e| format!("read update executable: {e}"))?;
            let remaining = padded.saturating_sub(size) as usize;
            if remaining > 0 {
                let mut skip = vec![0u8; remaining];
                reader
                    .read_exact(&mut skip)
                    .map_err(|e| format!("skip update archive padding: {e}"))?;
            }
            return write_staged(staged_path, &contents);
        }
        let mut skip = vec![0u8; padded as usize];
        reader
            .read_exact(&mut skip)
            .map_err(|e| format!("skip update archive entry: {e}"))?;
    }
    Err(format!("update archive did not contain {executable_name}"))
}

fn extract_zip(archive: &Path, executable_name: &str, staged_path: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| format!("open update archive: {e}"))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| format!("read update zip archive: {e}"))?;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| format!("read update zip entry: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let Ok(entry_name) = entry.name() else {
            continue;
        };
        let Some(name) = Path::new(entry_name.as_ref())
            .file_name()
            .and_then(|part| part.to_str())
        else {
            continue;
        };
        if name == executable_name {
            let mut contents = Vec::new();
            entry
                .read_to_end(&mut contents)
                .map_err(|e| format!("read update executable: {e}"))?;
            return write_staged(staged_path, &contents);
        }
    }
    Err(format!("update archive did not contain {executable_name}"))
}

fn write_staged(path: &Path, contents: &[u8]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| format!("create staged executable: {e}"))?;
    file.write_all(contents)
        .map_err(|e| format!("write staged executable: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(path, permissions)
            .map_err(|e| format!("make staged executable runnable: {e}"))?;
    }
    Ok(())
}

/// Version of a staged update waiting for the next launch, if any.
pub fn staged_version(data_dir: &Path) -> Option<String> {
    let pending_path = data_dir.join("updates").join("pending.json");
    let bytes = std::fs::read(&pending_path).ok()?;
    let pending: PendingUpdate = serde_json::from_slice(&bytes).ok()?;
    let staged = data_dir
        .join("updates")
        .join("staged")
        .join(&pending.executable);
    staged.is_file().then_some(pending.version)
}

/// Swap a staged executable into place and relaunch. Returns `Ok(true)` after
/// the new process has been launched; the caller should exit.
pub fn apply_staged_update_and_relaunch(data_dir: &Path) -> Result<bool, String> {
    let updates_dir = data_dir.join("updates");
    let pending_path = updates_dir.join("pending.json");
    let bytes = match std::fs::read(&pending_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("read pending update: {error}")),
    };
    let pending: PendingUpdate =
        serde_json::from_slice(&bytes).map_err(|e| format!("invalid pending update: {e}"))?;
    let staged = updates_dir.join("staged").join(&pending.executable);
    if !staged.is_file() {
        let _ = std::fs::remove_file(&pending_path);
        return Ok(false);
    }
    if !is_newer_version(&pending.version, CURRENT_VERSION) {
        let _ = std::fs::remove_file(&pending_path);
        let _ = std::fs::remove_file(&staged);
        return Ok(false);
    }
    let current = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "current executable has no directory".to_string())?;
    let file_name = current
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "current executable has no file name".to_string())?;
    let temp = dir.join(format!("{file_name}.update-new"));
    let old = dir.join(format!("{file_name}.old"));
    let _ = std::fs::remove_file(&old);
    std::fs::copy(&staged, &temp).map_err(|e| format!("copy staged executable: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("set executable permission: {e}"))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::fs::rename(&current, &old).map_err(|e| format!("move current executable: {e}"))?;
        if let Err(error) = std::fs::rename(&temp, &current) {
            let _ = std::fs::rename(&old, &current);
            return Err(format!("install update executable: {error}"));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::rename(&temp, &current).map_err(|e| format!("install update executable: {e}"))?;
    }
    let _ = std::fs::remove_file(&pending_path);
    let _ = std::fs::remove_file(&staged);
    let spawned = std::process::Command::new(&current)
        .args(std::env::args_os().skip(1))
        .spawn();
    match spawned {
        Ok(_) => Ok(true),
        Err(error) => Err(format!("update installed, but relaunch failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_dotted_versions() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("v1.0.10", "1.0.9"));
        assert!(is_newer_version("0.1.1", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.0.9", "0.1.0"));
    }

    #[test]
    fn parses_release_asset_and_checksum_from_json() {
        let platform_name = if cfg!(target_os = "windows") {
            format!(
                "torrent-video-player-0.2.0-windows-{}.zip",
                std::env::consts::ARCH
            )
        } else {
            format!(
                "torrent-video-player-0.2.0-linux-{}.tar.gz",
                std::env::consts::ARCH
            )
        };
        let body = format!(
            r#"{{
                "tag_name": "v0.2.0",
                "html_url": "https://example.test/release",
                "body": "notes",
                "assets": [
                    {{"name": "{platform_name}", "browser_download_url": "https://example.test/archive"}},
                    {{"name": "SHA256SUMS", "browser_download_url": "https://example.test/sums"}}
                ]
            }}"#
        );
        let release = parse_latest_release(&body, CURRENT_VERSION)
            .unwrap()
            .expect("newer release");
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.asset_name, platform_name);
        assert_eq!(release.asset_url, "https://example.test/archive");
        assert_eq!(
            release.checksum_url.as_deref(),
            Some("https://example.test/sums")
        );
    }

    #[test]
    fn skips_current_and_older_releases() {
        let body = format!(r#"{{"tag_name": "v{CURRENT_VERSION}", "assets": []}}"#);
        assert!(
            parse_latest_release(&body, CURRENT_VERSION)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn reads_checksum_line() {
        let sums = "ABCdef  torrent-video-player-0.2.0-linux-x86_64.tar.gz\n";
        assert_eq!(
            expected_checksum(sums, "torrent-video-player-0.2.0-linux-x86_64.tar.gz").as_deref(),
            Some("abcdef")
        );
        assert!(expected_checksum(sums, "other.tar.gz").is_none());
    }

    fn fake_executable(contents: &[u8]) -> Vec<u8> {
        if cfg!(target_os = "windows") {
            let mut bytes = b"MZ".to_vec();
            bytes.extend_from_slice(contents);
            bytes
        } else {
            let mut bytes = vec![0x7f, b'E', b'L', b'F'];
            bytes.extend_from_slice(contents);
            bytes
        }
    }

    fn tar_header(name: &str, size: usize) -> [u8; 512] {
        let mut header = [0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        let octal = format!("{:07o}\0", 0o755);
        header[100..108].copy_from_slice(octal.as_bytes());
        let size_text = format!("{:011o}\0", size);
        header[124..136].copy_from_slice(size_text.as_bytes());
        header[156] = b'0';
        let sum: u32 = header.iter().map(|byte| *byte as u32).sum();
        let checksum = format!("{:06o}\0 ", sum);
        header[148..156].copy_from_slice(checksum.as_bytes());
        header
    }

    #[test]
    fn extracts_the_platform_executable_from_tar_gz() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("update.tar.gz");
        let contents = fake_executable(b"hello update");
        let name = format!(
            "torrent-video-player-0.2.0/bin/torrent-video-player{}",
            if cfg!(target_os = "windows") {
                ".exe"
            } else {
                ""
            }
        );
        let mut tar = Vec::new();
        tar.extend_from_slice(&tar_header(&name, contents.len()));
        tar.extend_from_slice(&contents);
        let padding = (512 - contents.len() % 512) % 512;
        tar.extend(std::iter::repeat_n(0u8, padding));
        tar.extend_from_slice(&[0u8; 1024]);
        let file = File::create(&archive).unwrap();
        let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        encoder.write_all(&tar).unwrap();
        encoder.finish().unwrap();
        let staged = tmp.path().join("staged");
        let executable = if cfg!(target_os = "windows") {
            "torrent-video-player.exe"
        } else {
            "torrent-video-player"
        };
        extract_tar_gz(&archive, executable, &staged).unwrap();
        assert_eq!(std::fs::read(&staged).unwrap(), contents);
        validate_executable(&staged).unwrap();
    }

    #[test]
    fn extracts_the_platform_executable_from_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("update.zip");
        let contents = fake_executable(b"zipped update");
        let executable = if cfg!(target_os = "windows") {
            "torrent-video-player.exe"
        } else {
            "torrent-video-player"
        };
        let file = File::create(&archive).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file(format!("torrent-video-player-0.2.0/{executable}"), options)
            .unwrap();
        writer.write_all(&contents).unwrap();
        writer.finish().unwrap();
        let staged = tmp.path().join("staged");
        extract_zip(&archive, executable, &staged).unwrap();
        assert_eq!(std::fs::read(&staged).unwrap(), contents);
        validate_executable(&staged).unwrap();
    }
}
