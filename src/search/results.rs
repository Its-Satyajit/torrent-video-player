//! Parsing of Nova search result records.
//!
//! Upstream `novaprinter.prettyPrinter()` writes one line per result:
//!
//! ```text
//! link|name|size|seeds|leech|engine_url|desc_link|pub_date
//! ```
//!
//! `name` is percent-encoded; `desc_link` may be empty; `pub_date` is `-1` or
//! absent when unknown; `size`, `seeds` and `leech` may be `-1`. Unknown
//! numeric values are reported as `-1` so the UI can show "-".

use std::collections::HashMap;

/// One search result row, attributed to the engine that produced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub link: String,
    pub name: String,
    pub size_bytes: i64,
    pub seeds: i64,
    pub leech: i64,
    pub engine_url: String,
    pub desc_link: Option<String>,
    /// Unix timestamp in seconds; `None` when the plugin sent `-1` or nonsense.
    pub pub_date: Option<i64>,
    /// Engine module name (the plugin file stem).
    pub engine: String,
    /// Engine display name from the plugin's `name` attribute.
    pub engine_name: String,
    /// Other providers that returned the same torrent (deduplication keeps
    /// their links instead of silently dropping them).
    pub extra_sources: Vec<DuplicateSource>,
}

/// An alternative provider/link for a deduplicated result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateSource {
    pub engine: String,
    pub engine_name: String,
    pub link: String,
    pub seeds: i64,
    pub leech: i64,
}

impl SearchResult {
    /// The torrent infohash when the link is a magnet with an `xt` hash.
    pub fn infohash(&self) -> Option<String> {
        crate::media::infohash_from_magnet(&self.link)
    }

    /// Reliable deduplication key: the infohash for magnets, otherwise the
    /// normalized link. Titles are never used.
    pub fn dedupe_key(&self) -> String {
        if let Some(hash) = self.infohash() {
            return format!("btih:{hash}");
        }
        format!("link:{}", self.link.trim())
    }

    /// AiO-Free and similar Nova plugins emit notice/help rows using the
    /// reserved all-zero BTIH magnet carrier. Those are not torrents and must
    /// never be queued for metadata inspection or shown as video results.
    pub fn is_plugin_notice(&self) -> bool {
        self.infohash()
            .is_some_and(|hash| hash.bytes().all(|byte| byte == b'0'))
    }

    /// Every provider that returned this torrent (primary first).
    pub fn sources(&self) -> Vec<DuplicateSource> {
        let mut sources = vec![DuplicateSource {
            engine: self.engine.clone(),
            engine_name: self.engine_name.clone(),
            link: self.link.clone(),
            seeds: self.seeds,
            leech: self.leech,
        }];
        sources.extend(self.extra_sources.iter().cloned());
        sources
    }
}

/// True when `link` is a magnet URI that the torrent engine can take directly.
pub fn is_magnet(link: &str) -> bool {
    link.len() >= 8 && link[..8].eq_ignore_ascii_case("magnet:?")
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decode `urllib.parse.quote()` output (UTF-8 percent-encoded, `+` is literal).
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex_val(bytes[index + 1]), hex_val(bytes[index + 2]))
        {
            out.push((high << 4) | low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse a Nova numeric field: missing, empty, non-finite or malformed values
/// become `-1` (the protocol's "unknown" marker).
fn parse_count(field: &str) -> i64 {
    let trimmed = field.trim();
    if trimmed.is_empty() {
        return -1;
    }
    if let Ok(value) = trimmed.parse::<i64>() {
        return value;
    }
    match trimmed.parse::<f64>() {
        Ok(value) if value.is_finite() => value.round() as i64,
        _ => -1,
    }
}

/// Parse a publication timestamp: only positive values are real dates.
fn parse_timestamp(field: &str) -> Option<i64> {
    let value = parse_count(field);
    if value > 0 { Some(value) } else { None }
}

/// Parse one `prettyPrinter` line. Returns `None` for malformed records
/// (wrong field count, empty link) so callers can count and skip them.
pub fn parse_result_line(line: &str, engine: &str, engine_name: &str) -> Option<SearchResult> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() {
        return None;
    }
    let parts: Vec<&str> = line.split('|').collect();
    if parts.len() != 8 {
        return None;
    }
    let link = parts[0].trim();
    if link.is_empty() {
        return None;
    }
    let desc_link = parts[6].trim();
    Some(SearchResult {
        link: link.to_string(),
        name: percent_decode(parts[1]),
        size_bytes: parse_count(parts[2]),
        seeds: parse_count(parts[3]),
        leech: parse_count(parts[4]),
        engine_url: parts[5].trim().to_string(),
        desc_link: if desc_link.is_empty() {
            None
        } else {
            Some(desc_link.to_string())
        },
        pub_date: parse_timestamp(parts[7]),
        engine: engine.to_string(),
        engine_name: engine_name.to_string(),
        extra_sources: Vec::new(),
    })
}

/// Parse every well-formed line from an engine's stdout, counting malformed
/// records separately.
pub fn parse_results(stdout: &str, engine: &str, engine_name: &str) -> (Vec<SearchResult>, usize) {
    let mut results = Vec::new();
    let mut malformed = 0;
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match parse_result_line(line, engine, engine_name) {
            Some(result) if result.is_plugin_notice() => {}
            Some(result) => results.push(result),
            None => malformed += 1,
        }
    }
    (results, malformed)
}

