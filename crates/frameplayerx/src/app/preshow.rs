//! Automatic theatrical pre-show discovery and direct trailer playback.

use crate::settings::Settings;
use fp_sources::http::{HttpClient, HttpOptions};
use serde_json::Value;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TMDB: &str = "https://api.themoviedb.org/3";
const YOUTUBE: &str = "https://www.youtube.com";
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

#[derive(Clone)]
struct CachedTrailers {
    key: String,
    count: u8,
    fetched: Instant,
    urls: Vec<String>,
}

static CACHE: OnceLock<Mutex<Option<CachedTrailers>>> = OnceLock::new();

pub(crate) fn trailers_with_count(settings: &Settings, count: u8) -> Vec<String> {
    let key = settings.tmdb_api_key.trim();
    log::info!(
        "cinema pre-show discovery: requested_count={}, tmdb_key_configured={}, key_length={}",
        count,
        !key.is_empty(),
        key.len()
    );
    if key.is_empty() || count == 0 {
        log::warn!("cinema pre-show: no TMDb key or trailer count (count={count})");
        return Vec::new();
    }
    if let Some(cached) = CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|cache| cache.clone())
        .filter(|cached| {
            cached.key == key && cached.count == count && cached.fetched.elapsed() < CACHE_TTL
        })
    {
        return cached.urls;
    }
    let http = HttpClient::new(HttpOptions::default(), None);
    let upcoming = format!("{TMDB}/movie/upcoming?api_key={key}&language=en-US&region=US&page=1");
    let body = match http.get_bytes(&upcoming, 2 << 20) {
        Ok(body) => body,
        Err(error) => {
            log::warn!("cinema pre-show: TMDb upcoming request failed: {error}");
            return Vec::new();
        }
    };
    log::debug!(
        "cinema pre-show: TMDb upcoming response bytes={}",
        body.len()
    );
    let Ok(json) = serde_json::from_slice::<Value>(&body) else {
        log::warn!("cinema pre-show: invalid TMDb response");
        return Vec::new();
    };
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        log::warn!("cinema pre-show: TMDb response has no results array");
        return Vec::new();
    };
    log::info!(
        "cinema pre-show: TMDb returned {} upcoming entries",
        results.len()
    );
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
        .div_euclid(86_400);
    let candidates = results
        .iter()
        .filter(|movie| release_within_next_two_months(movie, today))
        .filter_map(|movie| {
            let id = movie.get("id").and_then(Value::as_u64)?;
            let title = movie
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("<untitled>");
            log::debug!("cinema pre-show candidate: id={id}, title={title}");
            Some(id)
        })
        .take(12)
        .collect::<Vec<_>>();
    let mut urls = Vec::new();
    for id in candidates {
        if let Some(url) = trailer_for(&http, key, id) {
            urls.push(url);
            if urls.len() == usize::from(count) {
                break;
            }
        }
    }
    log::info!(
        "cinema pre-show: requested={count}, resolved={}",
        urls.len()
    );
    if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *cache = Some(CachedTrailers {
            key: key.to_owned(),
            count,
            fetched: Instant::now(),
            urls: urls.clone(),
        });
    }
    urls
}

/// Resolve a YouTube watch URL or id to a directly playable stream.
pub(crate) fn resolve_url(url: &str) -> Option<String> {
    let id = url
        .split("v=")
        .nth(1)
        .or_else(|| url.split("youtu.be/").nth(1))
        .or_else(|| url.split("/embed/").nth(1))
        .unwrap_or(url)
        .split(['&', '?', '#', '/'])
        .next()
        .filter(|id| !id.is_empty())?;
    log::debug!("YouTube URL parse: input={url}, video_id={id}");
    let http = HttpClient::new(HttpOptions::default(), None);
    let resolved = resolve_youtube(&http, id);
    if resolved.is_none() {
        log::warn!("YouTube trailer could not be resolved: id={id} url={url}");
    }
    resolved
}

fn release_within_next_two_months(movie: &Value, today: i64) -> bool {
    let Some(date) = movie.get("release_date").and_then(Value::as_str) else {
        return false;
    };
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (year.parse::<i64>(), month.parse::<u32>(), day.parse())
    else {
        return false;
    };
    let release = fp_sources::timeutil::days_from_civil(year, month, day);
    (today..=today + 62).contains(&release)
}

