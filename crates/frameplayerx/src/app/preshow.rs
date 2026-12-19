//! Automatic theatrical pre-show discovery and direct trailer playback.

use crate::settings::Settings;
use fp_sources::http::{HttpClient, HttpOptions};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const TMDB: &str = "https://api.themoviedb.org/3";
const YOUTUBE: &str = "https://www.youtube.com";
pub(crate) const RANDOM_COUNT: u8 = u8::MAX;
const THEME_ID: &str = "tZ-0p54MtqU";
static RECENT_MOVIES: OnceLock<Mutex<VecDeque<u64>>> = OnceLock::new();

fn recent_movies() -> &'static Mutex<VecDeque<u64>> {
    RECENT_MOVIES.get_or_init(|| {
        let path = Settings::path().with_file_name("cinema-recent.json");
        let movies = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Mutex::new(movies)
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Clip {
    pub location: String,
    pub audio_location: Option<String>,
    pub duration: Option<f64>,
    pub rating: Option<String>,
    pub theme: bool,
}

pub(crate) struct Resolved {
    pub location: String,
    pub audio_location: Option<String>,
    pub duration: Option<f64>,
}

fn random_u64() -> u64 {
    let mut bytes = [0; 8];
    if SystemRandom::new().fill(&mut bytes).is_ok() {
        u64::from_ne_bytes(bytes)
    } else {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
    }
}

fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, (random_u64() % (i as u64 + 1)) as usize);
    }
}

pub(crate) fn trailers_with_count(settings: &Settings, count: u8) -> Vec<Clip> {
    let count = if count == RANDOM_COUNT {
        2 + (random_u64() % 4) as u8
    } else {
        count.min(5)
    };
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
    let http = HttpClient::new(HttpOptions::default(), None);
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
        .div_euclid(86_400);
    let date = |day| {
        let (year, month, day) = fp_sources::timeutil::civil_from_days(day);
        format!("{year:04}-{month:02}-{day:02}")
    };
    let mut playing = HashSet::new();
    for page in 1..=3 {
        let path = format!("/movie/now_playing?language=en-US&region=US&page={page}");
        let Ok(body) = tmdb_get(&http, key, &path, 2 << 20) else {
            break;
        };
        let Ok(json) = serde_json::from_slice::<Value>(&body) else {
            break;
        };
        let Some(results) = json.get("results").and_then(Value::as_array) else {
            break;
        };
        playing.extend(
            results
                .iter()
                .filter_map(|movie| movie.get("id").and_then(Value::as_u64)),
        );
        if json
            .get("total_pages")
            .and_then(Value::as_u64)
            .is_some_and(|n| n <= page)
        {
            break;
        }
    }
    let mut ids = HashSet::new();
    let mut candidates = Vec::new();
    for page in 1..=3 {
        // Type 3 is theatrical. Limit discovery to the most popular results.
        let path = format!(
            "/discover/movie?language=en-US&region=US&with_original_language=en&with_release_type=3&sort_by=popularity.desc&release_date.gte={}&release_date.lte={}&page={page}",
            date(today - 30),
            date(today + 62)
        );
        let Ok(body) = tmdb_get(&http, key, &path, 2 << 20) else {
            break;
        };
        let Ok(json) = serde_json::from_slice::<Value>(&body) else {
            break;
        };
        let Some(results) = json.get("results").and_then(Value::as_array) else {
            break;
        };
        for movie in results {
            let Some(id) = movie.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let Some(release) = release_day(movie) else {
                continue;
            };
            if eligible_release(release, today, playing.contains(&id)) && ids.insert(id) {
                candidates.push(id);
            }
        }
        if json
            .get("total_pages")
            .and_then(Value::as_u64)
            .is_some_and(|n| n <= page)
        {
            break;
        }
    }
    // Keep the most popular theatrical releases, then randomize their order.
    candidates.truncate(20);
    shuffle(&mut candidates);
    if let Ok(recent) = recent_movies().lock() {
        candidates.sort_by_key(|id| recent.contains(id));
    }
    log::info!(
        "cinema pre-show: {} US theatrical candidates",
        candidates.len()
    );
    let mut urls = Vec::new();
    for id in candidates.into_iter().take(20) {
        if let Some(stream) = trailer_for(&http, key, id) {
            urls.push(Clip {
                location: stream.location,
                audio_location: stream.audio_location,
                duration: stream.duration,
                rating: movie_rating(&http, key, id),
                theme: false,
            });
            if let Ok(mut recent) = recent_movies().lock() {
                recent.retain(|previous| *previous != id);
                recent.push_back(id);
                if recent.len() > 40 {
                    recent.pop_front();
                }
            }
            if urls.len() == usize::from(count) {
                break;
            }
        }
    }
    log::info!(
        "cinema pre-show: requested={count}, resolved={}",
        urls.len()
    );
    if let Ok(recent) = recent_movies().lock()
        && let Ok(bytes) = serde_json::to_vec(&*recent)
    {
        let path = Settings::path().with_file_name("cinema-recent.json");
        if let Err(error) = std::fs::write(path, bytes) {
            log::warn!("Could not save recent cinema selections: {error}");
        }
    }
    if !urls.is_empty() {
        match ytdlp_resolve(THEME_ID, false, true) {
            Some(stream) => urls.push(Clip {
                location: stream.location,
                audio_location: stream.audio_location,
                duration: stream.duration,
                rating: None,
                theme: true,
            }),
            None => log::warn!("Cinema theme unavailable; continuing with previews"),
        }
    }
    urls
}

