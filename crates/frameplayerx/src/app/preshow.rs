//! Automatic theatrical pre-show discovery and direct trailer playback.

use crate::settings::Settings;
use fp_sources::http::{HttpClient, HttpOptions};
use serde_json::Value;

const TMDB: &str = "https://api.themoviedb.org/3";
const YOUTUBE: &str = "https://www.youtube.com";

/// Finds a few upcoming US theatrical trailers and resolves them to media
/// playlists/URLs. Nothing is downloaded; the player reads the returned URL.
pub(crate) fn trailers(settings: &Settings) -> Vec<String> {
    let key = settings.tmdb_api_key.trim();
    if !settings.pre_show.enabled || key.is_empty() || settings.pre_show.max_trailers == 0 {
        return Vec::new();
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
    results
        .iter()
        .filter_map(|movie| movie.get("id").and_then(Value::as_u64))
        .take(12)
        .filter_map(|id| trailer_for(&http, key, id))
        .take(usize::from(settings.pre_show.max_trailers))
        .collect()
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
    resolve_youtube(http, id)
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
