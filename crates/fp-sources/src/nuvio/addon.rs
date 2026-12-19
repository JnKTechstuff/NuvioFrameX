//! HTTP addon protocol. Paths are constructed from encoded segments and keep
//! the installed manifest URL's query string on every resource request.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use url::Url;

use crate::error::{Error, Result};
use crate::http::{HttpClient, HttpOptions};
use crate::urlutil::encode_segment;

const MAX_JSON: u64 = 4 * 1024 * 1024;

#[derive(Clone, Deserialize)]
pub struct AddonCatalog {
    pub id: String,
    #[serde(rename = "type")]
    pub content_type: String,
    pub name: String,
    #[serde(default)]
    pub extra: Vec<Extra>,
    #[serde(rename = "pageSize")]
    pub page_size: Option<usize>,
    #[serde(rename = "showInHome", default = "enabled")]
    pub show_in_home: bool,
}

#[derive(Clone, Deserialize)]
pub struct Extra {
    pub name: String,
    #[serde(rename = "isRequired", default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct AddonMeta {
    pub id: String,
    #[serde(rename = "type")]
    pub content_type: String,
    pub name: String,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(rename = "landscapePoster", default)]
    pub landscape_poster: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "releaseInfo", default)]
    pub release_info: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub runtime: Option<Value>,
    #[serde(rename = "imdbRating", default)]
    pub imdb_rating: Option<Value>,
    #[serde(default)]
    pub cast: Option<Value>,
    #[serde(default)]
    pub director: Option<Value>,
    #[serde(default)]
    pub writer: Option<Value>,
    #[serde(default)]
    pub app_extras: Option<Value>,
    #[serde(default)]
    pub trailers: Vec<Value>,
    #[serde(default)]
    pub released: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub links: Vec<Value>,
    #[serde(skip)]
    pub videos: Vec<AddonVideo>,
}

#[derive(Clone, Deserialize)]
pub struct AddonVideo {
    pub id: String,
    pub title: String,
    pub season: u32,
    pub episode: u32,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub runtime: Option<Value>,
    #[serde(default)]
    pub released: Option<String>,
    #[serde(default)]
    pub rating: Option<Value>,
    #[serde(default = "enabled")]
    pub available: bool,
    #[serde(default)]
    pub streams: Vec<AddonStream>,
}

#[derive(Clone, Deserialize)]
pub struct AddonSubtitle {
    pub url: String,
    pub lang: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize)]
pub struct AddonStream {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(rename = "externalUrl", default)]
    pub external_url: Option<String>,
    #[serde(rename = "ytId", default)]
    pub yt_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub subtitles: Vec<AddonSubtitle>,
    #[serde(rename = "behaviorHints", default)]
    pub behavior_hints: StreamHints,
}

#[derive(Clone, Default, Deserialize)]
pub struct StreamHints {
    #[serde(rename = "proxyHeaders", default)]
    pub proxy_headers: ProxyHeaders,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(rename = "videoSize", default)]
    pub video_size: Option<u64>,
    #[serde(rename = "videoHash", default)]
    pub video_hash: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
pub struct ProxyHeaders {
    #[serde(default)]
    pub request: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    types: Vec<String>,
    #[serde(rename = "idPrefixes", default)]
    id_prefixes: Vec<String>,
    resources: Vec<Resource>,
    #[serde(default)]
    catalogs: Vec<AddonCatalog>,
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Resource {
    Name(String),
    Detail {
        name: String,
        types: Option<Vec<String>>,
        #[serde(rename = "idPrefixes")]
        id_prefixes: Option<Vec<String>>,
    },
}

fn enabled() -> bool {
    true
}

/// One enabled installed addon and its last fetched manifest.
pub struct Addon {
    origin: String,
    base_path: String,
    query: Option<String>,
    manifest: Manifest,
    /// Reuse the agent so catalogue and metadata requests keep their TLS
    /// connections alive.
    http: HttpClient,
}

impl Addon {
    pub fn load(manifest_url: String) -> Result<Self> {
        let url = Url::parse(&manifest_url)
            .map_err(|_| Error::Config("invalid Nuvio addon URL".into()))?;
        if !matches!(url.scheme(), "https" | "http")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || !url.path().ends_with("/manifest.json")
        {
            return Err(Error::Config("invalid Nuvio addon manifest URL".into()));
        }
        let http = HttpClient::new(HttpOptions::default(), None);
        let bytes = http.get_bytes(url.as_str(), MAX_JSON)?;
        let manifest: Manifest = serde_json::from_slice(&bytes)?;
        if manifest.id.is_empty() || manifest.name.is_empty() || manifest.version.is_empty() {
            return Err(Error::parse("Nuvio addon manifest", "missing identity"));
        }
        let query = url.query().map(str::to_string);
        let base_path = url.path().trim_end_matches("/manifest.json").to_string();
        Ok(Self {
            origin: url.origin().ascii_serialization(),
            base_path,
            query,
            manifest,
            http,
        })
    }

