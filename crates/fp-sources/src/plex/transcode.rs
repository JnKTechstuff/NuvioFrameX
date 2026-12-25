//! Plex progressive encodes use the same streamed ByteSource and seek restarts.

use super::{Endpoint, PlexSource, resource_url};
use crate::error::{Error, Result};
use crate::json::{array, boolean, num, text, uint};
use crate::transcode::{self, Streamed, TranscodeTarget};
use crate::urlutil::encode_form_value;
use crate::watch::WatchSession;
use fp_core::source::{ByteSource, Entry};
use fp_core::sync::lock;
use serde_json::Value;
use std::io::{Cursor, Read};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Relay passes on 2 Mbit/s, sound included.
const RELAY_BITRATE: u64 = 1_800_000;

/// What Plex is asked for above 1080p. It sends 20 Mbit/s at most, but less
/// than half of that, or only 1080p, when asked for no more.
const WIDE_BITRATE: u64 = 200_000_000;

/// The video codecs a transcode may be in. A server that encodes HEVC (1.41.3
/// or later, with a Plex Pass and the hardware) sends that, any other H.264.
const HEVC_OR_H264: &str = "hevc,h264";
const H264: &str = "h264";

impl PlexSource {
    pub(super) fn targets(&self, video: &Entry) -> Result<Vec<TranscodeTarget>> {
        let location = self.parse_location(&video.location)?;
        let raw = self.raw_item(&location.id)?;
        let selected = location
            .media
            .or_else(|| lock(&self.versions).get(&location.id).cloned());
        let media = self.choose_media(&raw, selected.as_deref())?;
        let height = uint(media, "height").unwrap_or(1080);
        let width = uint(media, "width").unwrap_or(height.saturating_mul(16) / 9);
        let media_id = text(media, "id").ok_or_else(|| Error::parse("Plex media", "missing id"))?;
        let file = num(media, "bitrate").map(|b| (b.max(0.0) * 1000.0) as u64);
        let mut choices = transcode::PLEX.choices(width, height, 30.0, file);
        if self.client()?.relay {
            let Some(&smallest) = choices.last() else {
                return Ok(Vec::new());
            };
            choices = vec![transcode::Choice {
                bitrate: smallest.bitrate.min(RELAY_BITRATE),
                automatic: true,
                ..smallest
            }];
        }
        let all = choices
            .into_iter()
            .map(|c| {
                let asked = if c.usual_width() > 1920 {
                    WIDE_BITRATE
                } else {
                    c.bitrate
                };
                let mut id = url::form_urlencoded::Serializer::new(String::new());
                id.append_pair("media", &media_id)
                    .append_pair("width", &c.width.to_string())
                    .append_pair("height", &c.height.to_string())
                    .append_pair("bitrate", &asked.to_string());
                TranscodeTarget {
                    id: id.finish(),
                    label: transcode::height_label(Some(c.height)),
                    height: Some(c.height),
                    bitrate: Some(c.bitrate),
                    automatic: c.automatic,
                    seekable: true,
                }
            })
            .collect();
        Ok(transcode::within(lock(&self.config).max_height, all))
    }

    pub(super) fn encode(
        &self,
        location: &str,
        target: &str,
        start: f64,
        watch: Option<&WatchSession>,
    ) -> Result<Arc<dyn ByteSource>> {
        let location = self.parse_location(location)?;
        if location.kind != "item" {
            return Err(Error::Unsupported("Plex location is not a video".into()));
        }
        let args: std::collections::HashMap<_, _> = url::form_urlencoded::parse(target.as_bytes())
            .into_owned()
            .collect();
        let number = |key: &str| {
            args.get(key)
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|n| *n > 0 && *n < 1_000_000_000)
                .ok_or_else(|| Error::Unsupported("invalid Plex quality target".into()))
        };
        let (width, height, bitrate) = (number("width")?, number("height")?, number("bitrate")?);
        let media_id = args
            .get("media")
            .ok_or_else(|| Error::Unsupported("invalid Plex media target".into()))?;
        let raw = self.raw_item(&location.id)?;
        let media_index = array(&raw, "Media")
            .iter()
            .position(|m| text(m, "id").as_ref() == Some(media_id))
            .ok_or_else(|| Error::NotFound("Plex version".into()))?;
        let part = array(&array(&raw, "Media")[media_index], "Part").first();
        let picked = watch.and_then(|w| w.audio_stream.as_deref());
        let channels = part
            .into_iter()
            .flat_map(|p| array(p, "Stream"))
            .filter(|s| uint(s, "streamType") == Some(2))
            .find(|s| match picked {
                Some(id) => text(s, "id").as_deref() == Some(id),
                None => boolean(s, "selected") == Some(true),
            })
            .and_then(|s| uint(s, "channels"));
        let audio_codec = transcode::audio_codec(channels.unwrap_or(0));
        if let Some(watch) = watch
            && let Some(part) = part
            && let Err(e) = self.save_tracks(&location.id, part, watch)
        {
            log::warn!("{}: saving the tracks picked: {e}", self.name);
        }
        let endpoint = self.client()?;
        let request = |encoding: &str, codecs: &str| {
            let mut query = url::form_urlencoded::Serializer::new(String::new());
            query
                .append_pair("path", &format!("/library/metadata/{}", location.id))
                .append_pair("mediaIndex", &media_index.to_string())
                .append_pair("partIndex", "-1")
                .append_pair("protocol", "http")
                .append_pair("directPlay", "0")
                // Else an HEVC file could come as it is, not transcoded.
                .append_pair("directStream", "0")
                .append_pair(
                    "offset",
                    &if start.is_finite() {
                        start.max(0.0)
                    } else {
                        0.0
                    }
                    .to_string(),
                )
                .append_pair("videoResolution", &format!("{width}x{height}"))
                .append_pair("videoBitrate", &(bitrate / 1000).to_string())
                .append_pair("X-Plex-Client-Profile-Name", "Generic")
                .append_pair(
                    "X-Plex-Client-Profile-Extra",
                    &format!(
                        "add-transcode-target(type=videoProfile&context=streaming&protocol=http\
                         &container=mkv&videoCodec={codecs}&audioCodec={audio_codec}\
                         &subtitleCodec=srt)"
                    ),
                )
                .append_pair("session", encoding)
                .append_pair(
                    "X-Plex-Session-Identifier",
                    watch.map_or(encoding, |s| s.id.as_str()),
                );
            if let Some(watch) = watch {
                if let Some(audio) = &watch.audio_stream {
                    query.append_pair("audioStreamID", audio);
                }
                if let Some(subtitle) = &watch.subtitle_stream {
                    query.append_pair("subtitleStreamID", subtitle);
                    query.append_pair("subtitles", if subtitle == "0" { "none" } else { "burn" });
                }
            }
            query.finish()
        };
        let mut codecs = if self.hevc_fails.load(Ordering::Relaxed) {
            H264
        } else {
            HEVC_OR_H264
        };
        let (encoding, body) = loop {
            let encoding = crate::watch::session_id();
            if let Some(before) = lock(&self.encoding).replace(encoding.clone()) {
                stop(&endpoint.client, &endpoint.base, &before);
            }
            let (hevc, body) = self.start_encoding(&endpoint, &request(&encoding, codecs));
            match body {
                Ok(body) => break (encoding, body),
                Err(e) => {
                    stop(&endpoint.client, &endpoint.base, &encoding);
                    if !hevc || codecs == H264 {
                        return Err(e);
                    }
                    log::warn!(
                        "{}: transcoding to HEVC failed ({e}); asking for H.264",
                        self.name
                    );
                    self.hevc_fails.store(true, Ordering::Relaxed);
                    codecs = H264;
                }
            }
        };
        let active = self.encoding.clone();
        let title = format!("Plex {}", location.id);
        Ok(Streamed::wrap(
            body,
            title,
            Some(Box::new(move || {
                if lock(&active).as_deref() == Some(encoding.as_str()) {
                    *lock(&active) = None;
                }
                stop(&endpoint.client, &endpoint.base, &encoding);
            })),
        ))
    }
}

