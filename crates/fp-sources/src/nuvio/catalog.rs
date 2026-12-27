//! Maps Nuvio HTTP addon catalogs and metadata into FramePlayerX's catalog.

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Addon, AddonCatalog, AddonMeta, AddonVideo, NuvioSource};
use crate::catalog::{
    Catalog, CatalogCapabilities, CatalogCastMember, CatalogFacets, CatalogHome, CatalogItem,
    CatalogKind, CatalogPage, CatalogQuery,
};
use crate::error::{Error, Result};
use crate::location;

// Search is shown as a complete result page, not an export of every title in
// every addon. Keeping this bounded prevents one slow or unusually large addon
// from making the normal search feel stuck.
const SEARCH_RESULT_LIMIT: usize = 200;
const MAX_PARALLEL_CATALOGS: usize = 8;

/// Runs independent addon catalog requests with a small ordered worker pool.
fn parallel_map<T, R>(items: &[T], operation: impl Fn(&T) -> R + Sync) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    let next = AtomicUsize::new(0);
    let results = Mutex::new(
        std::iter::repeat_with(|| None)
            .take(items.len())
            .collect::<Vec<Option<R>>>(),
    );
    std::thread::scope(|scope| {
        for _ in 0..items.len().min(MAX_PARALLEL_CATALOGS) {
            let next = &next;
            let results = &results;
            let operation = &operation;
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = operation(item);
                    results.lock().unwrap()[index] = Some(result);
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|result| result.expect("each catalog job has one worker"))
        .collect()
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Key {
    Saved,
    Collection {
        id: String,
    },
    CollectionFolder {
        collection: String,
        folder: String,
    },
    Catalog {
        addon: usize,
        catalog: usize,
    },
    Content {
        content_type: String,
        id: String,
    },
    Season {
        series: String,
        number: u32,
    },
    Episode {
        series: String,
        video: String,
    },
    Subtitle {
        content_type: String,
        video: String,
        series: Option<String>,
        index: usize,
    },
}

pub(super) fn key(value: Key) -> String {
    serde_json::to_string(&value).expect("Nuvio key has serializable fields")
}

pub(super) fn parse_key(value: &str) -> Result<Key> {
    serde_json::from_str(value).map_err(|_| Error::NotFound("Nuvio catalog item".into()))
}

fn seconds(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    if let Some(number) = value.as_f64() {
        return Some(number);
    }
    let text = value.as_str()?.trim();
    if let Some(minutes) = text.strip_suffix(" min") {
        return minutes.parse::<f64>().ok().map(|m| m * 60.0);
    }
    text.parse().ok()
}

fn year(value: Option<&str>) -> Option<i32> {
    value?.get(..4)?.parse().ok()
}

fn rating(value: Option<&Value>) -> Option<f32> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .filter(|rating| (0.0..=10.0).contains(rating))
        .map(|rating| rating as f32)
}

fn names(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => text
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        Some(Value::Array(values)) => values.iter().flat_map(|value| names(Some(value))).collect(),
        Some(Value::Object(value)) => value
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn people(meta: &AddonMeta) -> Vec<(String, String)> {
    let mut people = Vec::new();
    for (value, role) in [
        (meta.cast.as_ref(), "Actor"),
        (meta.director.as_ref(), "Director"),
        (meta.writer.as_ref(), "Writer"),
    ] {
        people.extend(names(value).into_iter().map(|name| (name, role.into())));
    }
    if let Some(extras) = &meta.app_extras {
        for (field, role) in [
            ("cast", "Actor"),
            ("directors", "Director"),
            ("writers", "Writer"),
        ] {
            for name in names(extras.get(field)) {
                if !people
                    .iter()
                    .any(|(existing, existing_role)| existing == &name && existing_role == role)
                {
                    people.push((name, role.into()));
                }
            }
        }
    }
    people
}

fn cast_members(meta: &AddonMeta) -> Vec<CatalogCastMember> {
    let mut members = Vec::new();
    for source in [
        meta.app_extras.as_ref().and_then(|v| v.get("cast")),
        meta.cast.as_ref(),
    ] {
        let Some(Value::Array(cast)) = source else {
            continue;
        };
        for person in cast {
            let (name, character, photo) = match person {
                Value::String(name) => (name.as_str(), None, None),
                Value::Object(fields) => {
                    let Some(name) = fields.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    (
                        name,
                        fields.get("character").and_then(Value::as_str),
                        fields.get("photo").and_then(Value::as_str),
                    )
                }
                _ => continue,
            };
            if name.trim().is_empty() || members.iter().any(|p: &CatalogCastMember| p.name == name)
            {
                continue;
            }
            members.push(CatalogCastMember {
                name: name.to_owned(),
                character: character.map(str::to_owned),
                photo: photo.map(str::to_owned),
            });
        }
    }
    members
}

fn trailer_url(meta: &AddonMeta) -> Option<String> {
    meta.trailers.iter().find_map(|trailer| {
        let id = trailer.get("source")?.as_str()?;
        if id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            Some(format!("https://www.youtube.com/watch?v={id}"))
        } else {
            None
        }
    })
}

fn details(meta: &AddonMeta) -> Vec<(String, String)> {
    [
        ("Released", meta.released.as_deref()),
        ("Country", meta.country.as_deref()),
        ("Language", meta.language.as_deref()),
        ("Status", meta.status.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, value)| {
        value
            .filter(|value| !value.trim().is_empty())
            .map(|value| (label.to_owned(), value.to_owned()))
    })
    .collect()
}

fn links(meta: &AddonMeta) -> Vec<(String, String)> {
    meta.links
        .iter()
        .filter_map(|link| {
            let name = link.get("name")?.as_str()?.trim();
            let url = link.get("url")?.as_str()?;
            let parsed = url::Url::parse(url).ok()?;
            if name.is_empty() || !matches!(parsed.scheme(), "http" | "https") {
                return None;
            }
            Some((name.to_owned(), url.to_owned()))
        })
        .collect()
}

impl NuvioSource {
    fn collection_parent(&self, id: &str, title: &str) -> CatalogItem {
        let key = key(Key::Collection { id: id.into() });
        CatalogItem {
            id: key.clone(),
            name: title.into(),
            kind: CatalogKind::Library,
            location: location::encode(&self.id, "nuvio", &key),
            ..Default::default()
        }
    }

    fn collection_folder(
        &self,
        collection: &str,
        folder: &super::collections::Folder,
    ) -> CatalogItem {
        let id = key(Key::CollectionFolder {
            collection: collection.into(),
            folder: folder.id.clone(),
        });
        CatalogItem {
            id: id.clone(),
            name: folder.title.clone(),
            kind: CatalogKind::Folder,
            poster: folder.cover_image_url.clone(),
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        }
    }

    fn saved_parent(&self) -> CatalogItem {
        let id = key(Key::Saved);
        CatalogItem {
            id: id.clone(),
            name: "My Nuvio Library".into(),
            kind: CatalogKind::Library,
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        }
    }

    fn map_saved(&self, row: &Value) -> Option<CatalogItem> {
        let content_type = row.get("content_type")?.as_str()?;
        let content_id = row.get("content_id")?.as_str()?;
        let kind = match content_type {
            "movie" => CatalogKind::Movie,
            "series" => CatalogKind::Series,
            _ => CatalogKind::Video,
        };
        let name = row
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(content_id)
            .to_owned();
        let id = key(Key::Content {
            content_type: content_type.into(),
            id: content_id.into(),
        });
        Some(CatalogItem {
            id: id.clone(),
            name,
            kind,
            overview: row
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned),
            year: year(row.get("release_info").and_then(Value::as_str)),
            genres: row
                .get("genres")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            poster: row.get("poster").and_then(Value::as_str).map(str::to_owned),
            backdrop: row
                .get("background")
                .and_then(Value::as_str)
                .map(str::to_owned),
            favorite: true,
            played: self.watched(content_type, content_id, None, None),
            position: self
                .resume_ms(content_id)
                .map_or(0.0, |(ms, _)| ms as f64 / 1000.0),
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        })
    }

    fn map_meta(&self, meta: &AddonMeta) -> Option<CatalogItem> {
        let kind = match meta.content_type.as_str() {
            "movie" => CatalogKind::Movie,
            "series" => CatalogKind::Series,
            _ => CatalogKind::Video,
        };
        let id = key(Key::Content {
            content_type: meta.content_type.clone(),
            id: meta.id.clone(),
        });
        let favorite = self.saved(&meta.content_type, &meta.id);
        let played = self.watched(&meta.content_type, &meta.id, None, None);
        let position = self
            .resume_ms(&meta.id)
            .map_or(0.0, |(ms, _)| ms as f64 / 1000.0);
        Some(CatalogItem {
            id: id.clone(),
            name: meta.name.clone(),
            kind,
            overview: meta.description.clone(),
            year: year(meta.release_info.as_deref()).or_else(|| year(meta.released.as_deref())),
            runtime: seconds(meta.runtime.as_ref()),
            community_rating: rating(meta.imdb_rating.as_ref()),
            official_rating: meta
                .app_extras
                .as_ref()
                .and_then(|extras| extras.get("certification"))
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(str::to_owned),
            genres: meta.genres.clone(),
            people: people(meta),
            cast_members: cast_members(meta),
            trailer_url: trailer_url(meta),
            details: details(meta),
            links: links(meta),
            favorite,
            played,
            position,
            poster: meta.poster.clone(),
            landscape: meta.landscape_poster.clone(),
            backdrop: meta.background.clone(),
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        })
    }

    fn catalog_parent(&self, addon: usize, catalog: usize, item: &AddonCatalog) -> CatalogItem {
        let id = key(Key::Catalog { addon, catalog });
        CatalogItem {
            id: id.clone(),
            name: item.name.clone(),
            kind: CatalogKind::Library,
            collection_type: Some(item.content_type.clone()),
            genres: item
                .extra
                .iter()
                .filter(|e| e.name == "genre")
                .flat_map(|e| e.options.clone())
                .collect(),
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        }
    }

    pub(super) fn first_meta(&self, content_type: &str, id: &str) -> Result<AddonMeta> {
        let addons = self.addons()?;
        for addon in addons.iter() {
            if let Ok(Some(meta)) = addon.meta(content_type, id) {
                return Ok(meta);
            }
        }
        Err(Error::NotFound(format!("Nuvio {content_type} {id}")))
    }

    fn episodes_for(&self, series: &str) -> Result<Vec<CatalogItem>> {
        let Key::Content { content_type, id } = parse_key(series)? else {
            return Err(Error::NotFound("Nuvio series".into()));
        };
        if content_type != "series" {
            return Err(Error::NotFound("Nuvio series".into()));
        }
        let meta = self.first_meta("series", &id)?;
        let mut episodes: Vec<_> = meta
            .videos
            .iter()
            .filter(|v| v.available)
            .map(|v| self.map_video(series, &meta, v))
            .collect();
        episodes.sort_by_key(|v| (v.parent_index, v.index));
        Ok(episodes)
    }

    fn map_video(&self, series: &str, meta: &AddonMeta, video: &AddonVideo) -> CatalogItem {
        let id = key(Key::Episode {
            series: series.into(),
            video: video.id.clone(),
        });
        let season = key(Key::Season {
            series: series.into(),
            number: video.season,
        });
        let progress_key = format!("{}_s{}e{}", meta.id, video.season, video.episode);
        let position = self
            .resume_ms(&progress_key)
            .map_or(0.0, |(ms, _)| ms as f64 / 1000.0);
        CatalogItem {
            id: id.clone(),
            name: video.title.clone(),
            kind: CatalogKind::Episode,
            series_id: Some(series.into()),
            series_name: Some(meta.name.clone()),
            season_id: Some(season),
            index: Some(video.episode),
            parent_index: Some(video.season),
            overview: video.overview.clone(),
            poster: video.thumbnail.clone(),
            runtime: seconds(video.runtime.as_ref()),
            year: year(video.released.as_deref()),
            community_rating: rating(video.rating.as_ref()),
            position,
            played: self.watched("series", &meta.id, Some(video.season), Some(video.episode)),
            location: location::encode(&self.id, "nuvio", &id),
            ..Default::default()
        }
    }

    fn catalog_items(
        &self,
        addon: &Addon,
        catalog: &AddonCatalog,
        search: Option<&str>,
        genre: Option<&str>,
        start: usize,
    ) -> Result<(Vec<CatalogItem>, usize)> {
        let metas = addon.catalog(catalog, search, genre, start)?;
        let count = metas.len();
        let mut seen = HashSet::new();
        let items = metas
            .iter()
            .filter_map(|m| self.map_meta(m))
            .filter(|item| seen.insert(item.id.clone()))
            .collect();
        Ok((items, count))
    }

    fn search_catalog(
        &self,
        addon: &Addon,
        catalog: &AddonCatalog,
        text: &str,
        limit: usize,
        generation: &AtomicU64,
        request_generation: u64,
    ) -> Vec<CatalogItem> {
        let genres: Vec<Option<&str>> = match catalog
            .extra
            .iter()
            .find(|e| e.name == "genre" && e.required)
        {
            Some(extra) if !extra.options.is_empty() => {
                extra.options.iter().map(|g| Some(g.as_str())).collect()
            }
            // A required extra without options is still searchable; there is
            // no valid value to send, so let the addon choose its default.
            Some(_) | None => vec![None],
        };
        let paginated = catalog.extra.iter().any(|e| e.name == "skip");
        let mut results = Vec::new();
        let mut seen = HashSet::new();
        for genre in genres {
            if generation.load(Ordering::Relaxed) != request_generation {
                break;
            }
            let mut start = 0usize;
            let mut page_seen = HashSet::new();
            while generation.load(Ordering::Relaxed) == request_generation {
                let Ok((items, count)) =
                    self.catalog_items(addon, catalog, Some(text), genre, start)
                else {
                    break;
                };
                let mut progressed = false;
                for item in items {
                    progressed |= page_seen.insert(item.id.clone());
                    if seen.insert(item.id.clone()) {
                        results.push(item);
                        if results.len() >= limit {
                            return results;
                        }
                    }
                }
                // Some addons advertise skip but return the first page again.
                if !paginated || count == 0 || !progressed {
                    break;
                }
                start = start.saturating_add(count);
            }
        }
        results
    }

    fn resume_item(&self, row: &Value) -> Option<CatalogItem> {
        let content_id = row.get("content_id").and_then(Value::as_str)?;
        let item = match row.get("content_type").and_then(Value::as_str) {
            Some("movie") => self
                .first_meta("movie", content_id)
                .ok()
                .and_then(|meta| self.map_meta(&meta)),
            Some("series") => {
                let video_id = row.get("video_id").and_then(Value::as_str);
                self.first_meta("series", content_id).ok().and_then(|meta| {
                    let video = meta
                        .videos
                        .iter()
                        .find(|video| Some(video.id.as_str()) == video_id)?;
                    let series = key(Key::Content {
                        content_type: "series".into(),
                        id: content_id.into(),
                    });
                    Some(self.map_video(&series, &meta, video))
                })
            }
            _ => None,
        }?;
        let mut item = item;
        if item.runtime.is_none() {
            item.runtime = row
                .get("duration")
                .and_then(Value::as_u64)
                .map(|ms| ms as f64 / 1000.0);
        }
        Some(item)
    }
}

