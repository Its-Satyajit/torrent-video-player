//! Plugin identity, metadata and Nova capability parsing.

/// Category names accepted by Nova (`Category` enum in `nova2.py`).
pub const CATEGORIES: [&str; 9] = [
    "all", "anime", "books", "games", "movies", "music", "pictures", "software", "tv",
];

/// Categories Discover exposes: `all` plus the video-related Nova categories.
/// Non-video categories (books, games, pictures, software) stay valid for
/// plugin metadata but are not searchable from Discover.
pub const DISCOVER_CATEGORIES: [&str; 5] = ["all", "anime", "movies", "tv", "music"];

/// Files that already live in the Nova runtime directory; a plugin may not
/// use their names.
const RESERVED_MODULES: [&str; 6] = [
    "nova2",
    "nova2dl",
    "helpers",
    "novaprinter",
    "socks",
    "__init__",
];

pub fn is_known_category(category: &str) -> bool {
    CATEGORIES.contains(&category)
}

/// Whether Discover offers this Nova category.
pub fn is_discover_category(category: &str) -> bool {
    DISCOVER_CATEGORIES.contains(&category)
}

/// File stem of a plugin as Nova discovers it: a Python identifier, not
/// starting with `_` (Nova skips `_`-prefixed files), and not shadowing a
/// runtime module.
pub fn validate_engine_name(engine: &str) -> Result<(), String> {
    if engine.is_empty() {
        return Err("plugin file name is empty".into());
    }
    if engine.starts_with('_') {
        return Err(format!(
            "plugin file name '{engine}.py' is not allowed: Nova ignores files starting with '_'"
        ));
    }
    let mut chars = engine.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !first_ok || !rest_ok || !engine.is_ascii() {
        return Err(format!(
            "'{engine}' is not a valid Nova plugin name: the file name must be a Python identifier \
             (letters, digits, underscore) because Nova uses it as the module and class name"
        ));
    }
    if RESERVED_MODULES.contains(&engine) {
        return Err(format!(
            "'{engine}' is reserved by the Nova runtime and cannot be used for a plugin"
        ));
    }
    Ok(())
}

/// Header metadata commonly found in qBittorrent plugins (`# VERSION:` and
/// `# Author:` lines).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginHeader {
    pub version: Option<String>,
    pub author: Option<String>,
}

pub fn parse_header(source: &str) -> PluginHeader {
    let mut header = PluginHeader::default();
    // Header keys we care about, plus whether the current comment block is a
    // continuation of one of them (upstream files wrap e.g. `# Author:` over
    // the following indented comment lines).
    let mut current: Option<&'static str> = None;
    let mut authors: Vec<String> = Vec::new();
    for raw in source.lines().take(40) {
        let Some(rest) = raw.strip_prefix('#') else {
            continue;
        };
        let content = rest.strip_prefix(' ').unwrap_or(rest);
        if content.starts_with([' ', '\t']) {
            // Indented continuation of the previous key.
            let value = content.trim();
            if !value.is_empty() && current == Some("author") {
                authors.push(value.to_string());
            }
            continue;
        }
        current = None;
        let Some((key, value)) = content.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_uppercase().as_str() {
            "VERSION" => {
                current = Some("version");
                if !value.is_empty() {
                    header.version = Some(value.to_string());
                }
            }
            "AUTHOR" => {
                current = Some("author");
                if !value.is_empty() {
                    authors.push(value.to_string());
                }
            }
            "CONTRIBUTORS" => current = Some("contributors"),
            _ => current = None,
        }
    }
    if !authors.is_empty() {
        header.author = Some(authors.join(" "));
    }
    header
}

/// One engine entry from `nova2.py --capabilities`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EngineCapability {
    pub engine: String,
    pub name: String,
    pub url: String,
    /// Declared categories without `all` (upstream drops `all` from the XML).
    pub categories: Vec<String>,
}