fn movie_rating(http: &HttpClient, key: &str, id: u64) -> Option<String> {
    let body = tmdb_get(
        http,
        key,
        &format!("/movie/{id}/release_dates?language=en-US"),
        512 << 10,
    )
    .ok()?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    json.get("results")?
        .as_array()?
        .iter()
        .filter(|r| r.get("iso_3166_1").and_then(Value::as_str) == Some("US"))
        .filter_map(|r| r.get("release_dates")?.as_array())
        .flatten()
        .filter_map(|r| r.get("certification")?.as_str())
        .find(|r| matches!(*r, "G" | "PG" | "PG-13" | "R" | "NC-17"))
        .map(str::to_owned)
}

/// Resolve a YouTube watch URL or id to a directly playable stream.
pub(crate) fn resolve_url(url: &str) -> Option<Resolved> {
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
    let resolved = ytdlp_resolve(id, false, true).or_else(|| {
        resolve_youtube(&http, id).map(|location| Resolved {
            location,
            audio_location: None,
            duration: None,
        })
    });
    if resolved.is_none() {
        log::warn!("YouTube trailer could not be resolved: id={id} url={url}");
    }
    resolved
}

fn eligible_release(release: i64, today: i64, playing: bool) -> bool {
    (today..=today + 62).contains(&release) || (playing && (today - 30..today).contains(&release))
}