impl Catalog for NuvioSource {
    fn capabilities(&self) -> CatalogCapabilities {
        CatalogCapabilities {
            favorites: true,
            widths: &[],
            people: false,
            tags: false,
        }
    }

    fn home(&self) -> Result<CatalogHome> {
        let started = std::time::Instant::now();
        self.refresh_sync()?;
        let addons = self.addons()?;
        let hidden = self.hidden_home_catalogs().unwrap_or_default();
        let mut home = CatalogHome::default();
        let saved = self.saved_parent();
        let saved_items: Vec<_> = self
            .library_rows()
            .iter()
            .filter_map(|row| self.map_saved(row))
            .collect();
        home.libraries.push(saved.clone());
        home.latest.push((saved, saved_items));
        let progress = self
            .progress_rows()
            .into_iter()
            .take(12)
            .collect::<Vec<_>>();
        let resume = std::thread::scope(|scope| {
            progress
                .iter()
                .map(|row| scope.spawn(|| self.resume_item(row)))
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|job| job.join().ok().flatten())
                .collect::<Vec<_>>()
        });
        home.resume.extend(resume);
        home.next_up = self.next_up(None, 12)?;
        for collection in self.collections()? {
            let parent = self.collection_parent(&collection.id, &collection.title);
            let folders = collection
                .folders
                .iter()
                .map(|folder| self.collection_folder(&collection.id, folder))
                .collect();
            home.libraries.push(parent.clone());
            home.latest.push((parent, folders));
        }
        let mut home_catalogs = Vec::new();
        for (a, addon) in addons.iter().enumerate() {
            for (c, catalog) in addon.catalogs().iter().enumerate() {
                if catalog
                    .extra
                    .iter()
                    .any(|e| e.required && e.name != "genre")
                {
                    continue;
                }
                home.libraries.push(self.catalog_parent(a, c, catalog));
                if catalog.extra.iter().any(|e| e.required)
                    || !catalog.show_in_home
                    || hidden.contains(&catalog.id)
                    || hidden.contains(&format!("{}:{}", addon.id(), catalog.id))
                {
                    continue;
                }
                home_catalogs.push((a, c, addon, catalog));
            }
        }
        let results = parallel_map(&home_catalogs, |job| {
            self.catalog_items(job.2, job.3, None, None, 0)
        });
        for ((a, c, _, catalog), result) in home_catalogs.iter().zip(results) {
            let parent = self.catalog_parent(*a, *c, catalog);
            let items = result.ok().map(|(items, _)| items).unwrap_or_default();
            home.latest.push((parent, items));
        }
        log::info!(
            "Nuvio home loaded {} sections in {:.2} s",
            home.latest.len(),
            started.elapsed().as_secs_f32()
        );
        Ok(home)
    }

    fn search_all(&self, text: &str) -> Result<Vec<(&'static str, Vec<CatalogItem>)>> {
        self.search(text, SEARCH_RESULT_LIMIT)
    }

    fn search(&self, text: &str, limit: usize) -> Result<Vec<(&'static str, Vec<CatalogItem>)>> {
        let request_generation = self
            .search_generation
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        if text.trim().is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let addons = self.addons()?;
        let jobs: Vec<_> = addons
            .iter()
            .flat_map(|addon| {
                addon
                    .catalogs()
                    .iter()
                    .filter(|catalog| {
                        catalog.extra.iter().any(|e| e.name == "search")
                            && !catalog
                                .extra
                                .iter()
                                .any(|e| e.required && e.name != "search" && e.name != "genre")
                    })
                    .map(move |catalog| (addon, catalog))
            })
            .collect();
        let responses = parallel_map(&jobs, |job| {
            self.search_catalog(
                job.0,
                job.1,
                text,
                limit,
                &self.search_generation,
                request_generation,
            )
        });
        let mut results = Vec::new();
        let mut seen = HashSet::new();
        'catalogs: for items in responses {
            for item in items {
                if seen.insert(item.id.clone()) {
                    results.push(item);
                    if results.len() >= limit {
                        break 'catalogs;
                    }
                }
            }
        }
        Ok(group_search_results(results))
    }

    fn items(&self, query: &CatalogQuery) -> Result<CatalogPage> {
        if !query.ids.is_empty() {
            let items = query
                .ids
                .iter()
                .filter_map(|id| self.item(id).ok())
                .collect();
            return Ok(CatalogPage {
                next_start: None,
                items,
                total: query.ids.len(),
            });
        }
        let Some(parent) = query.parent.as_deref() else {
            return Ok(CatalogPage::default());
        };
        if matches!(parse_key(parent)?, Key::Saved) {
            self.refresh_sync()?;
            let items: Vec<_> = self
                .library_rows()
                .iter()
                .filter_map(|row| self.map_saved(row))
                .filter(|item| {
                    query.search.is_empty()
                        || item
                            .name
                            .to_lowercase()
                            .contains(&query.search.to_lowercase())
                })
                .collect();
            let total = items.len();
            return Ok(CatalogPage {
                next_start: None,
                items: items
                    .into_iter()
                    .skip(query.start)
                    .take(query.limit)
                    .collect(),
                total,
            });
        }
        if let Key::Collection { id } = parse_key(parent)? {
            let collection = self
                .collections()?
                .into_iter()
                .find(|c| c.id == id)
                .ok_or_else(|| Error::NotFound("Nuvio collection".into()))?;
            let items: Vec<_> = collection
                .folders
                .iter()
                .map(|folder| self.collection_folder(&id, folder))
                .filter(|item| {
                    item.name
                        .to_lowercase()
                        .contains(&query.search.to_lowercase())
                })
                .collect();
            let total = items.len();
            return Ok(CatalogPage {
                next_start: None,
                items: items
                    .into_iter()
                    .skip(query.start)
                    .take(query.limit)
                    .collect(),
                total,
            });
        }
        if let Key::CollectionFolder { collection, folder } = parse_key(parent)? {
            let collection = self
                .collections()?
                .into_iter()
                .find(|c| c.id == collection)
                .ok_or_else(|| Error::NotFound("Nuvio collection".into()))?;
            let folder = collection
                .folders
                .iter()
                .find(|f| f.id == folder)
                .ok_or_else(|| Error::NotFound("Nuvio collection folder".into()))?;
            let addons = self.addons()?;
            let items: Vec<_> = folder
                .catalog_sources
                .iter()
                .filter_map(|source| {
                    addons
                        .iter()
                        .enumerate()
                        .find(|(_, addon)| addon.id() == source.addon_id)
                        .and_then(|(addon_index, addon)| {
                            addon
                                .catalogs()
                                .iter()
                                .enumerate()
                                .find(|(_, catalog)| {
                                    catalog.id == source.catalog_id
                                        && catalog.content_type == source.content_type
                                })
                                .map(|(catalog_index, catalog)| {
                                    self.catalog_parent(addon_index, catalog_index, catalog)
                                })
                        })
                })
                .filter(|item| {
                    item.name
                        .to_lowercase()
                        .contains(&query.search.to_lowercase())
                })
                .collect();
            let total = items.len();
            return Ok(CatalogPage {
                next_start: None,
                items: items
                    .into_iter()
                    .skip(query.start)
                    .take(query.limit)
                    .collect(),
                total,
            });
        }
        let Key::Catalog { addon, catalog } = parse_key(parent)? else {
            return Err(Error::NotFound("Nuvio catalog".into()));
        };
        let addons = self.addons()?;
        let addon = addons
            .get(addon)
            .ok_or_else(|| Error::NotFound("Nuvio addon".into()))?;
        let catalog = addon
            .catalogs()
            .get(catalog)
            .ok_or_else(|| Error::NotFound("Nuvio catalog".into()))?;
        let supports_search = catalog.extra.iter().any(|e| e.name == "search");
        let search = (supports_search && !query.search.is_empty()).then_some(query.search.as_str());
        let genre = query.genres.first().map(String::as_str).or_else(|| {
            catalog
                .extra
                .iter()
                .find(|e| e.name == "genre" && e.required)
                .and_then(|e| e.options.first())
                .map(String::as_str)
        });
        let paginated = catalog.extra.iter().any(|e| e.name == "skip");
        let local_search = !supports_search && !query.search.is_empty();
        let needle = query.search.to_lowercase();
        let mut start = query.start;
        let mut seen = HashSet::new();
        let (items, count) = loop {
            let (mut items, count) = self.catalog_items(addon, catalog, search, genre, start)?;
            if !local_search {
                break (items, count);
            }
            // Scan past pages without matches, advancing by the raw result count.
            let mut progressed = false;
            for item in &items {
                progressed |= seen.insert(item.id.clone());
            }
            items.retain(|item| item.name.to_lowercase().contains(&needle));
            if !items.is_empty() || !paginated || count == 0 || !progressed {
                break (items, if progressed { count } else { 0 });
            }
            start = start.saturating_add(count);
        };
        // Addons may return fewer items than our requested page size. Keep
        // asking until they return an empty page, advancing by raw results.
        let more = paginated && count > 0;
        let next_start = more.then_some(start.saturating_add(count));
        let total = start + items.len() + usize::from(more);
        Ok(CatalogPage {
            items,
            total,
            next_start,
        })
    }

    fn shuffled(&self, query: &CatalogQuery) -> Result<Vec<String>> {
        Ok(self.items(query)?.items.into_iter().map(|i| i.id).collect())
    }

    fn facets(&self, query: &CatalogQuery) -> Result<CatalogFacets> {
        let Some(parent) = query.parent.as_deref() else {
            return Ok(CatalogFacets::default());
        };
        let Key::Catalog { addon, catalog } = parse_key(parent)? else {
            return Ok(CatalogFacets::default());
        };
        let addons = self.addons()?;
        let Some(catalog) = addons.get(addon).and_then(|a| a.catalogs().get(catalog)) else {
            return Ok(CatalogFacets::default());
        };
        Ok(CatalogFacets {
            genres: catalog
                .extra
                .iter()
                .filter(|e| e.name == "genre")
                .flat_map(|e| e.options.clone())
                .collect(),
            ..Default::default()
        })
    }

    fn item(&self, id: &str) -> Result<CatalogItem> {
        self.refresh_sync()?;
        match parse_key(id)? {
            Key::Saved => Ok(self.saved_parent()),
            Key::Collection { id } => self
                .collections()?
                .into_iter()
                .find(|c| c.id == id)
                .map(|c| self.collection_parent(&c.id, &c.title))
                .ok_or_else(|| Error::NotFound("Nuvio collection".into())),
            Key::CollectionFolder { collection, folder } => self
                .collections()?
                .into_iter()
                .find(|c| c.id == collection)
                .and_then(|c| {
                    c.folders
                        .into_iter()
                        .find(|f| f.id == folder)
                        .map(|f| self.collection_folder(&collection, &f))
                })
                .ok_or_else(|| Error::NotFound("Nuvio collection folder".into())),
            Key::Content {
                content_type,
                id: content_id,
            } => {
                let meta = self.first_meta(&content_type, &content_id)?;
                let mut item = self
                    .map_meta(&meta)
                    .ok_or_else(|| Error::NotFound("Nuvio metadata".into()))?;
                if item.kind.playable()
                    && let Ok((versions, selected)) = self.versions_for(&item.location)
                {
                    item.versions = versions;
                    item.version = selected;
                }
                Ok(item)
            }
            Key::Episode { series, video } => {
                let mut item = self.episodes_for(&series)?.into_iter()
                .find(|e| matches!(parse_key(&e.id), Ok(Key::Episode { video: id, .. }) if id == video))
                .ok_or_else(|| Error::NotFound("Nuvio episode".into()))?;
                if let Ok((versions, selected)) = self.versions_for(&item.location) {
                    item.versions = versions;
                    item.version = selected;
                }
                Ok(item)
            }
            Key::Season { series, number } => self
                .seasons(&series)?
                .into_iter()
                .find(|s| s.index == Some(number))
                .ok_or_else(|| Error::NotFound("Nuvio season".into())),
            Key::Catalog { addon, catalog } => {
                let addons = self.addons()?;
                let cat = addons
                    .get(addon)
                    .and_then(|a| a.catalogs().get(catalog))
                    .ok_or_else(|| Error::NotFound("Nuvio catalog".into()))?;
                Ok(self.catalog_parent(addon, catalog, cat))
            }
            Key::Subtitle { .. } => Err(Error::NotFound("Nuvio subtitle".into())),
        }
    }

    fn seasons(&self, series: &str) -> Result<Vec<CatalogItem>> {
        let episodes = self.episodes_for(series)?;
        let mut seasons = BTreeMap::<u32, usize>::new();
        for episode in &episodes {
            *seasons
                .entry(episode.parent_index.unwrap_or(0))
                .or_default() += 1;
        }
        Ok(seasons
            .into_iter()
            .map(|(number, count)| {
                let id = key(Key::Season {
                    series: series.into(),
                    number,
                });
                CatalogItem {
                    id: id.clone(),
                    name: format!("Season {number}"),
                    kind: CatalogKind::Season,
                    series_id: Some(series.into()),
                    index: Some(number),
                    child_count: Some(count as u32),
                    location: location::encode(&self.id, "nuvio", &id),
                    ..Default::default()
                }
            })
            .collect())
    }

    fn next_up(&self, series: Option<&str>, limit: usize) -> Result<Vec<CatalogItem>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        self.refresh_sync()?;
        let wanted = match series {
            Some(id) => match parse_key(id)? {
                Key::Content { content_type, id } if content_type == "series" => Some(id),
                _ => return Ok(Vec::new()),
            },
            None => None,
        };
        let progress = self.progress_rows();
        if let Some(id) = wanted.as_deref()
            && progress.iter().any(|row| {
                row.get("content_type").and_then(Value::as_str) == Some("series")
                    && row.get("content_id").and_then(Value::as_str) == Some(id)
            })
            && let Ok(meta) = self.first_meta("series", id)
        {
            for row in progress.iter().filter(|row| {
                row.get("content_type").and_then(Value::as_str) == Some("series")
                    && row.get("content_id").and_then(Value::as_str) == Some(id)
            }) {
                let video_id = row.get("video_id").and_then(Value::as_str);
                let season = row.get("season").and_then(Value::as_u64);
                let episode = row.get("episode").and_then(Value::as_u64);
                if let Some(video) = meta.videos.iter().find(|video| {
                    video.available
                        && (video_id == Some(video.id.as_str())
                            || (season == Some(u64::from(video.season))
                                && episode == Some(u64::from(video.episode))))
                }) {
                    let series_key = key(Key::Content {
                        content_type: "series".into(),
                        id: id.to_owned(),
                    });
                    return Ok(vec![self.map_video(&series_key, &meta, video)]);
                }
            }
        }
        let mut seen = HashSet::new();
        let continuing: HashSet<String> = if series.is_none() {
            progress
                .iter()
                .filter(|row| row.get("content_type").and_then(Value::as_str) == Some("series"))
                .filter_map(|row| {
                    row.get("content_id")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect()
        } else {
            HashSet::new()
        };
        let mut candidates = Vec::new();
        for row in self.history_rows() {
            if row.get("content_type").and_then(Value::as_str) != Some("series") {
                continue;
            }
            let Some(id) = row.get("content_id").and_then(Value::as_str) else {
                continue;
            };
            let (Some(season), Some(episode)) = (
                row.get("season").and_then(Value::as_u64),
                row.get("episode").and_then(Value::as_u64),
            ) else {
                continue;
            };
            if continuing.contains(id) {
                continue;
            }
            if wanted.as_deref().is_some_and(|w| w != id) || !seen.insert(id.to_string()) {
                continue;
            }
            candidates.push((id.to_owned(), season, episode));
        }
        let metas = std::thread::scope(|scope| {
            candidates
                .iter()
                .map(|(id, _, _)| scope.spawn(|| self.first_meta("series", id)))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|job| job.join().ok().and_then(Result::ok))
                .collect::<Vec<_>>()
        });
        let mut next = Vec::new();
        for ((id, season, episode), meta) in candidates.into_iter().zip(metas) {
            if next.len() >= limit {
                break;
            }
            let Some(meta) = meta else {
                continue;
            };
            let series_key = key(Key::Content {
                content_type: "series".into(),
                id: id.clone(),
            });
            let mut videos: Vec<_> = meta.videos.iter().filter(|v| v.available).collect();
            videos.sort_by_key(|v| (v.season, v.episode));
            if let Some(video) = videos.into_iter().find(|v| {
                (u64::from(v.season), u64::from(v.episode)) > (season, episode)
                    && !self.watched("series", &id, Some(v.season), Some(v.episode))
            }) {
                next.push(self.map_video(&series_key, &meta, video));
            }
        }
        Ok(next)
    }

    fn episodes(&self, series: &str, season: Option<&str>) -> Result<Vec<CatalogItem>> {
        let mut episodes = self.episodes_for(series)?;
        if let Some(season) = season {
            let Key::Season {
                series: owner,
                number,
            } = parse_key(season)?
            else {
                return Err(Error::NotFound("Nuvio season".into()));
            };
            if owner != series {
                return Err(Error::NotFound("Nuvio season".into()));
            }
            episodes.retain(|e| e.parent_index == Some(number));
        }
        Ok(episodes)
    }

    fn set_played(&self, id: &str, played: bool) -> Result<()> {
        let (content_id, content_type, season, episode, title) = match parse_key(id)? {
            Key::Content { content_type, id } if content_type == "movie" => {
                let title = self.first_meta("movie", &id)?.name;
                (id, content_type, None, None, title)
            }
            Key::Episode { series, video } => {
                let Key::Content { id, .. } = parse_key(&series)? else {
                    return Err(Error::NotFound("Nuvio series".into()));
                };
                let meta = self.first_meta("series", &id)?;
                let episode = meta
                    .videos
                    .iter()
                    .find(|v| v.id == video)
                    .ok_or_else(|| Error::NotFound("Nuvio episode".into()))?;
                (
                    id,
                    "series".into(),
                    Some(episode.season),
                    Some(episode.episode),
                    format!("{} - {}", meta.name, episode.title),
                )
            }
            _ => {
                return Err(Error::Unsupported(
                    "marking a whole Nuvio series watched".into(),
                ));
            }
        };
        let profile_id = self.state.lock().unwrap().config.profile_index;
        if played {
            self.rpc(
                "sync_push_watched_items",
                serde_json::json!({
                    "p_profile_id": profile_id,
                    "p_items": [{ "content_id": content_id, "content_type": content_type,
                        "season": season, "episode": episode, "title": title,
                        "watched_at": fp_core::playback::now_ms() }]
                }),
            )?;
        } else {
            self.rpc(
                "sync_delete_watched_items",
                serde_json::json!({
                    "p_profile_id": profile_id,
                    "p_keys": [{ "content_id": content_id, "season": season, "episode": episode }]
                }),
            )?;
        }
        self.set_watched(&content_type, &content_id, season, episode, played);
        Ok(())
    }

    fn set_favorite(&self, id: &str, favorite: bool) -> Result<()> {
        let Key::Content {
            content_type,
            id: content_id,
        } = parse_key(id)?
        else {
            return Err(Error::Unsupported("saving a Nuvio episode".into()));
        };
        let profile_id = self.state.lock().unwrap().config.profile_index;
        let saved_row = if favorite {
            let meta = self.first_meta(&content_type, &content_id)?;
            let rating = meta.imdb_rating.as_ref().and_then(|value| {
                value
                    .as_f64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            });
            let row = serde_json::json!({
                "content_id": meta.id, "content_type": meta.content_type,
                "name": meta.name, "poster": meta.poster,
                "background": meta.background, "description": meta.description,
                "release_info": meta.release_info, "genres": meta.genres,
                "imdb_rating": rating,
                "added_at": fp_core::playback::now_ms(),
            });
            self.rpc(
                "sync_push_library_items",
                serde_json::json!({
                    "p_profile_id": profile_id,
                    "p_items": [row.clone()]
                }),
            )?;
            Some(row)
        } else {
            self.rpc(
                "sync_delete_library_items",
                serde_json::json!({
                    "p_profile_id": profile_id,
                    "p_keys": [{ "content_id": content_id, "content_type": content_type }]
                }),
            )?;
            None
        };
        self.set_saved(&content_type, &content_id, saved_row);
        Ok(())
    }
    fn set_version(&self, location: &str, version: Option<&str>) {
        let mut selected = self.selected_versions.lock().unwrap();
        if let Some(version) = version {
            selected.insert(location.to_string(), version.to_string());
        } else {
            selected.remove(location);
        }
    }
    fn id_of(&self, location: &str) -> Option<String> {
        let decoded = location::decode(location)?;
        (decoded.source_id == self.id && decoded.kind == "nuvio").then_some(decoded.key)
    }
}