fn xml_unescape(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Parse the `--capabilities --names` listing (comma separated).
pub fn parse_engine_names(listing: &str) -> Vec<String> {
    listing
        .trim()
        .split(',')
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

fn element_text(line: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = line.find(&open)? + open.len();
    let end = line.rfind(&close)?;
    if end < start {
        return None;
    }
    Some(xml_unescape(&line[start..end]))
}

/// Parse the XML printed by `nova2.py --capabilities`.
///
/// The output is produced by `xml.etree.ElementTree.tostring(..., 'unicode')`
/// after `ET.indent`, so one element per line is the upstream shape; this
/// parser is deliberately tolerant about indentation and unknown elements.
pub fn parse_capabilities(xml: &str) -> Vec<EngineCapability> {
    let mut engines: Vec<EngineCapability> = Vec::new();
    let mut current: Option<EngineCapability> = None;
    for raw_line in xml.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(closing) = line.strip_prefix("</") {
            let tag = closing.trim_end_matches('>').trim();
            if let Some(mut engine) = current.take() {
                if engine.engine == tag {
                    engine.categories.sort();
                    engine.categories.dedup();
                    engines.push(engine);
                } else {
                    current = Some(engine);
                }
            }
            continue;
        }
        if !line.starts_with('<') {
            continue;
        }
        if line.starts_with("<capabilities") {
            continue;
        }
        let is_self_contained = line.ends_with("/>");
        if current.is_none() {
            let tag: String = line
                .trim_start_matches('<')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !tag.is_empty() && tag != "capabilities" {
                current = Some(EngineCapability {
                    engine: tag,
                    ..Default::default()
                });
                if is_self_contained {
                    engines.push(current.take().unwrap());
                }
            }
            continue;
        }
        let engine = current.as_mut().expect("checked above");
        if let Some(name) = element_text(line, "name") {
            engine.name = name;
        } else if let Some(url) = element_text(line, "url") {
            engine.url = url;
        } else if let Some(categories) = element_text(line, "categories") {
            engine.categories = categories
                .split_whitespace()
                .map(|c| c.to_string())
                .filter(|c| c != "all" && is_known_category(c))
                .collect();
        }
    }
    engines
}

/// Whether an engine that declares `categories` should be asked for `category`.
pub fn engine_supports_category(categories: &[String], category: &str) -> bool {
    category == "all" || categories.iter().any(|c| c == category)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_names_follow_nova_rules() {
        assert!(validate_engine_name("demo").is_ok());
        assert!(validate_engine_name("site_97d").is_ok());
        assert!(validate_engine_name("_private").is_err());
        assert!(validate_engine_name("has-dash").is_err());
        assert!(validate_engine_name("has space").is_err());
        assert!(validate_engine_name("9lives").is_err());
        assert!(validate_engine_name("helpers").is_err());
        assert!(validate_engine_name("nova2").is_err());
        assert!(validate_engine_name("").is_err());
    }

    #[test]
    fn header_metadata_is_read_from_comments() {
        let source = "# VERSION: 2.1\n# Author:\n#  Jane Doe <jane@example.org>\n# Contributors:\n#  Someone\nclass demo:\n    pass\n";
        let header = parse_header(source);
        assert_eq!(header.version.as_deref(), Some("2.1"));
        assert_eq!(
            header.author.as_deref(),
            Some("Jane Doe <jane@example.org>")
        );
        assert_eq!(parse_header("class x: pass").version, None);
    }

    #[test]
    fn parses_upstream_capabilities_xml() {
        let xml = "<capabilities>\n  <demo>\n    <name>Demo &amp; Co</name>\n    <url>https://example.org/</url>\n    <categories>movies tv</categories>\n  </demo>\n  <other>\n    <name>Other</name>\n    <url>https://other.example/</url>\n    <categories></categories>\n  </other>\n</capabilities>";
        let engines = parse_capabilities(xml);
        assert_eq!(engines.len(), 2);
        assert_eq!(engines[0].engine, "demo");
        assert_eq!(engines[0].name, "Demo & Co");
        assert_eq!(engines[0].url, "https://example.org/");
        assert_eq!(engines[0].categories, vec!["movies", "tv"]);
        assert_eq!(engines[1].engine, "other");
        assert!(engines[1].categories.is_empty());
    }

    #[test]
    fn name_listing_parses_comma_separated_names() {
        assert_eq!(parse_engine_names("a,b_2,c\n"), vec!["a", "b_2", "c"]);
        assert!(parse_engine_names("\n").is_empty());
    }

    #[test]
    fn category_support_follows_upstream_rule() {
        let cats = vec!["movies".to_string(), "tv".to_string()];
        assert!(engine_supports_category(&cats, "all"));
        assert!(engine_supports_category(&cats, "movies"));
        assert!(!engine_supports_category(&cats, "music"));
        assert!(!engine_supports_category(&[], "movies"));
    }
}
