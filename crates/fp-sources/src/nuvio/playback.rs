//! Stream and subtitle choices from matching addons. Direct HTTP media uses
//! the existing ByteSource pipeline; playlist and external stream types are
//! reported as unsupported until tested with the Steam Frame decoder.

use std::collections::HashSet;
use std::sync::Arc;

use fp_core::source::{ByteSource, Entry, SubtitleFile};
use serde::{Deserialize, Serialize};
use url::Url;

use super::catalog::{Key, key, parse_key};
use super::{AddonStream, AddonSubtitle, NuvioSource};
use crate::Sidecars;
use crate::catalog::CatalogVersion;
use crate::error::{Error, Result};
use crate::http::{HttpClient, HttpOptions};
use crate::location;
use crate::watch::{WatchEvent, WatchKind, WatchSession};

struct Choice {
    id: String,
    addon: String,
    stream: AddonStream,
}

/// Addon results can change order between requests. Keep a selection tied to
/// its URL and request headers without exposing either in the UI identifier.
fn stream_id(addon: &str, stream: &AddonStream) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    stream.url.hash(&mut hash);
    stream.external_url.hash(&mut hash);
    stream.yt_id.hash(&mut hash);
    stream.behavior_hints.proxy_headers.request.hash(&mut hash);
    format!("{addon}:{:016x}", hash.finish())
}

#[derive(Serialize, Deserialize)]
struct WatchIdentity {
    content_id: String,
    content_type: String,
    video_id: String,
    season: Option<u32>,
    episode: Option<u32>,
}

fn media_url(stream: &AddonStream) -> Result<&str> {
    let Some(address) = stream.url.as_deref() else {
        let kind = if stream.external_url.is_some() {
            "external page"
        } else if stream.yt_id.is_some() {
            "YouTube"
        } else {
            "missing media URL"
        };
        return Err(Error::Unsupported(format!("Nuvio {kind} stream")));
    };
    let url =
        Url::parse(address).map_err(|_| Error::Unsupported("invalid Nuvio stream URL".into()))?;
    if url.scheme() == "magnet" {
        return Err(Error::Unsupported("Nuvio magnet stream".into()));
    }
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Unsupported(
            "Nuvio stream is not a direct HTTP media URL".into(),
        ));
    }
    let path = url.path().to_ascii_lowercase();
    if path.ends_with(".m3u8") {
        return Err(Error::Unsupported("Nuvio HLS playlist".into()));
    }
    if path.ends_with(".mpd") {
        return Err(Error::Unsupported("Nuvio DASH playlist".into()));
    }
    if path.ends_with(".torrent") {
        return Err(Error::Unsupported("Nuvio torrent file".into()));
    }
    Ok(address)
}

// Addons often advertise quality and language only in their display text.
fn stream_height(parts: &[Option<&str>]) -> Option<u32> {
    parts
        .iter()
        .flatten()
        .flat_map(|part| {
            part.split(|c: char| !c.is_ascii_alphanumeric())
                .filter_map(|word| {
                    let word = word.to_ascii_lowercase();
                    match word.as_str() {
                        "4k" | "uhd" => Some(2160),
                        "8k" => Some(4320),
                        "fullhd" | "fhd" => Some(1080),
                        _ => word
                            .strip_suffix('p')
                            .and_then(|n| n.parse::<u32>().ok())
                            .filter(|n| (240..=8640).contains(n)),
                    }
                })
        })
        .max()
}

fn stream_languages(parts: &[Option<&str>]) -> Vec<String> {
    let mut languages = Vec::new();
    for word in parts
        .iter()
        .flatten()
        .flat_map(|part| part.split(|c: char| !c.is_alphanumeric()))
    {
        // Two-letter words are ambiguous in release names.
        if word.len() < 3 {
            continue;
        }
        if let Some(code) = fp_core::language::Tag::parse(word).code
            && !languages.iter().any(|language| language == code)
        {
            languages.push(code.to_owned());
        }
    }
    languages
}

fn http_file(
    url: &str,
    headers: &std::collections::BTreeMap<String, String>,
) -> Result<Arc<dyn ByteSource>> {
    let client = if headers.is_empty() {
        HttpClient::new(HttpOptions::default(), None)
    } else {
        let headers = headers
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        HttpClient::new_with_headers(HttpOptions::default(), headers, url)
    };
    Ok(Arc::new(client.open(url)?))
}

