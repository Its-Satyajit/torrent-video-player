//! Streaming availability capability (TMDB Watch Providers, data by
//! JustWatch). Separate from metadata lookup providers: this module only
//! produces legal availability links for display, never playable sources.
//!
//! TMDB requires attributing the data source as JustWatch and linking to the
//! TMDB-provided watch page URL. See `docs/INTEGRATIONS.md`.

use crate::media::external::{ExternalKind, ProviderFailure};
use crate::media::providers::CACHE_SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Cache lifetime for a title's watch-provider response (region-independent).
pub const AVAILABILITY_TTL_SECS: i64 = 24 * 60 * 60;

/// Region used when the user has not changed the setting.
pub const DEFAULT_REGION: &str = "US";

pub const ATTRIBUTION: &str = "Streaming availability data provided by JustWatch via TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.";

pub const TMDB_ATTRIBUTION: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferType {
    Stream,
    Free,
    Ads,
    Rent,
    Buy,
}

impl OfferType {
    pub fn label(self) -> &'static str {
        match self {
            OfferType::Stream => "Stream",
            OfferType::Free => "Free",
            OfferType::Ads => "With ads",
            OfferType::Rent => "Rent",
            OfferType::Buy => "Buy",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailabilityOffer {
    pub provider_name: String,
    pub offer_type: OfferType,
    pub logo_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailabilityInfo {
    pub region: String,
    /// TMDB watch-page link supplied with the response (the API does not
    /// return full deep links).
    pub link: Option<String>,
    pub offers: Vec<AvailabilityOffer>,
}

/// Validate and normalise a two-letter region/country code.
pub fn normalize_region(input: &str) -> Option<String> {
    let region = input.trim().to_ascii_uppercase();
    (region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic())).then_some(region)
}

pub fn watch_providers_path(kind: ExternalKind, tmdb_id: &str) -> Result<String, ProviderFailure> {
    let id = tmdb_id.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(ProviderFailure::malformed("invalid TMDB id"));
    }
    let media = match kind {
        ExternalKind::Movie => "movie",
        ExternalKind::Tv => "tv",
    };
    Ok(format!("{media}/{id}/watch/providers"))
}

pub fn cache_key(kind: ExternalKind, tmdb_id: &str) -> String {
    let media = match kind {
        ExternalKind::Movie => "movie",
        ExternalKind::Tv => "tv",
    };
    format!(
        "{CACHE_SCHEMA_VERSION}:tmdb:watch:{media}:{}",
        tmdb_id.trim()
    )
}

fn http_url(value: Option<&Value>) -> Option<String> {
    value
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_string)
}

fn logo_url(image_base: &str, path: Option<&str>) -> Option<String> {
    let path = path?.trim();
    if path.is_empty() {
        return None;
    }
    Some(format!(
        "{}/{}",
        image_base.trim_end_matches('/'),
        path.trim_start_matches('/')
    ))
}

/// Parse a TMDB `/watch/providers` response for one region. Returns
/// `Ok(None)` when the provider has no entry for that region (a valid
/// negative result that may be cached).
pub fn parse_watch_providers(
    body: &str,
    region: &str,
    image_base: &str,
) -> Result<Option<AvailabilityInfo>, ProviderFailure> {
    let Some(region) = normalize_region(region) else {
        return Err(ProviderFailure::malformed("invalid region code"));
    };
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))?;
    let results = value
        .get("results")
        .and_then(|v| v.as_object())
        .ok_or_else(|| {
            ProviderFailure::malformed("the provider response had an unexpected shape")
        })?;
    let Some(entry) = results.get(&region).and_then(|v| v.as_object()) else {
        return Ok(None);
    };
    let link = http_url(entry.get("link"));
    let mut offers: Vec<AvailabilityOffer> = Vec::new();
    for (key, offer_type) in [
        ("flatrate", OfferType::Stream),
        ("free", OfferType::Free),
        ("ads", OfferType::Ads),
        ("rent", OfferType::Rent),
        ("buy", OfferType::Buy),
    ] {
        let Some(providers) = entry.get(key).and_then(|v| v.as_array()) else {
            continue;
        };
        for provider in providers {
            let Some(name) = provider
                .get("provider_name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            if offers
                .iter()
                .any(|offer| offer.provider_name == name && offer.offer_type == offer_type)
            {
                continue;
            }
            offers.push(AvailabilityOffer {
                provider_name: name.to_string(),
                offer_type,
                logo_url: logo_url(
                    image_base,
                    provider.get("logo_path").and_then(|v| v.as_str()),
                ),
            });
        }
    }
    Ok(Some(AvailabilityInfo {
        region,
        link,
        offers,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_offers_for_the_requested_region_only() {
        let body = r#"{
            "id": 550,
            "results": {
                "US": {
                    "link": "https://www.themoviedb.org/movie/550/watch?locale=US",
                    "flatrate": [{"provider_name": "Netflix", "logo_path": "/n.jpg", "provider_id": 8}],
                    "rent": [
                        {"provider_name": "Apple TV", "logo_path": "/a.jpg"},
                        {"provider_name": "Netflix", "logo_path": "/n.jpg"}
                    ],
                    "buy": [{"provider_name": "Google Play", "logo_path": "/g.jpg"}]
                },
                "DE": {
                    "flatrate": [{"provider_name": "Prime Video"}]
                }
            }
        }"#;
        let info = parse_watch_providers(body, "us", "https://img.example/w342")
            .unwrap()
            .expect("US entry");
        assert_eq!(info.region, "US");
        assert_eq!(
            info.link.as_deref(),
            Some("https://www.themoviedb.org/movie/550/watch?locale=US")
        );
        assert_eq!(info.offers.len(), 4);
        assert_eq!(info.offers[0].provider_name, "Netflix");
        assert_eq!(info.offers[0].offer_type, OfferType::Stream);
        assert_eq!(
            info.offers[0].logo_url.as_deref(),
            Some("https://img.example/w342/n.jpg")
        );
        // Region without data is a valid negative result.
        assert!(
            parse_watch_providers(body, "FR", "https://img.example")
                .unwrap()
                .is_none()
        );
        // Malformed responses are distinct failures.
        assert_eq!(
            parse_watch_providers("not json", "US", "x")
                .unwrap_err()
                .kind,
            crate::media::external::ProviderFailureKind::MalformedResponse
        );
    }

    #[test]
    fn region_and_path_normalisation() {
        assert_eq!(normalize_region(" us ").as_deref(), Some("US"));
        assert_eq!(normalize_region("USA"), None);
        assert_eq!(normalize_region("12"), None);
        assert_eq!(
            watch_providers_path(ExternalKind::Movie, "550").unwrap(),
            "movie/550/watch/providers"
        );
        assert_eq!(
            watch_providers_path(ExternalKind::Tv, "1396").unwrap(),
            "tv/1396/watch/providers"
        );
        assert!(watch_providers_path(ExternalKind::Movie, "550?x=1").is_err());
        assert_eq!(cache_key(ExternalKind::Tv, "1396"), "v1:tmdb:watch:tv:1396");
    }
}