    pub fn name(&self) -> &str {
        &self.manifest.name
    }
    pub fn id(&self) -> &str {
        &self.manifest.id
    }
    pub fn catalogs(&self) -> &[AddonCatalog] {
        &self.manifest.catalogs
    }

    pub fn matches(&self, resource: &str, content_type: &str, id: &str) -> bool {
        self.manifest.resources.iter().any(|entry| {
            let (name, types, prefixes) = match entry {
                Resource::Name(name) => (
                    name.as_str(),
                    &self.manifest.types,
                    &self.manifest.id_prefixes,
                ),
                Resource::Detail {
                    name,
                    types,
                    id_prefixes,
                } => (
                    name.as_str(),
                    types.as_ref().unwrap_or(&self.manifest.types),
                    id_prefixes.as_ref().unwrap_or(&self.manifest.id_prefixes),
                ),
            };
            name == resource
                && types.iter().any(|t| t == content_type)
                && (resource == "catalog"
                    || prefixes.is_empty()
                    || prefixes.iter().any(|p| id.starts_with(p)))
        })
    }

    fn resource_url(
        &self,
        resource: &str,
        content_type: &str,
        id: &str,
        extra: &[(&str, String)],
    ) -> String {
        let mut path = self.base_path.trim_end_matches('/').to_string();
        path.push('/');
        path.push_str(resource);
        path.push('/');
        path.push_str(&encode_segment(content_type));
        path.push('/');
        path.push_str(&encode_segment(id));
        if !extra.is_empty() {
            path.push('/');
            path.push_str(
                &extra
                    .iter()
                    .map(|(name, value)| format!("{name}={}", encode_segment(value)))
                    .collect::<Vec<_>>()
                    .join("&"),
            );
        }
        path.push_str(".json");
        // set_path would escape percent signs a second time. Use the URL's
        // verified origin and the already encoded path directly.
        let mut out = format!("{}{path}", self.origin);
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        out
    }

    fn json(
        &self,
        resource: &str,
        content_type: &str,
        id: &str,
        extra: &[(&str, String)],
    ) -> Result<Value> {
        let url = self.resource_url(resource, content_type, id, extra);
        let bytes = self.http.get_bytes(&url, MAX_JSON)?;
        serde_json::from_slice(&bytes).map_err(Into::into)
    }

    pub fn catalog(
        &self,
        catalog: &AddonCatalog,
        search: Option<&str>,
        genre: Option<&str>,
        skip: usize,
    ) -> Result<Vec<AddonMeta>> {
        if !self.matches("catalog", &catalog.content_type, &catalog.id) {
            return Ok(Vec::new());
        }
        let mut extra = Vec::new();
        if let Some(search) = search {
            if !catalog.extra.iter().any(|e| e.name == "search") {
                return Ok(Vec::new());
            }
            extra.push(("search", search.to_string()));
        }
        if let Some(genre) = genre {
            if !catalog.extra.iter().any(|e| e.name == "genre") {
                return Ok(Vec::new());
            }
            extra.push(("genre", genre.to_string()));
        }
        if skip > 0 {
            if !catalog.extra.iter().any(|e| e.name == "skip") {
                return Ok(Vec::new());
            }
            extra.push(("skip", skip.to_string()));
        }
        let json = self.json("catalog", &catalog.content_type, &catalog.id, &extra)?;
        Ok(json
            .get("metas")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .filter(|m: &AddonMeta| !m.id.is_empty() && !m.name.is_empty())
            .collect())
    }

    pub fn meta(&self, content_type: &str, id: &str) -> Result<Option<AddonMeta>> {
        if !self.matches("meta", content_type, id) {
            return Ok(None);
        }
        let json = self.json("meta", content_type, id, &[])?;
        let Some(value) = json.get("meta") else {
            return Ok(None);
        };
        let Ok(mut meta) = serde_json::from_value::<AddonMeta>(value.clone()) else {
            return Ok(None);
        };
        if meta.id != id || meta.content_type != content_type || meta.name.is_empty() {
            return Ok(None);
        }
        meta.videos = value
            .get("videos")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect();
        Ok(Some(meta))
    }

