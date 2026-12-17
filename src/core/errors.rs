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

fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn redact_url(token: &str) -> String {
    if let Ok(mut url) = url::Url::parse(token) {
        let _ = url.set_username("");
        let _ = url.set_password(None);
        url.set_query(None);
        url.set_fragment(None);
        return url.to_string();
    }
    let no_query = token.split(['?', '#']).next().unwrap_or(token);
    if let Some((scheme, rest)) = no_query.split_once("://") {
        let host = rest.rsplit_once('@').map(|(_, h)| h).unwrap_or(rest);
        format!("{scheme}://{host}")
    } else {
        no_query.to_string()
    }
}

/// Remove secrets from messages that may be shown in the UI or written to logs.
///
/// Magnet URIs are replaced with `magnet:<redacted>` (they can carry tracker
/// passkeys) and HTTP(S) URLs lose userinfo, query and fragment (tokens).
pub fn redact_sensitive(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let rest = &input[i..];
        let (kind_magnet, prefix_len) = if starts_with_ignore_ascii_case(rest, "magnet:") {
            (true, 7)
        } else if starts_with_ignore_ascii_case(rest, "https://") {
            (false, 8)
        } else if starts_with_ignore_ascii_case(rest, "http://") {
            (false, 7)
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };

        let start = i;
        let mut end = input.len();
        for (off, ch) in input[start + prefix_len..].char_indices() {
            if ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>' | ')' | '}' | ']') {
                end = start + prefix_len + off;
                break;
            }
        }
        let token = &input[start..end];
        let trimmed = token.trim_end_matches(['.', ',', ';', ':']);
        let trailing = &token[trimmed.len()..];
        if kind_magnet {
            out.push_str("magnet:<redacted>");
        } else {
            out.push_str(&redact_url(trimmed));
        }
        out.push_str(trailing);
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_magnet_and_url_secrets() {
        let msg = "failed to add magnet:?xt=urn:btih:abc123&tr=https://tracker.example/announce?passkey=secret please retry";
        let redacted = redact_sensitive(msg);
        assert!(!redacted.contains("passkey"));
        assert!(redacted.contains("magnet:<redacted>"));
        assert!(redacted.contains("please retry"));

        let url_msg = "failed fetching https://user:pass@example.com/a.torrent?token=secret";
        let redacted = redact_sensitive(url_msg);
        assert!(!redacted.contains("user"));
        assert!(!redacted.contains("pass"));
        assert!(!redacted.contains("token"));
        assert!(redacted.contains("https://example.com/a.torrent"));
    }

    #[test]
    fn leaves_plain_text_untouched() {
        assert_eq!(
            redact_sensitive("plain error: disk full"),
            "plain error: disk full"
        );
    }
}
