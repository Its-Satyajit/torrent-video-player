//! AniList metadata provider (public GraphQL API, no key). Handles alternate
//! titles (romaji / English / native / synonyms), conservative season-number
//! hints and episode metadata. Rate limit per official docs: 90 req/min,
//! currently degraded to 30 req/min (shared engine throttles to 30/min and
//! honours 429 `Retry-After`).

use super::{
    CACHE_SCHEMA_VERSION, DETAILS_TTL_SECS, FetchRequest, ProviderId, ProviderService,
    SEARCH_TTL_SECS,
};
use crate::media::external::{
    AlternateTitle, ExternalKind, ExternalMatch, ExternalQuery, ProviderFailure,
    evaluate_candidate, normalized_title, plain_text_from_html, season_number_hint,
};
use serde_json::{Value, json};

const MEDIA_FIELDS: &str = "id idMal title { romaji english native } synonyms description(asHtml: false) startDate { year } seasonYear episodes format genres coverImage { extraLarge large } bannerImage siteUrl streamingEpisodes { title thumbnail url site }";

fn search_query(include_year: bool) -> String {
    if include_year {
        format!(
            "query ($search: String, $seasonYear: Int) {{ Page(page: 1, perPage: 10) {{ media(search: $search, type: ANIME, seasonYear: $seasonYear, sort: SEARCH_MATCH) {{ {MEDIA_FIELDS} }} }} }}"
        )
    } else {
        format!(
            "query ($search: String) {{ Page(page: 1, perPage: 10) {{ media(search: $search, type: ANIME, sort: SEARCH_MATCH) {{ {MEDIA_FIELDS} }} }} }}"
        )
    }
}

/// Build the GraphQL request body (query + variables) for a search.
pub fn search_body(title: &str, year: Option<u16>) -> String {
    match year {
        Some(year) => json!({
            "query": search_query(true),
            "variables": { "search": title, "seasonYear": year }
        }),
        None => json!({
            "query": search_query(false),
            "variables": { "search": title }
        }),
    }
    .to_string()
}

/// Classify a GraphQL `errors` array without leaking raw provider text.
pub(super) fn classify_graphql_errors(errors: &[Value]) -> ProviderFailure {
    let mut rate_limited = false;
    let mut invalid_key = false;
    for error in errors {
        let status = error.get("status").and_then(|v| v.as_u64()).or_else(|| {
            error
                .get("extensions")
                .and_then(|ext| ext.get("status"))
                .and_then(|v| v.as_u64())
        });
        let message = error
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if status == Some(429)
            || message.contains("too many requests")
            || message.contains("rate limit")
        {
            rate_limited = true;
        }
        if status == Some(401) || status == Some(403) {
            invalid_key = true;
        }
    }
    if invalid_key {
        return ProviderFailure::invalid_key();
    }
    if rate_limited {
        // AniList docs: exceeding the limit causes a one minute timeout.
        let mut failure = ProviderFailure::rate_limited();
        failure.retry_after_secs = Some(60);
        return failure;
    }
    ProviderFailure::provider_error("the provider reported an error")
}

fn clean_description(raw: &str) -> Option<String> {
    let text = plain_text_from_html(raw)?;
    let cleaned = text
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('#', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!cleaned.is_empty()).then_some(cleaned)
}

fn http_url(value: Option<&Value>) -> Option<String> {
    value
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_string)
}

