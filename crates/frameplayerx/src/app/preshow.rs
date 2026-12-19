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
    let Ok(body) = http.get_bytes(&upcoming, 2 << 20) else {
        log::warn!("cinema pre-show: TMDb upcoming request failed");
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<Value>(&body) else {
        log::warn!("cinema pre-show: invalid TMDb response");
        return Vec::new();
    };
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
        .div_euclid(86_400);
    let urls: Vec<String> = results
        .iter()
        .filter(|movie| release_within_next_two_months(movie, today))
        .filter_map(|movie| movie.get("id").and_then(Value::as_u64))
        .take(12)
        .filter_map(|id| trailer_for(&http, key, id))
        .take(usize::from(count))
        .collect();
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
    let body = http.get_bytes(&url, 512 << 10).ok()?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    let videos = json.get("results")?.as_array()?;
    let candidate = videos.iter().find(|video| {
        video.get("site").and_then(Value::as_str) == Some("YouTube")
            && matches!(
                video.get("type").and_then(Value::as_str),
                Some("Trailer") | Some("Teaser")
            )
    })?;
    let id = candidate.get("key")?.as_str()?;
    let resolved = resolve_youtube(http, id);
    if resolved.is_none() {
        log::warn!("cinema pre-show: TMDb trailer {id} has no playable YouTube stream");
    }
    resolved
}

fn resolve_youtube(http: &HttpClient, id: &str) -> Option<String> {
    let watch = format!("{YOUTUBE}/watch?v={id}");
    let page = http.get_text(&watch).ok()?;
    let marker = r#""INNERTUBE_API_KEY":""#;
    let key = page.split(marker).nth(1)?.split('"').next()?;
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
    let reply = http
        .request(
            "POST",
            &endpoint,
            &[("Content-Type", "application/json")],
            Some(&bytes),
            4 << 20,
        )
        .ok()?;
    let json: Value = serde_json::from_slice(&reply.body).ok()?;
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

    best.or_else(|| {
        // If YouTube does not expose a muxed MP4, retain the adaptive HLS
        // playlist as a fallback; the player can still negotiate a playable
        // stream rather than failing the entire pre-show.
        json.pointer("/streamingData/hlsManifestUrl")
            .and_then(Value::as_str)
            .map(str::to_owned)
    })
}