impl NuvioSource {
    fn playback_identity(&self, location: &str) -> Result<(String, String, Option<String>)> {
        let decoded = location::decode(location)
            .filter(|l| l.source_id == self.id && l.kind == "nuvio")
            .ok_or_else(|| Error::NotFound("Nuvio media".into()))?;
        match parse_key(&decoded.key)? {
            Key::Content { content_type, id } if content_type == "movie" => {
                Ok((content_type, id, None))
            }
            Key::Episode { series, video } => Ok(("series".into(), video, Some(series))),
            _ => Err(Error::Unsupported("Nuvio item is not playable".into())),
        }
    }

    fn choices(
        &self,
        content_type: &str,
        video_id: &str,
        series: Option<&str>,
    ) -> Result<Vec<Choice>> {
        let addons = self.addons()?;
        let mut choices = Vec::new();
        if let Some(series) = series
            && let Ok(Key::Content { id, .. }) = parse_key(series)
            && let Ok(meta) = self.first_meta("series", &id)
            && let Some(video) = meta.videos.iter().find(|v| v.id == video_id)
        {
            for stream in video.streams.iter().cloned() {
                choices.push(Choice {
                    id: stream_id("embedded", &stream),
                    addon: "Nuvio".into(),
                    stream,
                });
            }
        }
        for addon in addons.iter() {
            let Ok(streams) = addon.streams(content_type, video_id) else {
                continue;
            };
            for stream in streams {
                choices.push(Choice {
                    id: stream_id(addon.id(), &stream),
                    addon: addon.name().into(),
                    stream,
                });
            }
        }
        Ok(choices)
    }

    pub(super) fn versions_for(
        &self,
        location: &str,
    ) -> Result<(Vec<CatalogVersion>, Option<String>)> {
        let (content_type, video, series) = self.playback_identity(location)?;
        let choices = self.choices(&content_type, &video, series.as_deref())?;
        let versions = choices
            .iter()
            .map(|choice| {
                let headline = choice
                    .stream
                    .name
                    .as_deref()
                    .or(choice.stream.title.as_deref())
                    .unwrap_or(&choice.addon);
                let details = [
                    choice.stream.title.as_deref(),
                    choice.stream.description.as_deref(),
                ]
                .into_iter()
                .flatten()
                .filter(|line| !line.trim().is_empty() && *line != headline)
                .collect::<Vec<_>>()
                .join("\n");
                let name = match media_url(&choice.stream) {
                    Ok(_) => format!("{} · {headline}", choice.addon),
                    Err(error) => format!("{} · {headline} ({error})", choice.addon),
                };
                CatalogVersion {
                    id: choice.id.clone(),
                    name,
                    description: (!details.is_empty()).then_some(details),
                    size: choice.stream.behavior_hints.video_size,
                    height: stream_height(&[
                        Some(headline),
                        choice.stream.title.as_deref(),
                        choice.stream.description.as_deref(),
                        choice.stream.behavior_hints.filename.as_deref(),
                    ]),
                    audio_languages: stream_languages(&[
                        Some(headline),
                        choice.stream.title.as_deref(),
                        choice.stream.description.as_deref(),
                        choice.stream.behavior_hints.filename.as_deref(),
                    ]),
                    unavailable: media_url(&choice.stream).is_err(),
                    ..Default::default()
                }
            })
            .collect();
        let selected = self
            .selected_versions
            .lock()
            .unwrap()
            .get(location)
            .cloned();
        Ok((versions, selected))
    }