fn parse_media(item: &Value, query: &ExternalQuery, out: &mut Vec<ExternalMatch>) {
    let Some(id) = item.get("id").and_then(|v| v.as_i64()) else {
        return;
    };
    let format = item
        .get("format")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    if format == "MUSIC" {
        return;
    }
    let kind = if format == "MOVIE" {
        ExternalKind::Movie
    } else {
        ExternalKind::Tv
    };
    let title = item.get("title");
    let romaji = title
        .and_then(|t| t.get("romaji"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let english = title
        .and_then(|t| t.get("english"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let native = title
        .and_then(|t| t.get("native"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let canonical = english.or(romaji).or(native).or_else(|| {
        item.get("synonyms")
            .and_then(|v| v.as_array())
            .and_then(|list| list.first())
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
    });
    let Some(canonical) = canonical else {
        return;
    };
    let year = item
        .get("seasonYear")
        .and_then(|v| v.as_u64())
        .or_else(|| item.pointer("/startDate/year").and_then(|v| v.as_u64()))
        .and_then(|year| u16::try_from(year).ok());
    let mut matched = ExternalMatch::new(
        "anilist",
        id.to_string(),
        canonical.to_string(),
        year,
        kind,
        query.category,
    );
    let mut alternates: Vec<AlternateTitle> = Vec::new();
    for (field, value) in [("romaji", romaji), ("english", english), ("native", native)] {
        if let Some(value) = value
            && !alternates
                .iter()
                .any(|alt| normalized_title(&alt.title) == normalized_title(value))
        {
            alternates.push(AlternateTitle::new(field, value));
        }
    }
    if let Some(synonyms) = item.get("synonyms").and_then(|v| v.as_array()) {
        for synonym in synonyms {
            let Some(synonym) = synonym.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            if !alternates
                .iter()
                .any(|alt| normalized_title(&alt.title) == normalized_title(synonym))
            {
                alternates.push(AlternateTitle::new("synonym", synonym));
            }
        }
    }
    if alternates.is_empty() {
        alternates.push(AlternateTitle::new("title", canonical));
    }
    matched.season_hint = alternates
        .iter()
        .find_map(|alt| season_number_hint(&alt.title));
    matched.alternate_titles = alternates;
    matched.genres = item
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
    matched.overview = item
        .get("description")
        .and_then(|v| v.as_str())
        .and_then(clean_description);
    matched.poster_url = item.get("coverImage").and_then(|cover| {
        http_url(cover.get("extraLarge")).or_else(|| http_url(cover.get("large")))
    });
    let banner = http_url(item.get("bannerImage"));
    if banner.is_some() {
        // Not persisted separately yet; kept as season poster fallback only.
        matched.season_poster_url = banner;
    }
    matched
        .external_ids
        .insert("anilist".to_string(), id.to_string());
    if let Some(mal) = item.get("idMal").and_then(|v| v.as_i64()) {
        matched
            .external_ids
            .insert("mal".to_string(), mal.to_string());
    }
    if let Some(episode) = query.episode {
        let total = item.get("episodes").and_then(|v| v.as_u64());
        let streams = item
            .get("streamingEpisodes")
            .and_then(|v| v.as_array())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let resolvable = total.is_some_and(|total| {
            episode >= 1 && episode as u64 <= total && streams.len() as u64 == total
        });
        if resolvable {
            if let Some(stream) = streams.get(episode as usize - 1) {
                matched.episode_title = stream
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string);
                matched.episode_thumbnail_url = http_url(stream.get("thumbnail"));
                matched.episode_note = Some("applied".to_string());
            }
        } else if total.is_some_and(|total| episode as u64 > total) {
            // Absolute numbering beyond this entry (e.g. a later season's
            // episode number): keep the series match, omit episode metadata.
            matched.episode_note = Some("skipped_numbering".to_string());
        } else {
            matched.episode_note = Some("skipped_unverified_order".to_string());
        }
    }
    out.push(matched);
}

/// Parse an AniList `Page.media` response into candidates.
pub fn parse_search(
    body: &str,
    query: &ExternalQuery,
) -> Result<Vec<ExternalMatch>, ProviderFailure> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| ProviderFailure::malformed("the provider response was unreadable"))?;
    if let Some(errors) = value.get("errors").and_then(|v| v.as_array())
        && !errors.is_empty()
    {
        return Err(classify_graphql_errors(errors));
    }
    let media = value
        .pointer("/data/Page/media")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            ProviderFailure::malformed("the provider response had an unexpected shape")
        })?;
    let mut out = Vec::new();
    for item in media {
        parse_media(item, query, &mut out);
    }
    Ok(out)
}

pub(super) async fn lookup(
    service: &ProviderService,
    base: &str,
    query: &ExternalQuery,
) -> Result<Option<ExternalMatch>, ProviderFailure> {
    let title_key = normalized_title(&query.title);
    let year_tag = query
        .year
        .map(|year| year.to_string())
        .unwrap_or_else(|| "-".to_string());
    let cache_key = format!("{CACHE_SCHEMA_VERSION}:anilist:search:{title_key}:y{year_tag}");
    let body = search_body(&query.title, query.year);
    let fetched = service
        .fetched(
            ProviderId::Anilist,
            FetchRequest::PostJson(base, &body),
            &cache_key,
        )
        .await?;
    let mut candidates = parse_search(&fetched.body, query)?;
    if !fetched.from_cache {
        service.cache_store(
            ProviderId::Anilist,
            &cache_key,
            &fetched.body,
            SEARCH_TTL_SECS,
        );
    }
    if candidates.is_empty() && query.year.is_some() {
        let retry_key = format!("{CACHE_SCHEMA_VERSION}:anilist:search:{title_key}:y-");
        let retry_body = search_body(&query.title, None);
        let fetched = service
            .fetched(
                ProviderId::Anilist,
                FetchRequest::PostJson(base, &retry_body),
                &retry_key,
            )
            .await?;
        candidates = parse_search(&fetched.body, query)?;
        if !fetched.from_cache {
            service.cache_store(
                ProviderId::Anilist,
                &retry_key,
                &fetched.body,
                SEARCH_TTL_SECS,
            );
        }
    }
    let mut best: Option<ExternalMatch> = None;
    for mut candidate in candidates {
        if evaluate_candidate(query, &mut candidate)
            && best
                .as_ref()
                .is_none_or(|current| candidate.confidence > current.confidence)
        {
            best = Some(candidate);
        }
    }
    Ok(best)
}

/// Kept for future detail queries (episode metadata is part of the search
/// payload today; detail calls use the same schema version/TTL).
#[allow(dead_code)]
pub(super) const DETAIL_TTL: i64 = DETAILS_TTL_SECS;