impl PlexSource {
    /// Starts the encode `query` asks for: whether it is to HEVC, and its
    /// stream once the first of it has come.
    fn start_encoding(
        &self,
        endpoint: &Endpoint,
        query: &str,
    ) -> (bool, Result<Box<dyn Read + Send>>) {
        let decision = match self.json(&format!("/video/:/transcode/universal/decision?{query}")) {
            Ok(v) => v,
            Err(e) => return (false, Err(e)),
        };
        let decision = super::container(&decision);
        let hevc = array(decision, "Metadata")
            .iter()
            .flat_map(|item| array(item, "Media"))
            .flat_map(|media| array(media, "Part"))
            .flat_map(|part| array(part, "Stream"))
            .any(|s| {
                uint(s, "streamType") == Some(1) && text(s, "codec").as_deref() == Some("hevc")
            });
        if num(decision, "generalDecisionCode").is_some_and(|n| n >= 2000.0) {
            let why = text(decision, "generalDecisionText")
                .unwrap_or_else(|| "Plex declined transcoding".into());
            return (hevc, Err(Error::Unsupported(why)));
        }
        let path = format!("/video/:/transcode/universal/start.mkv?{query}");
        let body = resource_url(&endpoint.base, &path).and_then(|url| {
            let mut body = endpoint.client.get_stream(&url)?;
            let mut first = vec![0; 64 << 10];
            let n = body.read(&mut first)?;
            if n == 0 {
                return Err(Error::parse("Plex transcode", "nothing came"));
            }
            first.truncate(n);
            Ok(Box::new(Cursor::new(first).chain(body)) as Box<dyn Read + Send>)
        });
        (hevc, body)
    }

    /// Saves the picked tracks as the server's own choice for the video. A
    /// transcode has the audio and burns in the subtitles saved there,
    /// whatever its address asks for; it only honours having no subtitles.
    fn save_tracks(&self, item: &str, part: &Value, watch: &WatchSession) -> Result<()> {
        let saved = |id: &str| {
            array(part, "Stream").iter().any(|s| {
                text(s, "id").as_deref() == Some(id) && boolean(s, "selected") == Some(true)
            })
        };
        let subtitle = watch.subtitle_stream.as_deref().filter(|id| *id != "0");
        let picks: Vec<_> = [
            ("audioStreamID", watch.audio_stream.as_deref()),
            ("subtitleStreamID", subtitle),
        ]
        .into_iter()
        .filter_map(|(key, id)| Some((key, id.filter(|id| !saved(id))?)))
        .collect();
        if picks.is_empty() {
            return Ok(());
        }
        let part = text(part, "id").ok_or_else(|| Error::parse("Plex part", "missing id"))?;
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.extend_pairs(picks).append_pair("allParts", "1");
        let path = format!(
            "/library/parts/{}?{}",
            encode_form_value(&part),
            query.finish()
        );
        self.request("PUT", &path, &[])?;
        lock(&self.metadata).remove(item);
        Ok(())
    }
}

fn stop(client: &crate::http::HttpClient, base: &str, id: &str) {
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("session", id);
    let url = format!("{base}/video/:/transcode/universal/stop?{}", query.finish());
    if let Err(e) = client
        .request("GET", &url, &[], None, 4096)
        .and_then(|r| r.error_for_status(&url))
    {
        log::debug!("stopping Plex encoding: {e}");
    }
}
