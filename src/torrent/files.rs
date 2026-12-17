use crate::core::errors::{AppError, Result};
use crate::core::state::TorrentFileEntry;
use crate::torrent::metadata::{MAX_PATH_LEN, MAX_TORRENT_FILES};
use std::path::{Component, Path, PathBuf};

const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "ts", "m2ts", "flv", "ogv", "mpg", "mpeg",
    "wmv", "3gp",
];

pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Validate a torrent-provided relative path. Rejects absolute paths, parent
/// traversal, prefixes, NULs, and excessively long paths.
pub fn validate_relative_path(path: &Path) -> Result<()> {
    let s = path.to_string_lossy();
    if s.is_empty() {
        return Err(AppError::InvalidInput("torrent contains an empty path".into()));
    }
    if s.len() > MAX_PATH_LEN {
        return Err(AppError::InvalidInput(format!(
            "torrent path is too long ({} bytes): {}",
            s.len(),
            &s[..s.len().min(80)]
        )));
    }
    if s.chars().any(|c| c.is_control()) {
        return Err(AppError::InvalidInput(
            "torrent path contains control characters".into(),
        ));
    }
    if s.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')) {
        return Err(AppError::InvalidInput(format!(
            "torrent path contains characters invalid on common filesystems: {}",
            path.display()
        )));
    }
    if path.is_absolute() {
        return Err(AppError::InvalidInput(format!(
            "torrent path must be relative: {}",
            path.display()
        )));
    }
    if s.split(['/', '\\']).any(|segment| segment.is_empty() || segment == "." || segment == "..") {
        return Err(AppError::InvalidInput(format!(
            "invalid path component in torrent path: {}",
            path.display()
        )));
    }
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let part_s = part.to_string_lossy();
                if part_s.is_empty() || part_s == "." || part_s == ".." {
                    return Err(AppError::InvalidInput(format!(
                        "invalid path component in torrent path: {}",
                        path.display()
                    )));
                }
                if part_s.contains('/') || part_s.contains('\\') {
                    return Err(AppError::InvalidInput(format!(
                        "invalid path separator in torrent path: {}",
                        path.display()
                    )));
                }
                if part_s.ends_with(' ') || part_s.ends_with('.') {
                    return Err(AppError::InvalidInput(format!(
                        "torrent path component ends with space or dot: {}",
                        path.display()
                    )));
                }
                if is_reserved_device_name(&part_s) {
                    return Err(AppError::InvalidInput(format!(
                        "torrent path uses a reserved device name: {}",
                        path.display()
                    )));
                }
            }
            Component::RootDir | Component::Prefix(_) | Component::ParentDir | Component::CurDir => {
                return Err(AppError::InvalidInput(format!(
                    "torrent path escapes download directory: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

fn is_reserved_device_name(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or(part)
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

/// Join a torrent-provided relative path under `base` after validation, and
/// reject existing symlinks along the path.
pub fn safe_join(base: &Path, relative: &Path) -> Result<PathBuf> {
    validate_relative_path(relative)?;
    let mut current = base.to_path_buf();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(AppError::InvalidInput(format!(
                "torrent path escapes download directory: {}",
                relative.display()
            )));
        };
        current.push(part);
        if let Ok(meta) = std::fs::symlink_metadata(&current) {
            if meta.file_type().is_symlink() {
                return Err(AppError::InvalidInput(format!(
                    "refusing to write through symlink: {}",
                    current.display()
                )));
            }
        }
    }
    Ok(current)
}

/// Validate paths for a whole torrent and reject duplicate / excessive file lists.
pub fn validate_torrent_file_list(paths: &[PathBuf]) -> Result<()> {
    if paths.len() > MAX_TORRENT_FILES {
        return Err(AppError::InvalidInput(format!(
            "torrent has too many files ({}, max {MAX_TORRENT_FILES})",
            paths.len()
        )));
    }
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        validate_relative_path(path)?;
        let normalized = path.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(normalized) {
            return Err(AppError::InvalidInput(format!(
                "torrent contains duplicate path: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

pub fn build_file_entries(files: &[(PathBuf, u64)]) -> Result<Vec<TorrentFileEntry>> {
    let paths: Vec<PathBuf> = files.iter().map(|(p, _)| p.clone()).collect();
    validate_torrent_file_list(&paths)?;
    Ok(files
        .iter()
        .enumerate()
        .map(|(index, (path, len))| TorrentFileEntry {
            file_index: index,
            relative_path: path.to_string_lossy().replace('\\', "/"),
            size: *len,
            selected: false,
            is_video: is_video_file(path),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_video_extensions_case_insensitively() {
        assert!(is_video_file(Path::new("movie.MP4")));
        assert!(is_video_file(Path::new("dir/episode.mkv")));
        assert!(!is_video_file(Path::new("readme.txt")));
        assert!(!is_video_file(Path::new("noext")));
    }

    #[test]
    fn rejects_path_traversal() {
        assert!(validate_relative_path(Path::new("../escape.mp4")).is_err());
        assert!(validate_relative_path(Path::new("a/../../escape.mp4")).is_err());
        assert!(validate_relative_path(Path::new("/etc/passwd")).is_err());
        assert!(validate_relative_path(Path::new("a/./b.mp4")).is_err());
        assert!(validate_relative_path(Path::new("")).is_err());
        assert!(validate_relative_path(Path::new("ok/dir/video.mp4")).is_ok());
    }

    #[test]
    fn safe_join_blocks_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, dir.path().join("link")).unwrap();
        let err = safe_join(dir.path(), Path::new("link/evil.mp4")).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
        assert_eq!(
            safe_join(dir.path(), Path::new("safe/video.mp4")).unwrap(),
            dir.path().join("safe/video.mp4")
        );
    }

    #[test]
    fn builds_hierarchy_entries() {
        let files = vec![
            (PathBuf::from("Show/Season1/ep1.mkv"), 100),
            (PathBuf::from("Show/info.txt"), 10),
        ];
        let entries = build_file_entries(&files).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_video);
        assert_eq!(entries[0].relative_path, "Show/Season1/ep1.mkv");
        assert!(!entries[1].is_video);
    }

    #[test]
    fn rejects_invalid_and_reserved_filenames() {
        assert!(validate_relative_path(Path::new("bad\u{7}name.mp4")).is_err());
        assert!(validate_relative_path(Path::new("CON")).is_err());
        assert!(validate_relative_path(Path::new("dir/NUL.txt")).is_err());
        assert!(validate_relative_path(Path::new("COM1.mp4")).is_err());
        assert!(validate_relative_path(Path::new("episode.mp4.")).is_err());
        assert!(validate_relative_path(Path::new("episode.mp4 ")).is_err());
        assert!(validate_relative_path(Path::new("a:b.mp4")).is_err());
        assert!(validate_relative_path(Path::new("console.mp4")).is_ok());
        assert!(validate_relative_path(Path::new("COM10.mp4")).is_ok());
    }

    #[test]
    fn rejects_duplicate_paths() {
        let files = vec![
            (PathBuf::from("a.mp4"), 1),
            (PathBuf::from("A.MP4"), 2),
        ];
        assert!(build_file_entries(&files).is_err());
    }
}