    pub(super) fn open_resource(&self, location: &str) -> Result<Arc<dyn ByteSource>> {
        let decoded = location::decode(location)
            .filter(|l| l.source_id == self.id && l.kind == "nuvio")
            .ok_or_else(|| Error::NotFound("Nuvio resource".into()))?;
        if let Key::Subtitle {
            content_type,
            video,
            series,
            index,
        } = parse_key(&decoded.key)?
        {
            let subtitle = self
                .subtitle_choices(&content_type, &video, series.as_deref())?
                .into_iter()
                .nth(index)
                .ok_or_else(|| Error::NotFound("Nuvio subtitle".into()))?;
            let url = checked_http_url(&subtitle.url)?;
            return http_file(url, &subtitle.headers);
        }
        let (content_type, video, series) = self.playback_identity(location)?;
        let choices = self.choices(&content_type, &video, series.as_deref())?;
        let selected = self
            .selected_versions
            .lock()
            .unwrap()
            .get(location)
            .cloned();
        let choice = if let Some(id) = selected.as_deref() {
            choices
                .iter()
                .find(|c| c.id == id)
                .ok_or_else(|| Error::NotFound("selected Nuvio stream".into()))?
        } else {
            choices
                .iter()
                .find(|c| media_url(&c.stream).is_ok())
                .or_else(|| choices.first())
                .ok_or_else(|| Error::NotFound("Nuvio stream choice".into()))?
        };
        let url = media_url(&choice.stream)?;
        http_file(url, &choice.stream.behavior_hints.proxy_headers.request)
    }

    fn subtitle_choices(
        &self,
        content_type: &str,
        video: &str,
        series: Option<&str>,
    ) -> Result<Vec<AddonSubtitle>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let item_key = match series {
            Some(series) => key(Key::Episode {
                series: series.to_owned(),
                video: video.to_owned(),
            }),
            None => key(Key::Content {
                content_type: content_type.to_owned(),
                id: video.to_owned(),
            }),
        };
        let item_location = location::encode(&self.id, "nuvio", &item_key);
        let selected = self
            .selected_versions
            .lock()
            .unwrap()
            .get(&item_location)
            .cloned();
        let choices = self.choices(content_type, video, series)?;
        let choice = if let Some(id) = selected.as_deref() {
            Some(
                choices
                    .iter()
                    .find(|choice| choice.id == id)
                    .ok_or_else(|| Error::NotFound("selected Nuvio stream".into()))?,
            )
        } else {
            choices
                .iter()
                .find(|choice| media_url(&choice.stream).is_ok())
                .or_else(|| choices.first())
        };
        let mut extra = Vec::new();
        if let Some(choice) = choice {
            for subtitle in &choice.stream.subtitles {
                if seen.insert((subtitle.url.clone(), subtitle.lang.clone())) {
                    out.push(subtitle.clone());
                }
            }
            let hints = &choice.stream.behavior_hints;
            if let Some(hash) = &hints.video_hash {
                extra.push(("videoHash", hash.clone()));
            }
            if let Some(size) = hints.video_size {
                extra.push(("videoSize", size.to_string()));
            }
            if let Some(filename) = &hints.filename {
                extra.push(("filename", filename.clone()));
            }
        }
        for addon in self.addons()?.iter() {
            for subtitle in addon
                .subtitles(content_type, video, &extra)
                .unwrap_or_default()
            {
                if seen.insert((subtitle.url.clone(), subtitle.lang.clone())) {
                    out.push(subtitle);
                }
            }
        }
        Ok(out)
    }

    pub(super) fn subtitles_for(&self, video: &Entry) -> Result<Sidecars> {
        let (content_type, video_id, series) = self.playback_identity(&video.location)?;
        let subtitles = self.subtitle_choices(&content_type, &video_id, series.as_deref())?;
        Ok(Sidecars {
            scripts: Vec::new(),
            subtitles: subtitles
                .into_iter()
                .enumerate()
                .filter(|(_, sub)| checked_http_url(&sub.url).is_ok())
                .map(|(index, sub)| {
                    let id = key(Key::Subtitle {
                        content_type: content_type.clone(),
                        video: video_id.clone(),
                        series: series.clone(),
                        index,
                    });
                    SubtitleFile {
                        name: sub.label.clone().unwrap_or_else(|| sub.lang.clone()),
                        location: location::encode(&self.id, "nuvio", &id),
                        language: Some(sub.lang),
                        language_name: sub.label,
                        flags: Default::default(),
                    }
                })
                .collect(),
        })
    }

    pub(super) fn start_watch(&self, video: &Entry) -> Option<WatchSession> {
        let (content_type, video_id, series) = self.playback_identity(&video.location).ok()?;
        let (content_id, season, episode) = if let Some(series) = series {
            let Key::Content { id, .. } = parse_key(&series).ok()? else {
                return None;
            };
            let meta = self.first_meta("series", &id).ok()?;
            let selected = meta.videos.iter().find(|v| v.id == video_id)?;
            (id, Some(selected.season), Some(selected.episode))
        } else {
            (video_id.clone(), None, None)
        };
        let identity = WatchIdentity {
            content_id,
            content_type,
            video_id,
            season,
            episode,
        };
        let mut session = WatchSession::new(video.location.clone(), video.name.clone(), None);
        session.media_id = serde_json::to_string(&identity).ok();
        session.duration_ms = video
            .duration
            .map(|seconds| (seconds.max(0.0) * 1000.0) as u64);
        Some(session)
    }

    pub(super) fn push_watch(&self, session: &WatchSession, event: WatchEvent) -> Result<()> {
        if !matches!(
            event.kind,
            WatchKind::Tick | WatchKind::Pause | WatchKind::Seek | WatchKind::Stop
        ) {
            return Ok(());
        }
        let identity: WatchIdentity = serde_json::from_str(
            session
                .media_id
                .as_deref()
                .ok_or_else(|| Error::Config("missing Nuvio watch identity".into()))?,
        )?;
        let profile_id = self.state.lock().unwrap().config.profile_index;
        let position = (event.position.max(0.0) * 1000.0) as u64;
        let duration = session.duration_ms.unwrap_or(0);
        self.rpc(
            "sync_push_watch_progress",
            serde_json::json!({
                "p_profile_id": profile_id,
                "p_entries": [{
                    "content_id": identity.content_id,
                    "content_type": identity.content_type,
                    "video_id": identity.video_id,
                    "season": identity.season,
                    "episode": identity.episode,
                    "position": position,
                    "duration": duration,
                    "last_watched": fp_core::playback::now_ms(),
                }]
            }),
        )?;
        self.set_progress(
            &identity.content_type,
            &identity.content_id,
            identity.season,
            identity.episode,
            &identity.video_id,
            position,
            duration,
        );
        if duration >= 60_000 && (position as f64 / duration as f64) >= 0.9 {
            // Nuvio's progress RPC also adds watched history at 90%.
            self.set_watched(
                &identity.content_type,
                &identity.content_id,
                identity.season,
                identity.episode,
                true,
            );
        }
        Ok(())
    }
}

