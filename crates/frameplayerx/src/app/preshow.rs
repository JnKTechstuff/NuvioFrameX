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
    if !valid_tmdb_credential(key) || count == 0 {
        log::warn!("cinema pre-show: invalid or missing TMDb credential, or zero count");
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
    let Ok(body) = tmdb_get(
        &http,
        key,
        "/movie/upcoming?language=en-US&region=US&page=1",
        2 << 20,
    ) else {
        log::warn!("cinema pre-show: TMDb upcoming request failed");
        return Vec::new();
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
    if !urls.is_empty()
        && let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock()
    {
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
    let Ok(body) = tmdb_get(
        http,
        key,
        &format!("/movie/{id}/videos?language=en-US"),
        512 << 10,
    ) else {
        log::warn!("cinema pre-show: TMDb videos request failed for movie {id}");
        return None;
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

pub(crate) fn valid_tmdb_credential(key: &str) -> bool {
    let key = key.trim();
    (key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()))
        || (key.starts_with("eyJ") && key.split('.').count() == 3)
}

/// Accept both TMDb v3 API keys and v4 read access tokens.
fn tmdb_get(http: &HttpClient, key: &str, path: &str, limit: u64) -> Result<Vec<u8>, String> {
    let base = format!("{TMDB}{path}");
    let bearer = format!("Bearer {key}");
    let reply = if key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
        http.request("GET", &format!("{base}&api_key={key}"), &[], None, limit)
    } else {
        http.request("GET", &base, &[("Authorization", &bearer)], None, limit)
    }
    .map_err(|_| "Could not reach TMDb. Check your connection.".to_owned())?;
    if !(200..300).contains(&reply.status) {
        log::warn!("TMDb request returned HTTP {}", reply.status);
        return Err(if matches!(reply.status, 401 | 403) {
            "TMDb rejected this key. Check the credential.".to_owned()
        } else {
            format!("TMDb verification failed (HTTP {}).", reply.status)
        });
    }
    Ok(reply.body)
}

pub(super) fn verify_tmdb(key: &str) -> Result<(), String> {
    if !valid_tmdb_credential(key) {
        return Err("Enter a valid TMDb credential.".into());
    }
    let http = HttpClient::new(HttpOptions::default(), None);
    tmdb_get(
        &http,
        key.trim(),
        "/configuration?language=en-US",
        512 << 10,
    )
    .map(|_| ())
}

fn resolve_youtube(http: &HttpClient, id: &str) -> Option<String> {
    if let Some(url) = ytdlp_stream(id) {
        return Some(url);
    }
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
        && let Some(url) = playable_stream(&initial)
    {
        log::info!("YouTube resolved watch-page stream: id={id}");
        return Some(url);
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

fn ytdlp_stream(id: &str) -> Option<String> {
    // Never pass arbitrary URLs or command-line options to the resolver.
    if id.len() != 11
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let exe = std::env::current_exe().ok()?.parent()?.join("tools/yt-dlp");
    if !exe.is_file() {
        log::debug!("Bundled trailer resolver is unavailable");
        return None;
    }
    let qjs = exe.with_file_name("qjs");
    if !prepare_tool(&exe) {
        return None;
    }
    let has_qjs = qjs.is_file() && prepare_tool(&qjs);
    let mut command = std::process::Command::new("timeout");
    command.arg("60s").arg(&exe).args([
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--no-progress",
        "--socket-timeout",
        "15",
        "--retries",
        "1",
        "--dump-json",
        "--format",
        "best[ext=mp4][vcodec!=none][acodec!=none]/best[vcodec!=none][acodec!=none]",
    ]);
    if has_qjs {
        command
            .arg("--no-js-runtimes")
            .arg("--js-runtimes")
            .arg(format!("quickjs:{}", qjs.display()));
    }
    let output = command
        .arg("--")
        .arg(format!("{YOUTUBE}/watch?v={id}"))
        .output()
        .ok()?;
    if !output.status.success() {
        // Resolver output can contain signed URLs. Log only the failure category.
        let error = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        let reason = if error.contains("permission denied") {
            "permission denied launching resolver"
        } else if error.contains("exec format") {
            "incompatible resolver executable"
        } else if output.status.code() == Some(126) {
            "resolver could not be executed"
        } else if error.contains("javascript runtime") || error.contains("js runtime") {
            "JavaScript runtime unavailable"
        } else if error.contains("sign in") || error.contains("bot") {
            "YouTube sign-in or bot check"
        } else if error.contains("unavailable") || error.contains("private") {
            "video unavailable"
        } else if output.status.code() == Some(124) {
            "timeout"
        } else {
            "extraction failed"
        };
        log::warn!(
            "Trailer resolver failed for {id}: {reason}, status={}",
            output.status
        );
        return None;
    }
    let json: Value = serde_json::from_slice(&output.stdout).ok()?;
    let url = json.get("url")?.as_str()?;
    if !url.starts_with("https://") {
        return None;
    }
    log::info!("Trailer resolver selected a stream for {id}");
    Some(url.to_owned())
}

/// Some archive extractors discard executable bits when installing on Windows.
fn prepare_tool(path: &std::path::Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        log::warn!("Trailer tool metadata unavailable: {}", path.display());
        return false;
    };
    if !metadata.file_type().is_file() {
        log::warn!("Trailer tool is not a regular file: {}", path.display());
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = metadata.permissions();
        if permissions.mode() & 0o100 == 0 {
            permissions.set_mode(permissions.mode() | 0o100);
            if let Err(error) = std::fs::set_permissions(path, permissions) {
                log::warn!(
                    "Cannot enable trailer tool execution for {}: {error}",
                    path.display()
                );
                return false;
            }
        }
    }
    true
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