fn trailer_for(http: &HttpClient, key: &str, id: u64) -> Option<String> {
    let url = format!("{TMDB}/movie/{id}/videos?api_key={key}&language=en-US");
    let body = match http.get_bytes(&url, 512 << 10) {
        Ok(body) => body,
        Err(error) => {
            log::warn!("cinema pre-show: TMDb videos request failed for movie {id}: {error}");
            return None;
        }
    };
    let json: Value = serde_json::from_slice(&body).ok()?;
    let videos = json.get("results")?.as_array()?;
    log::debug!(
        "cinema pre-show: movie {id} returned {} video entries",
        videos.len()
    );
    let candidate = videos.iter().find(|video| {
        video.get("site").and_then(Value::as_str) == Some("YouTube")
            && matches!(
                video.get("type").and_then(Value::as_str),
                Some("Trailer") | Some("Teaser")
            )
    })?;
    let id = candidate.get("key")?.as_str()?;
    log::debug!("cinema pre-show: resolving YouTube trailer id={id} for movie={id}");
    let resolved = resolve_youtube(http, id);
    if resolved.is_none() {
        log::warn!("cinema pre-show: TMDb trailer {id} has no playable YouTube stream");
    }
    resolved
}

fn resolve_youtube(http: &HttpClient, id: &str) -> Option<String> {
    let watch = format!("{YOUTUBE}/watch?v={id}");
    let page = match http.get_text(&watch) {
        Ok(page) => page,
        Err(error) => {
            log::warn!("YouTube watch request failed: id={id}, error={error}");
            return None;
        }
    };
    log::debug!("YouTube watch response: id={id}, bytes={}", page.len());
    // The watch page sometimes already contains playable formats for the
    // browser client, even when the separate Android request is rejected.
    if let Some(initial) = page
        .split_once("ytInitialPlayerResponse = ")
        .and_then(|(_, tail)| {
            serde_json::Deserializer::from_str(tail)
                .into_iter::<Value>()
                .next()?
                .ok()
        })
    {
        if let Some(url) = playable_stream(&initial) {
            log::info!("YouTube resolved watch-page stream: id={id}");
            return Some(url);
        }
    }
    let marker = r#""INNERTUBE_API_KEY":""#;
    let Some(key) = page
        .split(marker)
        .nth(1)
        .and_then(|part| part.split('"').next())
    else {
        log::warn!(
            "YouTube watch page missing INNERTUBE_API_KEY: id={id}, marker_present={}",
            page.contains("INNERTUBE_API_KEY")
        );
        return None;
    };
    log::debug!(
        "YouTube player API key found: id={id}, key_length={}",
        key.len()
    );
    let endpoint = format!("{YOUTUBE}/youtubei/v1/player?key={key}&prettyPrint=false");
    let request = serde_json::json!({
        "videoId": id,
        "context": { "client": {
            "clientName": "ANDROID",
            "clientVersion": "19.09.37",
            "hl": "en",
            "gl": "US"
        }}
    });
    let bytes = serde_json::to_vec(&request).ok()?;
    let reply = match http.request(
        "POST",
        &endpoint,
        &[("Content-Type", "application/json")],
        Some(&bytes),
        4 << 20,
    ) {
        Ok(reply) => reply,
        Err(error) => {
            log::warn!("YouTube player API request failed: id={id}, error={error}");
            return None;
        }
    };
    log::debug!(
        "YouTube player response: id={id}, status={}, bytes={}",
        reply.status,
        reply.body.len()
    );
    let json: Value = serde_json::from_slice(&reply.body).ok()?;
    if let Some(reason) = json
        .pointer("/playabilityStatus/reason")
        .and_then(Value::as_str)
    {
        log::warn!("YouTube playback not playable: id={id}, reason={reason}");
    }
    playable_stream(&json)
}

fn playable_stream(json: &Value) -> Option<String> {
    // Prefer a muxed progressive MP4 and explicitly choose the highest
    // resolution/bitrate available.  This avoids leaving quality selection to
    // the network-adaptive HLS playlist, which can start a trailer at 360p.
    let best = json
        .pointer("/streamingData/formats")
        .and_then(Value::as_array)
        .and_then(|formats| {
            formats
                .iter()
                .filter_map(|format| {
                    let mime = format.get("mimeType")?.as_str()?;
                    let url = format.get("url")?.as_str()?;
                    if !mime.starts_with("video/mp4") {
                        return None;
                    }
                    let height = format.get("height").and_then(Value::as_u64).unwrap_or(0);
                    let width = format.get("width").and_then(Value::as_u64).unwrap_or(0);
                    let bitrate = format.get("bitrate").and_then(Value::as_u64).unwrap_or(0);
                    let fps = format.get("fps").and_then(Value::as_u64).unwrap_or(0);
                    Some(((height, width, bitrate, fps), url.to_owned()))
                })
                .max_by_key(|(quality, _)| *quality)
        })
        .map(|(_, url)| url);

    if best.is_some() {
        log::debug!("YouTube resolved progressive MP4");
    } else {
        log::debug!("YouTube has no progressive MP4 formats");
    }
    best.or_else(|| {
        // If YouTube does not expose a muxed MP4, retain the adaptive HLS
        // playlist as a fallback; the player can still negotiate a playable
        // stream rather than failing the entire pre-show.
        json.pointer("/streamingData/hlsManifestUrl")
            .and_then(Value::as_str)
            .map(|url| {
                log::debug!("YouTube resolved HLS manifest");
                url.to_owned()
            })
    })
}