fn checked_http_url(address: &str) -> Result<&str> {
    let url =
        Url::parse(address).map_err(|_| Error::Unsupported("invalid Nuvio subtitle URL".into()))?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Unsupported(
            "Nuvio subtitle is not an HTTP URL".into(),
        ));
    }
    Ok(address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, resp, serve_bytes};

    #[test]
    fn series_episode_keeps_its_identity_and_combines_embedded_and_addon_streams() {
        use crate::catalog::Catalog;
        let addon = TestServer::start(|req| {
            let body = match req.path() {
                "/manifest.json" => {
                    serde_json::json!({"id":"test","name":"Test","version":"1","types":["series"],"resources":["meta","stream","subtitles"]})
                }
                "/meta/series/show.json" => serde_json::json!({"meta": {
                    "id":"show", "type":"series", "name":"Show",
                    "cast":["Alex Actor"], "director":"Dana Director",
                    "app_extras":{"certification":"TV-14",
                                  "cast":[{"name":"Alex Actor","character":"Guide","photo":"https://example.test/alex.jpg"}],
                                  "writers":[{"name":"Wren Writer"}]},
                    "trailers":[{"source":"abc123DEF_0","type":"Trailer"}],
                    "released":"2024-03-12", "country":"US", "language":"en",
                    "status":"Continuing",
                    "links":[{"name":"Official","category":"official","url":"https://example.test/show"}],
                    "videos":[
                        {"id":"show:1:1","title":"First","season":1,"episode":1},
                        {"id":"show:1:2","title":"Second","season":1,"episode":2,
                         "released":"2024-03-12T00:00:00Z","rating":8.4,
                         "streams":[{"url":"https://media.test/embedded.mp4"}]}
                    ]
                }}),
                "/stream/series/show%3A1%3A2.json" => {
                    serde_json::json!({"streams":[{
                        "url":"https://media.test/addon.mp4",
                        "name":"Test 4K",
                        "title":"Second.Release.mkv\nHEVC · HDR",
                        "description":"English audio"
                    }]})
                }
                "/subtitles/series/show%3A1%3A2.json" => {
                    serde_json::json!({"subtitles":[{"url":"https://media.test/sub.srt","lang":"eng"}]})
                }
                _ => return resp(404, "", &[]),
            };
            resp(200, body.to_string(), &[])
        });
        let config = crate::NuvioConfig {
            id: "test".into(),
            name: "Test".into(),
            email: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            profile_index: 0,
            profile_name: "Main".into(),
            skip_source_selection: false,
        };
        let source = NuvioSource::new(&config);
        *source.addons.lock().unwrap() = Some(Arc::new(vec![
            super::super::Addon::load(addon.url("/manifest.json")).unwrap(),
        ]));
        source.sync.lock().unwrap().ready_for_test();
        let series = key(Key::Content {
            content_type: "series".into(),
            id: "show".into(),
        });
        let details = source.item(&series).unwrap();
        assert_eq!(details.official_rating.as_deref(), Some("TV-14"));
        assert!(
            details
                .people
                .contains(&("Alex Actor".into(), "Actor".into()))
        );
        assert!(
            details
                .people
                .contains(&("Dana Director".into(), "Director".into()))
        );
        assert!(
            details
                .people
                .contains(&("Wren Writer".into(), "Writer".into()))
        );
        assert_eq!(details.cast_members[0].character.as_deref(), Some("Guide"));
        assert_eq!(
            details.cast_members[0].photo.as_deref(),
            Some("https://example.test/alex.jpg")
        );
        assert_eq!(
            details.trailer_url.as_deref(),
            Some("https://www.youtube.com/watch?v=abc123DEF_0")
        );
        assert!(details.details.contains(&("Country".into(), "US".into())));
        assert_eq!(
            details.links,
            vec![("Official".into(), "https://example.test/show".into())]
        );
        let episodes = source.episodes(&series, None).unwrap();
        assert_eq!(episodes.len(), 2);
        let second = &episodes[1];
        assert_eq!(second.year, Some(2024));
        assert_eq!(second.community_rating, Some(8.4));
        let (versions, _) = source.versions_for(&second.location).unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[1].name, "Test · Test 4K");
        assert_eq!(
            versions[1].description.as_deref(),
            Some("Second.Release.mkv\nHEVC · HDR\nEnglish audio")
        );
        let entry = second.to_entry();
        assert_eq!(source.subtitles_for(&entry).unwrap().subtitles.len(), 1);
        let session = source.start_watch(&entry).unwrap();
        let identity: WatchIdentity =
            serde_json::from_str(session.media_id.as_deref().unwrap()).unwrap();
        assert_eq!(identity.content_id, "show");
        assert_eq!(identity.video_id, "show:1:2");
        assert_eq!((identity.season, identity.episode), (Some(1), Some(2)));
        source.set_progress(
            "series",
            "show",
            Some(1),
            Some(1),
            "show:1:1",
            20_000,
            100_000,
        );
        let in_progress = source.next_up(Some(&series), 1).unwrap();
        assert_eq!(in_progress.len(), 1);
        assert_eq!(in_progress[0].name, "First");
        assert_eq!(in_progress[0].position, 20.0);
        source.set_progress("series", "show", Some(1), Some(1), "show:1:1", 0, 100_000);
        source.set_watched("series", "show", Some(1), Some(1), true);
        let next = source.next_up(Some(&series), 1).unwrap();
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].name, "Second");
        source.set_watched("series", "show", Some(1), Some(2), true);
        source.set_watched("series", "show", Some(1), Some(1), false);
        assert!(source.next_up(Some(&series), 1).unwrap().is_empty());
    }

    #[test]
    fn addon_choices_open_selected_stream_and_subtitle_with_headers() {
        let media = TestServer::start(|req| match req.path() {
            "/first.mp4" if req.header("Referer") == Some("first") => {
                serve_bytes(req, b"first", true)
            }
            "/second.mp4" if req.header("Referer") == Some("second") => {
                serve_bytes(req, b"second", true)
            }
            "/sub.srt" if req.header("X-Subtitle") == Some("yes") => {
                serve_bytes(req, b"subtitle", true)
            }
            _ => resp(403, "", &[]),
        });
        let base = media.base.clone();
        let requests = std::sync::atomic::AtomicUsize::new(0);
        let addon = TestServer::start(move |req| {
            let body = match req.path() {
                "/manifest.json" => {
                    serde_json::json!({"id":"test","name":"Test","version":"1","types":["movie"],"resources":["stream","subtitles"]})
                }
                "/stream/movie/tt1.json" => {
                    let mut streams = vec![
                        serde_json::json!({"url":format!("{base}/first.mp4"),
                            "subtitles":[{"url":format!("{base}/first.srt"),"lang":"eng"}],
                            "behaviorHints":{"proxyHeaders":{"request":{"Referer":"first"}}}}),
                        serde_json::json!({"url":format!("{base}/second.mp4"),
                            "behaviorHints":{"videoHash":"abc123","videoSize":123,
                                "filename":"Second Film.mkv",
                                "proxyHeaders":{"request":{"Referer":"second"}}}}),
                    ];
                    if requests.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0 {
                        streams.reverse();
                    }
                    serde_json::json!({"streams": streams})
                }
                "/subtitles/movie/tt1/videoHash=abc123&videoSize=123&filename=Second%20Film.mkv.json" =>
                {
                    serde_json::json!({"subtitles":[{"url":format!("{base}/sub.srt"),"lang":"eng","headers":{"X-Subtitle":"yes"}}]})
                }
                _ => return resp(404, "", &[]),
            };
            resp(200, body.to_string(), &[])
        });
        let config = crate::NuvioConfig {
            id: "test".into(),
            name: "Test".into(),
            email: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            profile_index: 0,
            profile_name: "Main".into(),
            skip_source_selection: false,
        };
        let source = NuvioSource::new(&config);
        *source.addons.lock().unwrap() = Some(Arc::new(vec![
            super::super::Addon::load(addon.url("/manifest.json")).unwrap(),
        ]));
        let location = location::encode(
            "test",
            "nuvio",
            &key(Key::Content {
                content_type: "movie".into(),
                id: "tt1".into(),
            }),
        );
        let (versions, _) = source.versions_for(&location).unwrap();
        assert_eq!(versions.len(), 2);
        source
            .selected_versions
            .lock()
            .unwrap()
            .insert(location.clone(), versions[1].id.clone());
        let mut buf = [0; 6];
        assert_eq!(
            source
                .open_resource(&location)
                .unwrap()
                .read_at(0, &mut buf)
                .unwrap(),
            6
        );
        assert_eq!(&buf, b"second");
        assert_eq!(
            source.subtitle_choices("movie", "tt1", None).unwrap().len(),
            1
        );
        let subtitle = location::encode(
            "test",
            "nuvio",
            &key(Key::Subtitle {
                content_type: "movie".into(),
                video: "tt1".into(),
                series: None,
                index: 0,
            }),
        );
        let mut buf = [0; 8];
        assert_eq!(
            source
                .open_resource(&subtitle)
                .unwrap()
                .read_at(0, &mut buf)
                .unwrap(),
            8
        );
        assert_eq!(&buf, b"subtitle");
    }

    #[test]
    fn direct_media_keeps_required_headers_for_range_reads() {
        let server = TestServer::start(|request| {
            if request.header("Referer") != Some("https://addon.test/") {
                return resp(403, "", &[]);
            }
            serve_bytes(request, b"media bytes", true)
        });
        let headers = std::collections::BTreeMap::from([(
            "Referer".to_string(),
            "https://addon.test/".to_string(),
        )]);
        let source = http_file(&server.url("/movie.mp4"), &headers).unwrap();
        let mut bytes = [0; 5];
        assert_eq!(source.read_at(0, &mut bytes).unwrap(), 5);
        assert_eq!(&bytes, b"media");
        assert!(
            server
                .requests()
                .iter()
                .all(|r| r.header("Referer") == Some("https://addon.test/"))
        );
    }

    #[test]
    fn playlist_and_torrent_streams_report_their_type() {
        let stream = |url: &str| AddonStream {
            url: Some(url.into()),
            external_url: None,
            yt_id: None,
            name: None,
            title: None,
            description: None,
            subtitles: Vec::new(),
            behavior_hints: Default::default(),
        };
        for (url, kind) in [
            ("https://media.test/film.m3u8", "HLS"),
            ("https://media.test/film.mpd", "DASH"),
            ("magnet:?xt=urn:btih:123", "magnet"),
            ("https://media.test/film.torrent", "torrent"),
        ] {
            assert!(
                media_url(&stream(url))
                    .unwrap_err()
                    .to_string()
                    .contains(kind)
            );
        }
    }
}
