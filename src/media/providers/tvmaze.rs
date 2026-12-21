//! TVmaze metadata provider (public API, no key): show search and episode
//! metadata. Rate limit: 20 calls / 10 s per IP (throttled in the shared
//! engine). Free API data is CC BY-SA 4.0 (attribution required).

use super::{
    CACHE_SCHEMA_VERSION, DETAILS_TTL_SECS, FetchRequest, ProviderId, ProviderService,
    SEARCH_TTL_SECS,
};
use crate::media::external::{
    AlternateTitle, ExternalKind, ExternalMatch, ExternalQuery, ProviderFailure,
    evaluate_candidate, normalized_title, plain_text_from_html, season_number_hint,
};
use serde_json::Value;

/// Search TVmaze `/search/shows?q=...` and return candidates (never fails on
/// an empty valid list; malformed JSON is a distinct failure).
pub fn parse_search(
    body: &str,
    query: &ExternalQuery,
) -> Result<Vec<ExternalMatch>, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))?;
    let entries = value.as_array().ok_or_else(|| {
        ProviderFailure::malformed("the provider response had an unexpected shape")
    })?;
    let mut out = Vec::new();
    for entry in entries {
        let show = entry.get("show").unwrap_or(entry);
        let Some(id) = show
            .get("id")
            .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
        else {
            continue;
        };
        let Some(name) = show
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let year = show
            .get("premiered")
            .and_then(|v| v.as_str())
            .and_then(|value| value.get(0..4))
            .and_then(|year| year.parse::<u16>().ok());
        let mut matched = ExternalMatch::new(
            "tvmaze",
            id.to_string(),
            name.to_string(),
            year,
            ExternalKind::Tv,
            query.category,
        );
        matched.alternate_titles = vec![AlternateTitle::new("name", name)];
        matched.genres = show
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|genres| {
                genres
                    .iter()
                    .filter_map(|g| g.as_str())
                    .map(str::trim)
                    .filter(|g| !g.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        matched.overview = show
            .get("summary")
            .and_then(|v| v.as_str())
            .and_then(plain_text_from_html);
        matched.poster_url = show
            .get("image")
            .and_then(|image| {
                image
                    .get("medium")
                    .and_then(|v| v.as_str())
                    .or_else(|| image.get("original").and_then(|v| v.as_str()))
            })
            .map(str::trim)
            .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
            .map(str::to_string);
        if let Some(imdb) = show
            .get("externals")
            .and_then(|ext| ext.get("imdb"))
            .and_then(|v| v.as_str())
            .filter(|id| !id.is_empty())
        {
            matched
                .external_ids
                .insert("imdb".to_string(), imdb.to_string());
        }
        matched.season_hint = season_number_hint(name);
        out.push(matched);
    }
    Ok(out)
}

/// Parse `/shows/{id}/episodes` and return the matching episode's title and
/// thumbnail. When the local query has no season (absolute anime numbering),
/// the episode number must be unambiguous across seasons.
pub fn parse_episode(
    body: &str,
    season: Option<u32>,
    episode: u32,
) -> Result<Option<crate::media::external::EpisodeInfo>, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))?;
    let entries = value.as_array().ok_or_else(|| {
        ProviderFailure::malformed("the provider response had an unexpected shape")
    })?;
    let matches: Vec<&Value> = entries
        .iter()
        .filter(|entry| {
            let number_matches =
                entry.get("number").and_then(|v| v.as_u64()) == Some(episode as u64);
            let season_matches = match season {
                Some(season) => entry.get("season").and_then(|v| v.as_u64()) == Some(season as u64),
                None => true,
            };
            number_matches && season_matches
        })
        .collect();
    let entry = match (season, matches.as_slice()) {
        (Some(_), [entry]) => *entry,
        (None, [entry]) => *entry,
        _ => return Ok(None),
    };
    let title = entry
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    let thumbnail_url = entry
        .get("image")
        .and_then(|image| {
            image
                .get("medium")
                .and_then(|v| v.as_str())
                .or_else(|| image.get("original").and_then(|v| v.as_str()))
        })
        .map(str::trim)
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_string);
    Ok(Some(crate::media::external::EpisodeInfo {
        title,
        thumbnail_url,
    }))
}

pub(super) async fn lookup(
    service: &ProviderService,
    base: &str,
    query: &ExternalQuery,
) -> Result<Option<ExternalMatch>, ProviderFailure> {
    let title_key = normalized_title(&query.title);
    let cache_key = format!("{CACHE_SCHEMA_VERSION}:tvmaze:search:{title_key}");
    let params = [("q", query.title.as_str())];
    let url = super::build_url(base, "search/shows", &params);
    let fetched = service
        .fetched(ProviderId::Tvmaze, FetchRequest::Get(&url), &cache_key)
        .await?;
    let mut candidates = parse_search(&fetched.body, query)?;
    if !fetched.from_cache {
        service.cache_store(
            ProviderId::Tvmaze,
            &cache_key,
            &fetched.body,
            SEARCH_TTL_SECS,
        );
    }
    let mut best: Option<ExternalMatch> = None;
    for mut candidate in candidates.drain(..) {
        if evaluate_candidate(query, &mut candidate)
            && best
                .as_ref()
                .is_none_or(|current| candidate.confidence > current.confidence)
        {
            best = Some(candidate);
        }
    }
    let Some(mut matched) = best else {
        return Ok(None);
    };
    if matched.kind == ExternalKind::Tv
        && let Some(episode) = query.episode
    {
        let episodes_key = format!(
            "{CACHE_SCHEMA_VERSION}:tvmaze:episodes:{}",
            matched.external_id
        );
        let episodes_url = super::build_url(
            base,
            &format!("shows/{}/episodes", matched.external_id),
            &[],
        );
        match service
            .fetched(
                ProviderId::Tvmaze,
                FetchRequest::Get(&episodes_url),
                &episodes_key,
            )
            .await
        {
            Ok(fetched) => match parse_episode(&fetched.body, query.season, episode) {
                Ok(parsed) => {
                    if !fetched.from_cache {
                        service.cache_store(
                            ProviderId::Tvmaze,
                            &episodes_key,
                            &fetched.body,
                            DETAILS_TTL_SECS,
                        );
                    }
                    if let Some(info) = parsed {
                        matched.episode_title = info.title;
                        matched.episode_thumbnail_url = info.thumbnail_url;
                        matched.set_episode_note("applied");
                    } else {
                        matched.set_episode_note("skipped_unverified_order");
                    }
                }
                Err(failure) => service.note_failure(ProviderId::Tvmaze, &failure),
            },
            Err(failure) => service.note_failure(ProviderId::Tvmaze, &failure),
        }
    }
    if matched.kind == ExternalKind::Tv {
        matched.season_poster_url = matched.poster_url.clone();
    }
    Ok(Some(matched))
}