fn release_day(movie: &Value) -> Option<i64> {
    let date = movie.get("release_date").and_then(Value::as_str)?;
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if parts.next().is_some() {
        return None;
    }
    let (Ok(year), Ok(month), Ok(day)) = (year.parse::<i64>(), month.parse::<u32>(), day.parse())
    else {
        return None;
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(fp_sources::timeutil::days_from_civil(year, month, day))
}

fn trailer_for(http: &HttpClient, key: &str, id: u64) -> Option<Resolved> {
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
    let mut candidates = videos
        .iter()
        .filter(|video| {
            video.get("site").and_then(Value::as_str) == Some("YouTube")
                && video.get("type").and_then(Value::as_str) == Some("Trailer")
                && video.get("official").and_then(Value::as_bool) == Some(true)
                && video.get("iso_639_1").and_then(Value::as_str) == Some("en")
        })
        .collect::<Vec<_>>();
    shuffle(&mut candidates);
    candidates.into_iter().take(4).find_map(|candidate| {
        let video_id = candidate.get("key")?.as_str()?;
        ytdlp_resolve(video_id, true, true)
    })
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
    ytdlp_resolve(id, false, false).map(|stream| stream.location)
}

fn ytdlp_resolve(id: &str, trailer: bool, high_quality: bool) -> Option<Resolved> {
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
        "--format-sort",
        "res,fps,br",
        "--format",
        if high_quality {
            "bestvideo[protocol=https][height=2160]+bestaudio[protocol=https]/bestvideo[protocol=https][width=3840]+bestaudio[protocol=https]/bestvideo[protocol=https]+bestaudio[protocol=https]/best[protocol=https]"
        } else {
            "best[protocol=https][ext=mp4][vcodec!=none][acodec!=none]/best[protocol=https][vcodec!=none][acodec!=none]"
        },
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
    if trailer && !is_feature_trailer(&json) {
        log::info!("Skipping short or non-landscape YouTube video {id}");
        return None;
    }
    let formats = json.get("requested_formats").and_then(Value::as_array);
    let video = formats.and_then(|formats| {
        formats.iter().find(|f| {
            f.get("vcodec")
                .and_then(Value::as_str)
                .is_some_and(|codec| codec != "none")
        })
    });
    let audio = formats.and_then(|formats| {
        formats.iter().find(|f| {
            f.get("vcodec").and_then(Value::as_str) == Some("none")
                && f.get("acodec")
                    .and_then(Value::as_str)
                    .is_some_and(|codec| codec != "none")
        })
    });
    if trailer
        && let Some(language) = audio
            .unwrap_or(&json)
            .get("language")
            .and_then(Value::as_str)
        && !language.is_empty()
        && language != "und"
        && !matches!(language.split(['-', '_']).next(), Some("en" | "eng"))
    {
        log::info!("Skipping non-English trailer audio: id={id}, language={language}");
        return None;
    }
    let url = video.unwrap_or(&json).get("url")?.as_str()?;
    if !direct_media_url(url) {
        return None;
    }
    let audio_location = if let Some(audio) = audio {
        let url = audio.get("url")?.as_str()?;
        if !direct_media_url(url) {
            return None;
        }
        Some(url.to_owned())
    } else {
        None
    };
    log::info!(
        "Trailer resolver selected stream for {id}: {}p",
        json.get("height").and_then(Value::as_u64).unwrap_or(0)
    );
    Some(Resolved {
        location: url.to_owned(),
        audio_location,
        duration: json
            .get("duration")
            .and_then(Value::as_f64)
            .filter(|d| *d > 0.0),
    })
}

fn direct_media_url(url: &str) -> bool {
    url.starts_with("https://")
        && !url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .ends_with(".m3u8")
}

fn is_feature_trailer(json: &Value) -> bool {
    let width = json.get("width").and_then(Value::as_u64).unwrap_or(0);
    let height = json.get("height").and_then(Value::as_u64).unwrap_or(0);
    let duration = json.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let title = json
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let page = json
        .get("webpage_url")
        .and_then(Value::as_str)
        .unwrap_or("");
    width > height
        && height > 0
        && duration > 60.0
        && !title.contains("#shorts")
        && !page.contains("/shorts/")
        && json.get("is_live").and_then(Value::as_bool) != Some(true)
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
                    if !mime.starts_with("video/mp4") || !direct_media_url(url) {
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
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recent_releases_must_still_be_playing() {
        assert!(eligible_release(100, 100, false));
        assert!(eligible_release(162, 100, false));
        assert!(eligible_release(70, 100, true));
        assert!(!eligible_release(99, 100, false));
        assert!(!eligible_release(69, 100, true));
        assert!(!eligible_release(163, 100, true));
        assert_eq!(release_day(&json!({"release_date": "invalid"})), None);
    }

    #[test]
    fn rejects_manifests_as_direct_media() {
        assert!(direct_media_url(
            "https://example.com/videoplayback?itag=137"
        ));
        assert!(!direct_media_url(
            "https://example.com/index.m3u8?token=abc"
        ));
        assert!(!direct_media_url("https://example.com/INDEX.M3U8"));
    }

    #[test]
    fn rejects_shorts_and_live_video() {
        let trailer =
            json!({"width": 1920, "height": 1080, "duration": 140, "title": "Official Trailer"});
        assert!(is_feature_trailer(&trailer));
        for short in [
            json!({"width": 1080, "height": 1920, "duration": 140}),
            json!({"width": 1920, "height": 1080, "duration": 45}),
            json!({"width": 1920, "height": 1080, "duration": 140, "title": "#Shorts"}),
            json!({"width": 1920, "height": 1080, "duration": 140, "webpage_url": "https://youtube.com/shorts/example"}),
            json!({"width": 1920, "height": 1080, "duration": 140, "is_live": true}),
        ] {
            assert!(!is_feature_trailer(&short));
        }
    }
}