fn group_search_results(items: Vec<CatalogItem>) -> Vec<(&'static str, Vec<CatalogItem>)> {
    let mut movies = Vec::new();
    let mut series = Vec::new();
    let mut collections = Vec::new();
    let mut videos = Vec::new();
    for item in items {
        match item.kind {
            CatalogKind::Movie => movies.push(item),
            CatalogKind::Series | CatalogKind::Season | CatalogKind::Episode => series.push(item),
            CatalogKind::BoxSet | CatalogKind::Folder | CatalogKind::Library => {
                collections.push(item);
            }
            _ => videos.push(item),
        }
    }
    [
        ("Movies", movies),
        ("Series", series),
        ("Collections", collections),
        ("Videos", videos),
    ]
    .into_iter()
    .filter(|(_, items)| !items.is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, resp};
    use std::sync::Arc;

    #[test]
    fn catalog_worker_pool_is_bounded_and_keeps_result_order() {
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let jobs = (0..32).collect::<Vec<_>>();
        let results = parallel_map(&jobs, |job| {
            let now = active.fetch_add(1, Ordering::Relaxed) + 1;
            peak.fetch_max(now, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(2));
            active.fetch_sub(1, Ordering::Relaxed);
            job * 2
        });
        assert!(peak.load(Ordering::Relaxed) <= MAX_PARALLEL_CATALOGS);
        assert_eq!(results, (0..32).map(|job| job * 2).collect::<Vec<_>>());
    }

    #[test]
    fn global_search_keeps_content_types_in_stable_rows() {
        let results = group_search_results(vec![
            CatalogItem {
                id: "show-1".into(),
                kind: CatalogKind::Series,
                ..Default::default()
            },
            CatalogItem {
                id: "movie-1".into(),
                kind: CatalogKind::Movie,
                ..Default::default()
            },
            CatalogItem {
                id: "collection-1".into(),
                kind: CatalogKind::BoxSet,
                ..Default::default()
            },
            CatalogItem {
                id: "movie-2".into(),
                kind: CatalogKind::Movie,
                ..Default::default()
            },
        ]);
        assert_eq!(
            results.iter().map(|(title, _)| *title).collect::<Vec<_>>(),
            ["Movies", "Series", "Collections"]
        );
        assert_eq!(
            results[0]
                .1
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["movie-1", "movie-2"]
        );
        assert_eq!(results[1].1[0].id, "show-1");
        assert_eq!(results[2].1[0].id, "collection-1");
    }

    #[test]
    fn searches_all_pages_and_filters_within_a_category() {
        let server = TestServer::start(|req| {
            let path = req.path();
            if path == "/manifest.json" {
                return resp(
                    200,
                    serde_json::json!({
                        "id":"test","name":"Test","version":"1",
                        "types":["movie"],"resources":["catalog"],
                        "catalogs":[
                            {"type":"movie","id":"search","name":"Search",
                             "extra":[{"name":"search"},{"name":"genre"},{"name":"skip"}]},
                            {"type":"movie","id":"local","name":"Local",
                             "extra":[{"name":"genre"},{"name":"skip"}]}
                        ]
                    })
                    .to_string(),
                    &[],
                );
            }
            let start = if path.contains("skip=60") {
                60
            } else if path.contains("skip=30") {
                30
            } else if path.contains("skip=2") {
                2
            } else if path.contains("skip=") {
                90
            } else {
                0
            };
            let items: Vec<_> = if path.starts_with("/catalog/movie/search/") && start < 75 {
                (start..(start + 30).min(75)).map(|i| {
                    serde_json::json!({"id":format!("m{i}"),"type":"movie","name":format!("Movie {i}")})
                }).collect()
            } else if path.starts_with("/catalog/movie/local/") && start < 2 {
                vec![
                    serde_json::json!({"id":"other","type":"movie","name":"Other"}),
                    serde_json::json!({"id":"other2","type":"movie","name":"Other 2"}),
                ]
            } else if path.starts_with("/catalog/movie/local/") && start == 2 {
                vec![serde_json::json!({"id":"target","type":"movie","name":"Target"})]
            } else {
                Vec::new()
            };
            resp(200, serde_json::json!({"metas":items}).to_string(), &[])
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
            Addon::load(server.url("/manifest.json")).unwrap(),
        ]));
        let results = source.search_all("Movie").unwrap();
        assert_eq!(results[0].1.len(), 75);
        let page = source
            .items(&CatalogQuery {
                parent: Some(key(Key::Catalog {
                    addon: 0,
                    catalog: 1,
                })),
                search: "target".into(),
                genres: vec!["Drama".into()],
                ..Default::default()
            })
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].name, "Target");
        assert!(
            server
                .requests()
                .iter()
                .any(|r| r.path().contains("genre=Drama&skip=2"))
        );
    }

    #[test]
    fn superseded_search_stops_before_requesting_another_page() {
        let generation = Arc::new(AtomicU64::new(7));
        let server_generation = generation.clone();
        let server = TestServer::start(move |req| {
            if req.path() == "/manifest.json" {
                return resp(
                    200,
                    serde_json::json!({
                        "id":"test","name":"Test","version":"1",
                        "types":["movie"],"resources":["catalog"],
                        "catalogs":[{"type":"movie","id":"search","name":"Search",
                            "extra":[{"name":"search"},{"name":"skip"}]}]
                    })
                    .to_string(),
                    &[],
                );
            }
            server_generation.store(8, Ordering::Relaxed);
            resp(
                200,
                serde_json::json!({
                    "metas": (0..30).map(|i| serde_json::json!({
                        "id": format!("m{i}"), "type":"movie", "name":format!("Movie {i}")
                    })).collect::<Vec<_>>()
                })
                .to_string(),
                &[],
            )
        });
        let addon = Addon::load(server.url("/manifest.json")).unwrap();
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
        let results =
            source.search_catalog(&addon, &addon.catalogs()[0], "movie", 200, &generation, 7);
        assert_eq!(results.len(), 30);
        assert_eq!(
            server.count(|request| request.path().starts_with("/catalog/")),
            1
        );
    }
}