/// Remove duplicate torrents (same magnet infohash or same normalized link),
/// keeping the first occurrence position and the entry with the most seeds.
/// Alternative providers are preserved in `extra_sources`; a magnet link is
/// preferred as the primary handoff link when both a magnet and a torrent
/// URL are present, because the engine can take it directly.
pub fn dedupe_results(results: Vec<SearchResult>) -> Vec<SearchResult> {
    let mut order: Vec<SearchResult> = Vec::new();
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    for result in results {
        let key = result.dedupe_key();
        match index_by_key.get(&key) {
            Some(&index) => {
                let existing = &mut order[index];
                if result.seeds > existing.seeds {
                    let mut winner = result;
                    let previous = existing.clone();
                    let previous_is_magnet = is_magnet(&previous.link);
                    winner.extra_sources.push(DuplicateSource {
                        engine: previous.engine.clone(),
                        engine_name: previous.engine_name.clone(),
                        link: previous.link.clone(),
                        seeds: previous.seeds,
                        leech: previous.leech,
                    });
                    for extra in previous.extra_sources.clone() {
                        if !winner.extra_sources.iter().any(|e| e.link == extra.link) {
                            winner.extra_sources.push(extra);
                        }
                    }
                    if !is_magnet(&winner.link) && previous_is_magnet {
                        // Keep the magnet as the usable primary link.
                        winner.link = previous.link;
                        winner.engine = previous.engine;
                        winner.engine_name = previous.engine_name;
                    }
                    *existing = winner;
                } else {
                    let candidate = DuplicateSource {
                        engine: result.engine,
                        engine_name: result.engine_name,
                        link: result.link,
                        seeds: result.seeds,
                        leech: result.leech,
                    };
                    if !existing
                        .extra_sources
                        .iter()
                        .any(|e| e.link == candidate.link)
                        && existing.engine != candidate.engine
                    {
                        existing.extra_sources.push(candidate);
                    }
                }
            }
            None => {
                index_by_key.insert(key, order.len());
                order.push(result);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_record() {
        let line = "magnet:?xt=urn:btih:abc|Demo%20Movie%201080p|1610612736|12|3|https://example.org/|https://example.org/p/1|1700000000";
        let result = parse_result_line(line, "demo", "Demo Engine").unwrap();
        assert_eq!(result.name, "Demo Movie 1080p");
        assert_eq!(result.size_bytes, 1610612736);
        assert_eq!(result.seeds, 12);
        assert_eq!(result.leech, 3);
        assert_eq!(result.engine_url, "https://example.org/");
        assert_eq!(result.desc_link.as_deref(), Some("https://example.org/p/1"));
        assert_eq!(result.pub_date, Some(1_700_000_000));
        assert_eq!(result.engine, "demo");
        assert_eq!(result.engine_name, "Demo Engine");
        assert!(is_magnet(&result.link));
    }

    #[test]
    fn missing_optional_fields_become_none_or_unknown() {
        let line = "https://example.org/dl/2.torrent|Title|-1|-1|-1|https://example.org/||-1";
        let result = parse_result_line(line, "demo", "Demo").unwrap();
        assert_eq!(result.size_bytes, -1);
        assert_eq!(result.seeds, -1);
        assert_eq!(result.leech, -1);
        assert_eq!(result.desc_link, None);
        assert_eq!(result.pub_date, None);
        assert!(!is_magnet(&result.link));
    }

    #[test]
    fn decodes_unicode_and_pipes_in_names() {
        let line =
            "magnet:?xt=urn:btih:1|Un%C3%AFcode%20T%C3%ADtle%20%E2%9C%93%20%7C%20pipe|-1|1|1|u||0";
        let result = parse_result_line(line, "demo", "Demo").unwrap();
        assert_eq!(result.name, "Unïcode Títle ✓ | pipe");
        assert_eq!(result.pub_date, None, "zero timestamp is not a date");
    }

    #[test]
    fn malformed_records_are_skipped_and_counted() {
        let stdout = "not a record\n\
            a|b|c\n\
            |empty%20link|-1|-1|-1|u||-1\n\
            magnet:?xt=urn:btih:2|Good|-1|-1|-1|u||-1\n\
            too|many|fields|here|for|one|record|x|y\n";
        let (results, malformed) = parse_results(stdout, "demo", "Demo");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Good");
        assert_eq!(malformed, 4);
    }

    #[test]
    fn invalid_numbers_and_timestamps_degrade_gracefully() {
        let line = "magnet:?xt=urn:btih:3|Title|1.5 GB|lots|nan|u||not-a-date";
        let result = parse_result_line(line, "demo", "Demo").unwrap();
        assert_eq!(result.size_bytes, -1);
        assert_eq!(result.seeds, -1);
        assert_eq!(result.leech, -1);
        assert_eq!(result.pub_date, None);
        let floats = "magnet:?xt=urn:btih:4|T|2048.0|7.0|2|u||1700000000.0";
        let result = parse_result_line(floats, "demo", "Demo").unwrap();
        assert_eq!(result.size_bytes, 2048);
        assert_eq!(result.seeds, 7);
        assert_eq!(result.pub_date, Some(1_700_000_000));
    }

    #[test]
    fn duplicate_links_collapse_to_the_entry_with_most_seeds() {
        let mut a = parse_result_line("magnet:?xt=urn:btih:5|A|-1|1|1|u||-1", "e1", "E1").unwrap();
        let a_later =
            parse_result_line("magnet:?xt=urn:btih:5|A|-1|40|1|u||-1", "e2", "E2").unwrap();
        let b = parse_result_line("magnet:?xt=urn:btih:6|B|-1|2|1|u||-1", "e1", "E1").unwrap();
        a.engine = "e1".into();
        let deduped = dedupe_results(vec![a, b.clone(), a_later]);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].seeds, 40);
        assert_eq!(deduped[0].engine, "e2");
        assert_eq!(deduped[1].link, b.link);
        // The earlier provider is kept as an alternative source.
        assert_eq!(deduped[0].extra_sources.len(), 1);
        assert_eq!(deduped[0].extra_sources[0].engine, "e1");
    }

    #[test]
    fn dedupes_by_magnet_infohash_across_providers() {
        let hex = "abcdef0123456789abcdef0123456789abcdef01";
        let first = parse_result_line(
            &format!("magnet:?xt=urn:btih:{hex}&dn=A|Movie|-1|5|1|u||-1"),
            "e1",
            "E1",
        )
        .unwrap();
        // Same infohash, different (uppercase) spelling and provider.
        let second = parse_result_line(
            &format!(
                "magnet:?xt=urn:btih:{}&dn=B|Movie|-1|90|2|u||-1",
                hex.to_uppercase()
            ),
            "e2",
            "E2",
        )
        .unwrap();
        // Same title, different torrent: must not be merged.
        let unrelated = parse_result_line(
            "magnet:?xt=urn:btih:1111111111111111111111111111111111111111|Movie|-1|2|1|u||-1",
            "e3",
            "E3",
        )
        .unwrap();
        let deduped = dedupe_results(vec![first, second, unrelated]);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].seeds, 90);
        assert_eq!(deduped[0].extra_sources.len(), 1);
        assert_eq!(deduped[0].extra_sources[0].engine, "e1");
        assert_eq!(deduped[1].seeds, 2);
    }

    #[test]
    fn percent_decode_handles_bad_sequences() {
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("a%20b%2Fc"), "a b/c");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
    }

    #[test]
    fn skips_plugin_notice_rows() {
        let zero = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
        let real = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        let stdout = format!(
            "{zero}|%21%20Notice|0|0|0|!%20Info|https://example/|9999999999\n{real}|Video|1%20GB|5|1|https://example/|https://example/p|1700000000\n"
        );
        let (results, malformed) = parse_results(&stdout, "aio_free", "AiO-Free");
        assert_eq!(malformed, 0);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Video");
        assert!(!results[0].is_plugin_notice());
    }
}
