use std::fmt;

/// Application-level error type.
///
/// Kept string-based on purpose: errors cross backend/UI boundaries and are
/// displayed to users, while the underlying libraries return `anyhow::Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    InvalidInput(String),
    Torrent(String),
    TorrentNotFound(String),
    Player(String),
    Persistence(String),
    Io(String),
    Unsupported(String),
    Cancelled,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::InvalidInput(m) => write!(f, "Invalid input: {m}"),
            AppError::Torrent(m) => write!(f, "Torrent error: {m}"),
            AppError::TorrentNotFound(m) => write!(f, "Torrent not found: {m}"),
            AppError::Player(m) => write!(f, "Player error: {m}"),
            AppError::Persistence(m) => write!(f, "Storage error: {m}"),
            AppError::Io(m) => write!(f, "I/O error: {m}"),
            AppError::Unsupported(m) => write!(f, "Unsupported: {m}"),
            AppError::Cancelled => write!(f, "Cancelled"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<anyhow::Error> for AppError {
    fn from(value: anyhow::Error) -> Self {
        AppError::Torrent(format!("{value:#}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        AppError::Io(value.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(value: rusqlite::Error) -> Self {
        AppError::Persistence(value.to_string())
    }
}