    pub fn streams(&self, content_type: &str, video_id: &str) -> Result<Vec<AddonStream>> {
        if !self.matches("stream", content_type, video_id) {
            return Ok(Vec::new());
        }
        let json = self.json("stream", content_type, video_id, &[])?;
        Ok(json
            .get("streams")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect())
    }

    pub fn subtitles(
        &self,
        content_type: &str,
        video_id: &str,
        extra: &[(&str, String)],
    ) -> Result<Vec<AddonSubtitle>> {
        if !self.matches("subtitles", content_type, video_id) {
            return Ok(Vec::new());
        }
        let json = self.json("subtitles", content_type, video_id, extra)?;
        Ok(json
            .get("subtitles")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, resp};

    #[test]
    fn matching_uses_resource_overrides() {
        let manifest: Manifest = serde_json::from_str(
            r#"{
            "id":"test","name":"Test","version":"1","types":["movie"],
            "resources":["catalog",{"name":"meta","types":["series"],"idPrefixes":["tt"]}]
        }"#,
        )
        .unwrap();
        let addon = Addon {
            origin: "https://addon.test".into(),
            base_path: "/config".into(),
            query: Some("lang=en".into()),
            manifest,
            http: HttpClient::new(HttpOptions::default(), None),
        };
        assert!(addon.matches("catalog", "movie", "x"));
        assert!(addon.matches("meta", "series", "tt123"));
        assert!(!addon.matches("meta", "movie", "tt123"));
        assert!(!addon.matches("meta", "series", "nm123"));
        assert_eq!(
            addon.resource_url("meta", "series", "tt:1:3", &[]),
            "https://addon.test/config/meta/series/tt%3A1%3A3.json?lang=en"
        );
    }

    #[test]
    fn configured_addon_requests_encode_ids_and_parse_responses() {
        let server = TestServer::start(|request| {
            let body = match request.path() {
                "/configured/manifest.json" => {
                    r#"{"id":"test","name":"Test","version":"1","types":["series"],"idPrefixes":["tt"],"resources":["catalog","meta","stream","subtitles"],"catalogs":[{"type":"series","id":"shows","name":"Shows","extra":[{"name":"search"},{"name":"skip"}]}]}"#
                }
                "/configured/catalog/series/shows/search=night%20sky&skip=2.json" => {
                    r#"{"metas":[{"id":"tt:1","type":"series","name":"Show"}]}"#
                }
                "/configured/meta/series/tt%3A1.json" => {
                    r#"{"meta":{"id":"tt:1","type":"series","name":"Show","videos":[{"id":"tt:1:3","title":"Third","season":1,"episode":3}]}}"#
                }
                "/configured/stream/series/tt%3A1%3A3.json" => {
                    r#"{"streams":[{"url":"https://media.test/film.mp4","behaviorHints":{"proxyHeaders":{"request":{"Referer":"https://addon.test/"}}}}]}"#
                }
                "/configured/subtitles/series/tt%3A1%3A3.json" => {
                    r#"{"subtitles":[{"url":"https://media.test/sub.srt","lang":"eng","headers":{"X-Subtitle":"yes"}}]}"#
                }
                _ => return resp(404, "", &[]),
            };
            resp(200, body, &[])
        });
        let addon = Addon::load(server.url("/configured/manifest.json?lang=en")).unwrap();
        assert_eq!(
            addon
                .catalog(&addon.catalogs()[0], Some("night sky"), None, 2)
                .unwrap()[0]
                .id,
            "tt:1"
        );
        assert_eq!(
            addon.meta("series", "tt:1").unwrap().unwrap().videos[0].episode,
            3
        );
        assert_eq!(
            addon.streams("series", "tt:1:3").unwrap()[0]
                .behavior_hints
                .proxy_headers
                .request["Referer"],
            "https://addon.test/"
        );
        assert_eq!(
            addon.subtitles("series", "tt:1:3", &[]).unwrap()[0].headers["X-Subtitle"],
            "yes"
        );
        assert!(
            server
                .requests()
                .iter()
                .all(|r| r.url.ends_with("?lang=en"))
        );
    }
}
