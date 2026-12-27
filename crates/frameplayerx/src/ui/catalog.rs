//! A media-server catalog: the server's libraries and rows of what to watch
//! next, poster grids the server searches, sorts, shuffles and filters
//! (genres, decades, resolution, studios, tags), series with their seasons
//! and episodes, and details pages. Watched marks, resume points and
//! favourites are the server's own.

use super::page::{self, Card};
use super::theme::{self, Weight};
use super::widgets::{self, Kind, Tip};
use super::{Action, Browse, View, fmt_time, icons};
use crate::playback::OpenRequest;
use egui::{Align2, Color32, RichText, Sense, Vec2};
use fp_sources::{
    Catalog, CatalogCapabilities, CatalogFacets, CatalogFilter, CatalogHome, CatalogItem,
    CatalogKind, CatalogPage, CatalogQuery, CatalogSort, CatalogVideoType, CatalogWidth,
};
use std::time::{Duration, Instant};

/// Typing rests this long before a search goes to the server.
const SEARCH_DELAY: Duration = Duration::from_millis(600);
/// Items per page of a grid.
const PAGE: usize = 60;
/// The names of the widths the Resolution filter keeps.
const RESOLUTIONS: [(CatalogWidth, &str); 5] = [
    (CatalogWidth::Sd, "SD"),
    (CatalogWidth::AtLeast(1280), "HD"),
    (CatalogWidth::AtLeast(3840), "4K"),
    (CatalogWidth::AtLeast(5760), "6K"),
    (CatalogWidth::AtLeast(7680), "8K"),
];
/// Height of the banners of series and details pages.
const BANNER: f32 = 320.0;

/// The pages open on a server, the one shown last.
pub struct CatalogView {
    pub pages: Vec<Page>,
    pub pre_show_count: u8,
}

pub struct Page {
    /// The page's identity; its facets use it independently of data loads.
    pub seq: u64,
    /// Only the latest listing/search/details request can update the page.
    pub(super) request_seq: Option<u64>,
    pub loading: bool,
    pub error: Option<String>,
    pub body: Body,
}

pub enum Body {
    /// Libraries and rows of what to watch.
    Home {
        home: Option<CatalogHome>,
        search: String,
        /// When the search text last changed.
        typed: Option<Instant>,
    },
    /// What a search of the server found, a row per kind (films, series,
    /// collections, other videos), as Jellyfin shows it.
    Search {
        /// The search field, in the header.
        search: String,
        typed: Option<Instant>,
        /// What the results are for.
        asked: String,
        results: Vec<(&'static str, Vec<CatalogItem>)>,
    },
    /// A library, collection or folder, a page at a time.
    Grid(Box<Grid>),
    Series {
        series: Box<CatalogItem>,
        seasons: Vec<CatalogItem>,
        season: Option<String>,
        episodes: Vec<CatalogItem>,
        selected_episode: Option<String>,
        next_up: Option<Box<CatalogItem>>,
    },
    /// A film, episode or video.
    Item { item: Box<CatalogItem> },
    /// Stream choices shown after Play on Nuvio details.
    SourceChoices {
        item: Box<CatalogItem>,
        provider: Option<String>,
    },
    /// The server's Folders library, in the folder browser other sources
    /// get: `name` is the library's.
    Folders { name: String, browse: Box<Browse> },
}

/// A library, collection or folder, a page at a time.
pub struct Grid {
    pub title: String,
    pub query: CatalogQuery,
    pub items: Vec<CatalogItem>,
    pub total: usize,
    /// Server offset for a paginated addon listing.
    pub next_start: Option<usize>,
    pub typed: Option<Instant>,
    /// Every item of a shuffle, in its order, which its pages follow.
    pub order: Option<Vec<String>>,
    pub facets: Facets,
    pub filters_open: bool,
    /// How the drawer's long sections are narrowed, by title.
    pub lists: std::collections::HashMap<&'static str, page::ListState>,
    /// The tags the page is for ("Tagged ..."), which are not filters.
    pub base_tags: Vec<String>,
    /// Sorted or filtered anew: the grid goes back to its top.
    pub to_top: bool,
}

/// A grid's genres, years, studios and tags, asked for when its Filters
/// drawer first opens.
pub enum Facets {
    Unasked,
    Asked,
    Got(CatalogFacets),
    Failed(String),
}

/// One filter that is on, as its chip under the sorts names it.
enum On {
    Genre(String),
    Decade(i32),
    Width(CatalogWidth),
    Type(CatalogVideoType),
    Studio(String),
    Tag(String),
}

impl Grid {
    fn new(title: String, query: CatalogQuery) -> Grid {
        Grid {
            title,
            base_tags: query.tags.clone(),
            query,
            items: Vec::new(),
            total: 0,
            next_start: None,
            typed: None,
            order: None,
            facets: Facets::Unasked,
            filters_open: false,
            lists: Default::default(),
            to_top: false,
        }
    }

    fn on(&self) -> Vec<On> {
        let q = &self.query;
        let mut on: Vec<On> = q.genres.iter().cloned().map(On::Genre).collect();
        on.extend(decades_on(&q.years).into_iter().map(On::Decade));
        on.extend(q.width.map(On::Width));
        on.extend(q.video_types.iter().copied().map(On::Type));
        on.extend(q.studios.iter().cloned().map(On::Studio));
        on.extend(
            q.tags
                .iter()
                .filter(|t| !self.base_tags.contains(t))
                .cloned()
                .map(On::Tag),
        );
        on
    }

    /// The chips of the filters that are on.
    fn labels(&self) -> Vec<String> {
        self.on()
            .into_iter()
            .map(|o| match o {
                On::Genre(g) => tr!("filter-on-genre", genre = g),
                On::Decade(d) => tr!("filter-decade", decade = d),
                On::Width(CatalogWidth::Sd) => "SD".to_string(),
                On::Width(w) => tr!("filter-width-and-up", width = width_label(w)),
                On::Type(t) => type_label(t).to_string(),
                On::Studio(s) => tr!("filter-on-studio", studio = s),
                On::Tag(t) => tr!("filter-on-tag", tag = t),
            })
            .collect()
    }

    /// Takes off the filter of chip `i` (see [`Grid::labels`]).
    fn take_off(&mut self, i: usize) {
        let on = self.on().into_iter().nth(i);
        let q = &mut self.query;
        match on {
            Some(On::Genre(g)) => q.genres.retain(|x| *x != g),
            Some(On::Decade(d)) => q.years.retain(|y| !(d..d + 10).contains(y)),
            Some(On::Width(_)) => q.width = None,
            Some(On::Type(t)) => q.video_types.retain(|x| *x != t),
            Some(On::Studio(s)) => q.studios.retain(|x| *x != s),
            Some(On::Tag(t)) => q.tags.retain(|x| *x != t),
            None => {}
        }
    }

    fn clear_filters(&mut self) {
        let q = &mut self.query;
        q.genres.clear();
        q.years.clear();
        q.width = None;
        q.video_types.clear();
        q.studios.clear();
        q.tags.retain(|t| self.base_tags.contains(t));
    }

    /// A changed filter/search/sort starts a new listing, including a new
    /// shuffle snapshot; old page IDs must not leak into a later refresh.
    fn restart(&mut self) -> CatalogQuery {
        self.query.start = 0;
        self.query.limit = PAGE;
        self.query.ids.clear();
        self.order = None;
        self.to_top = true;
        self.query.clone()
    }

    /// Choosing another action this frame must leave an unsent facets
    /// request eligible for the next frame.
    fn unasked_facets(&self) -> Option<CatalogQuery> {
        matches!(self.facets, Facets::Unasked).then(|| self.query.clone())
    }

    /// The next page: of a shuffle, its next items by id.
    fn next_page(&self) -> CatalogQuery {
        let start = self.next_start.unwrap_or(self.items.len());
        let ids = self
            .order
            .as_ref()
            .map(|o| o.iter().skip(start).take(PAGE).cloned().collect())
            .unwrap_or_default();
        CatalogQuery {
            start,
            limit: PAGE,
            ids,
            ..self.query.clone()
        }
    }
}

/// The decades `years` make, newest first.
fn decades(years: &[i32]) -> Vec<i32> {
    let mut d: Vec<i32> = years.iter().map(|y| y - y.rem_euclid(10)).collect();
    d.sort_unstable_by(|a, b| b.cmp(a));
    d.dedup();
    d
}

/// The decades a query keeps whole (the Released filter adds and takes
/// off a decade's ten years).
fn decades_on(years: &[i32]) -> Vec<i32> {
    decades(years)
        .into_iter()
        .filter(|d| (*d..*d + 10).all(|y| years.contains(&y)))
        .collect()
}

fn type_label(t: CatalogVideoType) -> &'static str {
    match t {
        CatalogVideoType::ThreeD => "3D",
        CatalogVideoType::Dvd => "DVD",
        CatalogVideoType::BluRay => "Blu-ray",
        CatalogVideoType::Iso => "ISO",
    }
}

fn width_label(w: CatalogWidth) -> &'static str {
    RESOLUTIONS
        .iter()
        .find(|(x, _)| *x == w)
        .map_or("", |(_, label)| label)
}

/// What to ask a server for.
#[derive(Clone, Debug)]
pub enum Load {
    Home,
    /// The titles matching the text.
    Search(String),
    /// A page of a listing; past the first it adds to what is shown. A
    /// shuffle's first asks for its order too.
    Grid(CatalogQuery),
    /// What a listing's library can be filtered by.
    Facets(CatalogQuery),
    /// A series with its seasons and one season's episodes (`season`, else
    /// the one to watch next).
    Series {
        id: String,
        season: Option<String>,
    },
    Episodes {
        series: String,
        season: String,
    },
    Item {
        id: String,
    },
}

/// A mark the server keeps per item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Favorite,
    Played,
}

/// A server's answer to a [`Load`].
pub enum Loaded {
    Home(CatalogHome),
    Search {
        text: String,
        results: Vec<(&'static str, Vec<CatalogItem>)>,
    },
    Grid {
        page: CatalogPage,
        append: bool,
        /// A new shuffle's order.
        order: Option<Vec<String>>,
        /// Items asked for by id (a shuffle's): the order stays.
        by_id: bool,
    },
    /// Failing quietly: the drawer says so, the page goes on.
    Facets(Result<CatalogFacets, String>),
    Series {
        series: Box<CatalogItem>,
        seasons: Vec<CatalogItem>,
        season: Option<String>,
        episodes: Vec<CatalogItem>,
        next_up: Option<Box<CatalogItem>>,
    },
    Episodes(Vec<CatalogItem>),
    Item(Box<CatalogItem>),
}

/// Asks the server (blocking: run it on a job thread).
pub fn run(src: &dyn Catalog, load: &Load) -> fp_sources::Result<Loaded> {
    Ok(match load {
        Load::Home => Loaded::Home(src.home()?),
        Load::Search(text) => Loaded::Search {
            text: text.clone(),
            results: src.search_all(text)?,
        },
        // A page of a shuffle: those items, wherever the listing starts.
        Load::Grid(q) if !q.ids.is_empty() => Loaded::Grid {
            page: src.items(&CatalogQuery {
                start: 0,
                limit: q.ids.len(),
                ..q.clone()
            })?,
            append: q.start > 0,
            order: None,
            by_id: true,
        },
        // Server shuffles differ page to page: its order is asked for once.
        Load::Grid(q) if q.sort == CatalogSort::Random => {
            let order = src.shuffled(q)?;
            let first: Vec<String> = order.iter().take(q.limit).cloned().collect();
            let items = if first.is_empty() {
                Vec::new()
            } else {
                src.items(&CatalogQuery {
                    start: 0,
                    limit: first.len(),
                    ids: first,
                    ..q.clone()
                })?
                .items
            };
            Loaded::Grid {
                page: CatalogPage {
                    total: order.len(),
                    items,
                    next_start: None,
                },
                append: false,
                order: Some(order),
                by_id: true,
            }
        }
        Load::Grid(q) => Loaded::Grid {
            page: src.items(q)?,
            append: q.start > 0,
            order: None,
            by_id: false,
        },
        Load::Facets(q) => Loaded::Facets(src.facets(q).map_err(|e| super::errors::source(&e))),
        Load::Series { id, season } => {
            let series = Box::new(src.item(id)?);
            let seasons = src.seasons(id)?;
            let next_up = src
                .next_up(Some(id), 1)
                .ok()
                .and_then(|n| n.into_iter().next())
                .map(Box::new);
            let season = season
                .clone()
                .or_else(|| next_up.as_ref().and_then(|e| e.season_id.clone()))
                .or_else(|| seasons.first().map(|s| s.id.clone()));
            let episodes = src.episodes(id, season.as_deref())?;
            Loaded::Series {
                series,
                seasons,
                season,
                episodes,
                next_up,
            }
        }
        Load::Episodes { series, season } => Loaded::Episodes(src.episodes(series, Some(season))?),
        Load::Item { id } => Loaded::Item(Box::new(src.item(id)?)),
    })
}

impl CatalogView {
    /// The server's front page, loading under `seq`.
    pub fn new(seq: u64) -> CatalogView {
        CatalogView {
            pre_show_count: 0,
            pages: vec![Page {
                seq,
                request_seq: None,
                loading: true,
                error: None,
                body: Body::Home {
                    home: None,
                    search: String::new(),
                    typed: None,
                },
            }],
        }
    }

    /// Starts a request without changing the page's identity. Facet loads
    /// remain independent, so changing a filter cannot strand the drawer.
    pub fn begin_request(&mut self, seq: u64, request_seq: u64, load: &Load) -> Option<u64> {
        let page = self.pages.iter_mut().find(|page| page.seq == seq)?;
        if matches!(load, Load::Facets(_)) {
            if let Body::Grid(grid) = &mut page.body {
                grid.facets = Facets::Asked;
            }
            return Some(page.seq);
        }
        page.request_seq = Some(request_seq);
        page.loading = true;
        Some(request_seq)
    }

    /// Gives an answer to its page, discarding superseded data loads.
    pub fn loaded(&mut self, seq: u64, result: Result<Loaded, String>) {
        let facets = matches!(&result, Ok(Loaded::Facets(_)));
        let Some(p) = self.pages.iter_mut().find(|p| {
            if facets {
                p.seq == seq
            } else {
                p.request_seq.unwrap_or(p.seq) == seq
            }
        }) else {
            return;
        };
        // The drawer's choices come beside the page's own answers.
        if !facets {
            p.loading = false;
        }
        let loaded = match result {
            Ok(l) => l,
            Err(e) => {
                p.error = Some(e);
                return;
            }
        };
        if !facets {
            p.error = None;
        }
        match (&mut p.body, loaded) {
            (Body::Home { home, .. }, Loaded::Home(mut h)) => {
                for l in h.libraries.iter_mut().filter(|l| l.name.is_empty()) {
                    if l.is_folder_view() {
                        l.name = tr!("local-folders").to_string();
                    }
                }
                *home = Some(h);
            }
            (Body::Search { asked, results, .. }, Loaded::Search { text, results: r }) => {
                *asked = text;
                *results = r;
            }
            (
                Body::Grid(g),
                Loaded::Grid {
                    page,
                    append,
                    order,
                    by_id,
                },
            ) => {
                let previous_cursor = g.next_start;
                let cursor = page.next_start;
                let previous_len = g.items.len();
                if append && (previous_cursor.is_some() || cursor.is_some()) {
                    let mut seen: std::collections::HashSet<_> =
                        g.items.iter().map(|i| i.id.clone()).collect();
                    g.items
                        .extend(page.items.into_iter().filter(|i| seen.insert(i.id.clone())));
                } else if append {
                    g.items.extend(page.items);
                } else {
                    g.items = page.items;
                }
                // Some addons ignore skip. Stop if a page adds no titles.
                g.next_start = if append && g.items.len() == previous_len {
                    None
                } else {
                    cursor
                };
                if order.is_some() {
                    g.order = order;
                } else if !by_id && !append {
                    g.order = None;
                }
                g.total = match &g.order {
                    Some(o) => o.len(),
                    None if g.next_start.is_some() => g.items.len() + 1,
                    None if previous_cursor.is_some() => g.items.len(),
                    None => page.total.max(g.items.len()),
                };
            }
            (Body::Grid(g), Loaded::Facets(f)) => {
                g.facets = match f {
                    Ok(f) => Facets::Got(f),
                    Err(e) => Facets::Failed(e),
                }
            }
            (
                Body::Series {
                    series,
                    seasons,
                    season,
                    episodes,
                    selected_episode,
                    next_up,
                },
                Loaded::Series {
                    series: s,
                    seasons: ss,
                    season: chosen,
                    episodes: es,
                    next_up: n,
                },
            ) => {
                *series = s;
                *seasons = ss;
                *season = chosen;
                *episodes = es;
                *next_up = n;
                *selected_episode = default_episode(next_up.as_deref(), episodes);
            }
            (
                Body::Series {
                    episodes,
                    selected_episode,
                    ..
                },
                Loaded::Episodes(es),
            ) => {
                *selected_episode = es.first().map(|episode| episode.id.clone());
                *episodes = es;
            }
            (Body::Item { item } | Body::SourceChoices { item, .. }, Loaded::Item(i)) => *item = i,
            _ => {}
        }
    }

    /// What brings the page shown up to date (after watching something).
    /// Opens a page, loading until answer `seq` arrives.
    fn open(&mut self, seq: u64, body: Body) {
        self.pages.push(Page {
            seq,
            request_seq: None,
            loading: true,
            error: None,
            body,
        });
    }

    pub fn reload(&mut self) -> Option<(u64, Load)> {
        let p = self.pages.last_mut()?;
        let load = match &p.body {
            Body::Home { .. } => Load::Home,
            Body::Search { asked, .. } => Load::Search(asked.clone()),
            Body::Grid(g) => Load::Grid(match &g.order {
                // The same shuffle, brought up to date.
                Some(o) => CatalogQuery {
                    start: 0,
                    ids: o.iter().take(g.items.len().max(PAGE)).cloned().collect(),
                    ..g.query.clone()
                },
                None => CatalogQuery {
                    start: 0,
                    limit: g.items.len().max(PAGE),
                    ..g.query.clone()
                },
            }),
            Body::Series { series, season, .. } => Load::Series {
                id: series.id.clone(),
                season: season.clone(),
            },
            Body::Item { item, .. } | Body::SourceChoices { item, .. } => Load::Item {
                id: item.id.clone(),
            },
            // Its folder is listed again as any source's is.
            Body::Folders { .. } => return None,
        };
        p.loading = true;
        Some((p.seq, load))
    }

    /// The folder listing on screen, a [`Body::Folders`] page's.
    pub fn folder(&self) -> Option<&Browse> {
        match self.pages.last().map(|p| &p.body) {
            Some(Body::Folders { browse, .. }) => Some(browse),
            _ => None,
        }
    }

    pub fn folder_mut(&mut self) -> Option<&mut Browse> {
        match self.pages.last_mut().map(|p| &mut p.body) {
            Some(Body::Folders { browse, .. }) => Some(browse),
            _ => None,
        }
    }

    /// Whether the page shown has its Filters drawer open.
    pub fn filters_open(&self) -> bool {
        matches!(self.pages.last().map(|p| &p.body), Some(Body::Grid(g)) if g.filters_open)
    }

    /// Opens or closes the Filters drawer of the page shown, a grid.
    pub fn show_filters(&mut self, open: bool) {
        if let Some(Body::Grid(g)) = self.pages.last_mut().map(|p| &mut p.body) {
            g.filters_open = open;
        }
    }

    /// Shows a mark at once wherever the item appears; the server is told
    /// separately.
    fn mark(&mut self, id: &str, mark: Mark, on: bool) {
        let set = |i: &mut CatalogItem| {
            if i.id != id {
                return;
            }
            match mark {
                Mark::Favorite => i.favorite = on,
                Mark::Played => {
                    i.played = on;
                    i.position = 0.0;
                }
            }
        };
        for p in &mut self.pages {
            match &mut p.body {
                Body::Home { home: Some(h), .. } => {
                    for i in h
                        .resume
                        .iter_mut()
                        .chain(h.next_up.iter_mut())
                        .chain(h.latest.iter_mut().flat_map(|(_, l)| l.iter_mut()))
                    {
                        set(i);
                    }
                }
                Body::Search { results, .. } => results
                    .iter_mut()
                    .flat_map(|(_, items)| items.iter_mut())
                    .for_each(set),
                Body::Grid(g) => g.items.iter_mut().for_each(set),
                Body::Series {
                    series,
                    episodes,
                    next_up,
                    ..
                } => {
                    set(series);
                    episodes.iter_mut().for_each(set);
                    if let Some(n) = next_up {
                        set(n);
                    }
                }
                Body::Item { item } | Body::SourceChoices { item, .. } => set(item),
                _ => {}
            }
        }
    }

    /// Removes a deleted item from every open page, dropping an open item
    /// details page for it if needed, and returns picture URLs to forget.
    pub fn remove_item(&mut self, id: Option<&str>, locations: &[String]) -> Vec<String> {
        let matches = |item: &CatalogItem| {
            id.is_some_and(|i| item.id == i) || locations.contains(&item.location)
        };
        let mut forgotten = Vec::new();
        fn push_thumbs(item: &CatalogItem, forgotten: &mut Vec<String>) {
            for p in [
                item.poster.as_deref(),
                item.landscape.as_deref(),
                item.backdrop.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                forgotten.push(p.to_string());
            }
        }
        fn drop_from(
            items: &mut Vec<CatalogItem>,
            id: Option<&str>,
            locations: &[String],
            forgotten: &mut Vec<String>,
        ) {
            items.retain(|i| {
                let hit = id.is_some_and(|x| i.id == x) || locations.contains(&i.location);
                if hit {
                    push_thumbs(i, forgotten);
                    false
                } else {
                    true
                }
            });
        }
        self.pages.retain_mut(|p| match &mut p.body {
            Body::Home { home: Some(h), .. } => {
                drop_from(&mut h.resume, id, locations, &mut forgotten);
                drop_from(&mut h.next_up, id, locations, &mut forgotten);
                for (_, items) in &mut h.latest {
                    drop_from(items, id, locations, &mut forgotten);
                }
                true
            }
            // A folder page's listing loses it as other folder listings do.
            Body::Home { home: None, .. } | Body::Folders { .. } => true,
            Body::Search { results, .. } => {
                for (_, items) in results {
                    drop_from(items, id, locations, &mut forgotten);
                }
                true
            }
            Body::Grid(g) => {
                // A shuffle pages through its order by the items shown, so
                // whatever leaves those leaves the order too.
                let gone: Vec<String> = g
                    .items
                    .iter()
                    .filter(|i| matches(i))
                    .map(|i| i.id.clone())
                    .collect();
                let before = g.items.len();
                drop_from(&mut g.items, id, locations, &mut forgotten);
                let removed = before.saturating_sub(g.items.len());
                g.total = g.total.saturating_sub(removed);
                if let Some(order) = &mut g.order {
                    order.retain(|oid| id != Some(oid.as_str()) && !gone.contains(oid));
                }
                true
            }
            Body::Series {
                episodes, next_up, ..
            } => {
                drop_from(episodes, id, locations, &mut forgotten);
                if let Some(n) = next_up.as_deref()
                    && matches(n)
                {
                    push_thumbs(n, &mut forgotten);
                    *next_up = None;
                }
                true
            }
            Body::Item { item } | Body::SourceChoices { item, .. } => {
                if matches(item) {
                    push_thumbs(item, &mut forgotten);
                    false
                } else {
                    true
                }
            }
        });
        forgotten
    }
}

/// What the page asked for while it was drawn.
enum Go {
    /// Into a library, collection, folder, series or season.
    Open(CatalogItem),
    Discover(CatalogItem, Option<String>, String),
    /// This item alone; `.1` from the start.
    Play(CatalogItem, bool),
    PlayWithPreshow(CatalogItem, bool, u8),
    Trailer(String),
    /// Play a Nuvio stream chosen from the source list.
    PlayStream(CatalogItem, String),
    PlayStreamWithPreshow(CatalogItem, String, u8),
    Sources(CatalogItem),
    /// These in turn: the page's Play all.
    PlayAll(Vec<CatalogItem>),
    /// The first [`PLAY_ALL_LIMIT`] of this listing, fetched first: a grid's
    /// Play all when fewer are loaded.
    PlayFirst(CatalogQuery),
    /// Play next (`true`) or Add to queue.
    Queue(CatalogItem, bool),
    AddToPlaylist(CatalogItem),
    Delete(CatalogItem),
    /// Everything on the server with this tag.
    Tag(String),
    Details(CatalogItem),
    /// Load again what the page shows (`Load` with the page's number).
    Reload(Load),
    /// The Filters drawer's choices, beside what the page shows.
    Facets(CatalogQuery),
    Mark(String, Mark, bool),
    /// Play the item at this location from this version (`None`: the
    /// tallest that fits).
    Version(String, Option<String>),
    Search(String),
}

/// A server's page under the way to it, `trail`; what was pressed on the
/// header.
pub fn page(
    ui: &mut egui::Ui,
    v: &mut View,
    source: &str,
    trail: &[String],
    j: &mut CatalogView,
) -> Option<page::Go> {
    let caps = v
        .services
        .opener
        .source(source)
        .and_then(|src| src.as_catalog().map(Catalog::capabilities))
        .unwrap_or_default();
    let prefer_source_selection = v
        .services
        .opener
        .source(source)
        .is_some_and(|src| src.kind() == fp_sources::SourceKind::Nuvio);
    let discover_libraries = j
        .pages
        .iter()
        .find_map(|page| match &page.body {
            Body::Home {
                home: Some(home), ..
            } => Some(home.libraries.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let choose_source = prefer_source_selection
        && !v.settings.nuvio_auto_source
        && !v
            .services
            .source_config(source)
            .and_then(|config| match config {
                fp_sources::SourceConfig::Nuvio(config) => Some(config.skip_source_selection),
                _ => None,
            })
            .unwrap_or(false);
    let Some(p) = j.pages.last_mut() else {
        return Some(page::Go::Back);
    };
    if let Body::Folders { browse, .. } = &mut p.body {
        return super::folders::page(ui, v, trail, browse);
    }
    let mut refresh = false;
    let mut play_all: Option<Go> = None;
    let back = page::trail_header(ui, trail, None, |ui| {
        refresh = widgets::icon_button(ui, icons::ARROWS_CLOCKWISE, 44.0, false)
            .tip(tr!("feed-refresh"))
            .clicked();
        if !prefer_source_selection && shows_videos(&p.body) {
            let button = widgets::button_sized(
                ui,
                Some(icons::PLAY),
                tr!("common-play-all"),
                Kind::Secondary,
                44.0,
            );
            let button = match &p.body {
                Body::Grid(g) if g.total > PLAY_ALL_LIMIT => {
                    button.tip(&tr!("catalog-play-all-first", count = PLAY_ALL_LIMIT))
                }
                _ => button,
            };
            if button.clicked() {
                play_all = play_all_of(&p.body);
            }
        }
        if let Body::Home { search, typed, .. } | Body::Search { search, typed, .. } = &mut p.body
            && page::search_field(
                ui,
                search,
                if prefer_source_selection {
                    tr!("nuvio-search")
                } else {
                    tr!("jf-search-server")
                },
                220.0,
            )
        {
            *typed = Some(Instant::now());
        }
    });
    if let Some(go) = play_all {
        follow(v, source, j, go);
        return back;
    }
    if refresh {
        if let Some((seq, load)) = j.reload() {
            v.actions.push(Action::Catalog {
                source: source.to_string(),
                seq,
                load,
            });
        }
        return back;
    }
    let Some(p) = j.pages.last_mut() else {
        return Some(page::Go::Back);
    };
    page::status(ui, p.loading && !has_content(&p.body), p.error.as_deref());
    let loading = p.loading;
    // Above what scrolls, so they stay in reach.
    let mut scoped_search = None;
    let discover = if prefer_source_selection && matches!(p.body, Body::Home { .. } | Body::Grid(_))
    {
        let mut scoped_text = String::new();
        let query = match &mut p.body {
            Body::Grid(g) => {
                if page::search_field(ui, &mut g.query.search, tr!("nuvio-search-category"), 260.0)
                {
                    g.typed = Some(Instant::now());
                }
                scoped_text.clone_from(&g.query.search);
                if let Some(t) = g.typed {
                    if t.elapsed() >= SEARCH_DELAY {
                        g.typed = None;
                        scoped_search = Some(Go::Reload(Load::Grid(g.restart())));
                    } else {
                        ui.ctx().request_repaint_after(SEARCH_DELAY);
                    }
                }
                Some(&g.query)
            }
            Body::Home { search, .. } => {
                scoped_text.clone_from(search);
                None
            }
            _ => None,
        };
        discover_controls(ui, &discover_libraries, query, &scoped_text)
    } else {
        None
    };
    let controls = if prefer_source_selection {
        discover.or(scoped_search)
    } else {
        match &mut p.body {
            Body::Grid(g) => grid_controls(ui, v, g, caps),
            _ => None,
        }
    };
    let top = match &mut p.body {
        Body::Grid(g) => std::mem::take(&mut g.to_top),
        _ => false,
    };
    let mut go: Option<Go> = None;
    page::scroll_from(ui, ("catalog", p.seq), top, |ui| {
        go = match &mut p.body {
            Body::Home {
                home,
                search,
                typed,
            } => {
                if let Some(t) = *typed
                    && t.elapsed() >= SEARCH_DELAY
                {
                    *typed = None;
                    (!search.trim().is_empty()).then(|| Go::Search(std::mem::take(search)))
                } else {
                    if typed.is_some() {
                        ui.ctx().request_repaint_after(SEARCH_DELAY);
                    }
                    home.as_ref()
                        .and_then(|h| home_rows(ui, v, h, prefer_source_selection, source))
                }
            }
            Body::Search {
                search,
                typed,
                asked,
                results,
            } => search_results(
                ui,
                v,
                search,
                typed,
                asked,
                results,
                loading,
                prefer_source_selection,
            ),
            Body::Grid(g) => grid_with_options(ui, v, g, loading, prefer_source_selection),
            Body::Series {
                series,
                seasons,
                season,
                episodes,
                selected_episode,
                next_up,
            } => series_page(
                ui,
                v,
                series,
                seasons,
                season,
                episodes,
                selected_episode,
                next_up.as_deref(),
                caps,
                prefer_source_selection,
                choose_source,
            ),
            Body::Item { item } => details(ui, v, source, item, caps, &mut j.pre_show_count),
            Body::SourceChoices { item, provider } => {
                if prefer_source_selection {
                    source_choices(ui, v, source, item, loading, provider, j.pre_show_count)
                } else {
                    legacy_source_choices(ui, item, loading, provider, j.pre_show_count)
                }
            }
            // Drawn by the folder browser before this.
            Body::Folders { .. } => None,
        };
    });
    if let Some(go) = controls.or(go) {
        follow(v, source, j, go);
    }
    back
}

/// Carries out what the page asked for.
fn follow(v: &mut View, source: &str, j: &mut CatalogView, go: Go) {
    let ask = |v: &mut View, seq: u64, load: Load| {
        v.actions.push(Action::Catalog {
            source: source.to_string(),
            seq,
            load,
        });
    };
    match go {
        Go::Reload(load) => {
            if let Some(p) = j.pages.last_mut() {
                p.loading = true;
                ask(v, p.seq, load);
            }
        }
        Go::Facets(query) => {
            if let Some(p) = j.pages.last() {
                ask(v, p.seq, Load::Facets(query));
            }
        }
        Go::Play(item, from_start) => {
            let mut req = request(source, &item, from_start);
            if v.services
                .opener
                .source(source)
                .is_some_and(|s| s.kind() == fp_sources::SourceKind::Nuvio)
            {
                req.source_version = None;
            }
            v.actions.push(Action::Open(req));
        }
        Go::PlayWithPreshow(item, from_start, count) => {
            let mut req = request(source, &item, from_start);
            if v.services
                .opener
                .source(source)
                .is_some_and(|s| s.kind() == fp_sources::SourceKind::Nuvio)
            {
                req.source_version = None;
            }
            req.pre_show_count = count;
            v.actions.push(Action::Open(req));
        }
        Go::Trailer(url) => v.actions.push(Action::OpenTrailer(url)),
        Go::PlayStream(mut item, version) => {
            item.version = Some(version.clone());
            v.actions.push(Action::CatalogVersion {
                source: source.to_string(),
                location: item.location.clone(),
                version: Some(version),
            });
            v.actions.push(Action::Open(request(source, &item, false)));
        }
        Go::PlayStreamWithPreshow(mut item, version, count) => {
            item.version = Some(version.clone());
            v.actions.push(Action::CatalogVersion {
                source: source.to_string(),
                location: item.location.clone(),
                version: Some(version.clone()),
            });
            let mut req = request(source, &item, false);
            req.pre_show_count = count;
            v.actions.push(Action::Open(req));
        }
        Go::Sources(item) => {
            let seq = v.state.next_seq();
            ask(
                v,
                seq,
                Load::Item {
                    id: item.id.clone(),
                },
            );
            j.open(
                seq,
                Body::SourceChoices {
                    item: Box::new(item),
                    provider: None,
                },
            );
        }
        Go::PlayAll(items) => {
            let reqs = items
                .iter()
                .map(|item| request(source, item, false))
                .collect();
            v.actions.push(Action::PlayAll(reqs, 0));
        }
        Go::PlayFirst(query) => v.actions.push(Action::CatalogPlayAll {
            source: source.to_string(),
            query,
        }),
        Go::Queue(item, next) => v.actions.push(Action::Queue {
            req: request(source, &item, false),
            next,
        }),
        Go::AddToPlaylist(item) => {
            v.state.picking = Some(super::Picking {
                reqs: vec![request(source, &item, false)],
                title: item.name.clone(),
                from_row: false,
                play: None,
            });
        }
        Go::Delete(item) => v.actions.push(Action::DeleteFile(super::DeleteTarget {
            title: item.name,
            location: item.location,
            source_id: Some(source.to_string()),
            catalog_item_id: Some(item.id),
        })),
        Go::Mark(id, mark, on) => {
            j.mark(&id, mark, on);
            v.actions.push(Action::CatalogMark {
                source: source.to_string(),
                id,
                mark,
                on,
            });
        }
        Go::Version(location, version) => v.actions.push(Action::CatalogVersion {
            source: source.to_string(),
            location,
            version,
        }),
        Go::Details(item) => {
            let seq = v.state.next_seq();
            ask(
                v,
                seq,
                Load::Item {
                    id: item.id.clone(),
                },
            );
            j.open(
                seq,
                Body::Item {
                    item: Box::new(item),
                },
            );
        }
        Go::Search(text) => {
            let seq = v.state.next_seq();
            let text = text.trim().to_string();
            ask(v, seq, Load::Search(text.clone()));
            j.open(
                seq,
                Body::Search {
                    search: text.clone(),
                    typed: None,
                    asked: text,
                    results: Vec::new(),
                },
            );
        }
        Go::Open(item) if item.is_folder_view() => {
            let browse = Browse {
                source: source.to_string(),
                location: Some(item.location.clone()),
                loading: true,
                ..Default::default()
            };
            v.actions.push(Action::Browse {
                source: source.to_string(),
                location: browse.location.clone(),
            });
            // Its listing loads as any folder's does, not as the catalog's.
            j.pages.push(Page {
                seq: v.state.next_seq(),
                request_seq: None,
                loading: false,
                error: None,
                body: Body::Folders {
                    name: item.name,
                    browse: Box::new(browse),
                },
            });
        }
        Go::Discover(item, genre, search) => {
            let seq = v.state.next_seq();
            let query = discovery_query(&item, genre, search);
            if matches!(j.pages.last().map(|p| &p.body), Some(Body::Grid(_))) {
                j.pages.pop();
            }
            ask(v, seq, Load::Grid(query.clone()));
            j.open(seq, Body::Grid(Box::new(Grid::new(item.name, query))));
        }
        Go::Open(item) => {
            let seq = v.state.next_seq();
            let (load, body) = page_for(item);
            ask(v, seq, load);
            j.open(seq, body);
        }
        Go::Tag(tag) => {
            let seq = v.state.next_seq();
            let query = CatalogQuery {
                limit: PAGE,
                ..CatalogQuery::tagged(&tag)
            };
            let title = tr!("jf-tagged", tag = tag.as_str());
            let body = Body::Grid(Box::new(Grid::new(title, query.clone())));
            ask(v, seq, Load::Grid(query));
            j.open(seq, body);
        }
    }
}

fn discovery_query(item: &CatalogItem, genre: Option<String>, search: String) -> CatalogQuery {
    CatalogQuery {
        search,
        limit: PAGE,
        genres: genre.into_iter().collect(),
        ..CatalogQuery::children(item)
    }
}

fn default_episode(next_up: Option<&CatalogItem>, episodes: &[CatalogItem]) -> Option<String> {
    next_up
        .filter(|episode| episodes.iter().any(|item| item.id == episode.id))
        .map(|episode| episode.id.clone())
        .or_else(|| {
            episodes
                .iter()
                .find(|episode| !episode.played)
                .map(|episode| episode.id.clone())
        })
}

/// What opening a library, collection, folder, series or season loads,
/// and the page that shows it.
fn page_for(item: CatalogItem) -> (Load, Body) {
    match item.kind {
        CatalogKind::Series | CatalogKind::Season => {
            let (id, season) = if item.kind == CatalogKind::Season {
                (
                    item.series_id.clone().unwrap_or_default(),
                    Some(item.id.clone()),
                )
            } else {
                (item.id.clone(), None)
            };
            let load = Load::Series {
                id: id.clone(),
                season: season.clone(),
            };
            let series = CatalogItem {
                id,
                name: item.series_name.clone().unwrap_or(item.name.clone()),
                kind: CatalogKind::Series,
                ..item
            };
            let body = Body::Series {
                series: Box::new(series),
                seasons: Vec::new(),
                season,
                episodes: Vec::new(),
                selected_episode: None,
                next_up: None,
            };
            (load, body)
        }
        _ => {
            let query = CatalogQuery {
                limit: PAGE,
                ..CatalogQuery::children(&item)
            };
            let body = Body::Grid(Box::new(Grid::new(item.name.clone(), query.clone())));
            (Load::Grid(query), body)
        }
    }
}

/// A page's place on the header's trail: what it shows ("Blade Runner").
pub fn page_name(p: &Page) -> String {
    match &p.body {
        Body::Home { .. } => String::new(),
        Body::Search { asked, .. } => tr!("jf-trail-search", text = asked.as_str()),
        Body::Grid(g) => g.title.clone(),
        Body::Series { series, .. } => series.name.clone(),
        Body::Item { item } => item.name.clone(),
        Body::SourceChoices { item, .. } => {
            tr!("nuvio-source-title", title = item.full_title())
        }
        Body::Folders { name, .. } => name.clone(),
    }
}

/// The page shows something already (a reload keeps it on screen).
fn has_content(body: &Body) -> bool {
    match body {
        Body::Home { home, .. } => home.is_some(),
        Body::Search { results, .. } => !results.is_empty(),
        Body::Grid(g) => !g.items.is_empty(),
        Body::Series { episodes, .. } => !episodes.is_empty(),
        Body::Item { .. } | Body::SourceChoices { .. } => true,
        Body::Folders { browse, .. } => !browse.entries.is_empty(),
    }
}

/// How many videos a server grid's Play all queues at most, as Jellyfin's
/// own Play does.
pub const PLAY_ALL_LIMIT: usize = 300;

/// Whether the page shows videos for Play all: a season's episodes, those a
/// search found, or a grid's (a grid of series has none).
fn shows_videos(body: &Body) -> bool {
    let any = |items: &[CatalogItem]| items.iter().any(|i| i.kind.playable());
    match body {
        Body::Series { episodes, .. } => any(episodes),
        Body::Search { results, .. } => results.iter().any(|(_, r)| any(r)),
        Body::Grid(g) => any(&g.items),
        _ => false,
    }
}

/// What the page's Play all plays: the season shown, the videos a search
/// found, or a grid's first [`PLAY_ALL_LIMIT`] in its order, fetched when
/// fewer are loaded.
fn play_all_of(body: &Body) -> Option<Go> {
    let videos = |items: &mut dyn Iterator<Item = &CatalogItem>| {
        Go::PlayAll(items.filter(|i| i.kind.playable()).cloned().collect())
    };
    Some(match body {
        Body::Series { episodes, .. } => videos(&mut episodes.iter()),
        Body::Search { results, .. } => videos(&mut results.iter().flat_map(|(_, r)| r)),
        Body::Grid(g) => {
            let wanted = g.total.min(PLAY_ALL_LIMIT);
            if g.items.len() >= wanted {
                videos(&mut g.items.iter().take(wanted))
            } else {
                Go::PlayFirst(CatalogQuery {
                    start: 0,
                    limit: PLAY_ALL_LIMIT,
                    // A shuffle's own order.
                    ids: g
                        .order
                        .iter()
                        .flatten()
                        .take(PLAY_ALL_LIMIT)
                        .cloned()
                        .collect(),
                    ..g.query.clone()
                })
            }
        }
        _ => return None,
    })
}

/// Opens `item`, starting from the server's resume point.
pub(crate) fn request(source: &str, item: &CatalogItem, from_start: bool) -> OpenRequest {
    OpenRequest {
        location: item.location.clone(),
        source_id: Some(source.to_string()),
        source_versions: item.versions.clone(),
        source_version: item.version.clone(),
        entry: Some(item.to_entry()),
        title: None,
        start_at: if from_start {
            Some(0.0)
        } else {
            (item.position > 1.0).then_some(item.position)
        },
        ..Default::default()
    }
}

/// "1982 · 1:57:00", "S1:E3 · Westworld", "4 seasons".
fn card_facts(item: &CatalogItem) -> String {
    let mut f = Vec::new();
    match item.kind {
        CatalogKind::Episode => {
            if let Some(e) = item.episode_label() {
                f.push(e);
            }
            if let Some(s) = &item.series_name {
                f.push(s.clone());
            }
        }
        CatalogKind::Series => {
            if let Some(y) = item.year {
                f.push(y.to_string());
            }
            match item.unplayed {
                Some(n) if n > 0 => f.push(tr!("jf-unwatched", count = n)),
                _ => {}
            }
        }
        CatalogKind::BoxSet | CatalogKind::Folder | CatalogKind::Library => {
            if let Some(n) = item.child_count {
                f.push(tr!("count-items", count = (n as usize)));
            }
        }
        _ => {
            if let Some(y) = item.year {
                f.push(y.to_string());
            }
        }
    }
    if item.kind.playable()
        && let Some(d) = item.runtime
    {
        f.push(fmt_time(d));
    }
    f.join("  ·  ")
}

/// A VR format worth a badge (flat films get none).
fn vr_badge(item: &CatalogItem) -> Option<String> {
    format_badge(item.format)
}

/// `format` when it is VR or 3D.
fn format_badge(format: Option<fp_core::format::VideoFormat>) -> Option<String> {
    let f = format?;
    let flat = f.projection == fp_core::format::Projection::Flat
        && f.stereo == fp_core::format::StereoLayout::Mono;
    (!flat).then(|| widgets::format_short(&f))
}

/// An item's card, a poster or 16:9 art, or with `list` a row of a list.
fn item_card(
    ui: &mut egui::Ui,
    v: &mut View,
    item: &CatalogItem,
    portrait: bool,
    list: bool,
) -> page::CardResponse {
    let thumb = if portrait {
        item.poster.clone()
    } else {
        item.landscape.clone().or_else(|| item.poster.clone())
    };
    let facts = card_facts(item);
    let badge = vr_badge(item);
    let placeholder = match item.kind {
        CatalogKind::Series | CatalogKind::Season => icons::MONITOR_PLAY,
        CatalogKind::Library | CatalogKind::Folder | CatalogKind::BoxSet => icons::FOLDERS,
        CatalogKind::Person => icons::USER,
        _ => icons::FILM_STRIP,
    };
    page::tile(
        ui,
        v.thumbs,
        &Card {
            size: if portrait {
                page::PORTRAIT
            } else {
                page::LANDSCAPE
            },
            thumb: thumb.as_deref(),
            placeholder,
            title: &item.name,
            facts: &facts,
            badge: badge.as_deref(),
            progress: item.progress(),
            watched: item.played,
            favorite: item.favorite,
            more: item.kind.playable(),
            play: item.kind.playable(),
            ..Card::default()
        },
        list,
    )
}

/// What clicking a card in `list` does.
fn card_go(
    c: page::CardResponse,
    list: &[CatalogItem],
    i: usize,
    prefer_source_selection: bool,
) -> Option<Go> {
    let item = &list[i];
    if c.more {
        Some(Go::Details(item.clone()))
    } else if c.open && item.kind.playable() {
        Some(if prefer_source_selection {
            Go::Details(item.clone())
        } else {
            Go::Play(item.clone(), false)
        })
    } else if c.open {
        Some(Go::Open(item.clone()))
    } else {
        None
    }
}

/// A titled row of cards.
fn item_row(
    ui: &mut egui::Ui,
    v: &mut View,
    title: &str,
    items: &[CatalogItem],
    landscape: bool,
    prefer_source_selection: bool,
) -> Option<Go> {
    let mut go = None;
    page::carousel(ui, title, None, items.len(), |ui, i| {
        let portrait = !landscape && items[i].kind.portrait();
        let c = item_card(ui, v, &items[i], portrait, false);
        go = go
            .take()
            .or_else(|| card_go(c, items, i, prefer_source_selection));
    });
    go
}

fn discover_controls(
    ui: &mut egui::Ui,
    libraries: &[CatalogItem],
    query: Option<&CatalogQuery>,
    search: &str,
) -> Option<Go> {
    let catalogs = libraries
        .iter()
        .filter(|item| item.collection_type.is_some())
        .collect::<Vec<_>>();
    let mut types = catalogs
        .iter()
        .filter_map(|item| item.collection_type.clone())
        .collect::<Vec<_>>();
    types.sort();
    types.dedup();
    let current = query.and_then(|q| {
        catalogs
            .iter()
            .position(|item| q.parent.as_ref() == Some(&item.id))
    });
    let mut selected = current;
    let mut content_type = current
        .and_then(|i| catalogs[i].collection_type.clone())
        .unwrap_or_default();
    let mut genre = query.and_then(|q| q.genres.first()).cloned();
    let mut changed = false;
    let label = |kind: &str| {
        match kind {
            "movie" | "movies" => tr!("subtitle-movie"),
            "series" | "tvshows" => tr!("jf-series"),
            other => other,
        }
        .to_owned()
    };
    widgets::section_label(ui, tr!("nuvio-discover"));
    ui.horizontal_wrapped(|ui| {
        let selected_text = if content_type.is_empty() {
            tr!("nuvio-content-type").to_string()
        } else {
            label(&content_type)
        };
        let mut picked_type = None;
        egui::ComboBox::from_id_salt("nuvio-content-types")
            .selected_text(selected_text)
            .width(220.0)
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for kind in &types {
                            if ui
                                .selectable_label(
                                    content_type.as_str() == kind.as_str(),
                                    label(kind),
                                )
                                .clicked()
                            {
                                picked_type = Some(kind.clone());
                            }
                        }
                    });
            });
        if let Some(kind) = picked_type
            && content_type != kind
        {
            content_type = kind.clone();
            selected = catalogs
                .iter()
                .position(|item| item.collection_type.as_ref() == Some(&kind));
            genre = None;
            changed = true;
        }
        if let Some(index) = selected {
            let current_id = catalogs[index].id.clone();
            let current_name = catalogs[index].name.clone();
            let mut picked_catalog = None;
            egui::ComboBox::from_id_salt("nuvio-catalogs")
                .selected_text(current_name)
                .width(280.0)
                .show_ui(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for item in catalogs
                                .iter()
                                .filter(|item| item.collection_type.as_ref() == Some(&content_type))
                            {
                                if ui
                                    .selectable_label(
                                        item.id.as_str() == current_id.as_str(),
                                        &item.name,
                                    )
                                    .clicked()
                                {
                                    picked_catalog = Some(item.id.clone());
                                }
                            }
                        });
                });
            if let Some(id) = picked_catalog
                && id != current_id
                && let Some(next) = catalogs.iter().position(|item| item.id == id)
            {
                selected = Some(next);
                genre = None;
                changed = true;
            }
            let index = selected.unwrap_or(index);
            let genres = &catalogs[index].genres;
            if !genres.is_empty() {
                let selected_text = genre
                    .clone()
                    .unwrap_or_else(|| tr!("filter-all").to_string());
                let mut picked_genre = None;
                egui::ComboBox::from_id_salt("nuvio-subcategories")
                    .selected_text(selected_text)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(genre.is_none(), tr!("filter-all"))
                                    .clicked()
                                {
                                    picked_genre = Some(None);
                                }
                                for category in genres {
                                    if ui
                                        .selectable_label(
                                            genre.as_ref() == Some(category),
                                            category,
                                        )
                                        .clicked()
                                    {
                                        picked_genre = Some(Some(category.clone()));
                                    }
                                }
                            });
                    });
                if let Some(picked) = picked_genre
                    && genre != picked
                {
                    genre = picked;
                    changed = true;
                }
            }
        }
    });
    ui.add_space(8.0);
    if changed {
        selected.map(|i| Go::Discover(catalogs[i].clone(), genre, search.to_owned()))
    } else {
        None
    }
}

fn home_rows(
    ui: &mut egui::Ui,
    v: &mut View,
    h: &CatalogHome,
    prefer_source_selection: bool,
    source: &str,
) -> Option<Go> {
    ui.add_space(6.0);
    let mut go = None;
    if prefer_source_selection {
        let sections = home_sections(h);
        let available: Vec<String> = sections.iter().map(|section| section.id.clone()).collect();
        let profile_scope = v
            .services
            .source_config(source)
            .and_then(|config| match config {
                fp_sources::SourceConfig::Nuvio(config) => Some(config.profile_index),
                _ => None,
            })
            .map_or_else(|| source.to_owned(), |index| format!("{source}:{index}"));
        let mut layout = v
            .settings
            .nuvio_home_rows
            .get(&profile_scope)
            .cloned()
            .unwrap_or_default();
        let original = layout.clone();
        reconcile_home_rows(&mut layout, &available);

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if v.state.nuvio_home_editing {
                tr!("common-done")
            } else {
                tr!("nuvio-home-edit")
            };
            if widgets::button(ui, Some(icons::FADERS_HORIZONTAL), label, Kind::Secondary).clicked()
            {
                v.state.nuvio_home_editing = !v.state.nuvio_home_editing;
            }
        });

        if v.state.nuvio_home_editing {
            page::section_title(ui, tr!("nuvio-home-rows"), None);
            for section in &sections {
                let position = layout.order.iter().position(|id| id == &section.id);
                let title = position.map_or_else(
                    || section.title.clone(),
                    |index| format!("{}. {}", index + 1, section.title),
                );
                ui.horizontal(|ui| {
                    ui.label(title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match position {
                            Some(index) => {
                                if widgets::icon_button(ui, icons::EYE_SLASH, 48.0, true)
                                    .tip(tr!("common-hide"))
                                    .clicked()
                                {
                                    layout.order.remove(index);
                                    layout.hidden.push(section.id.clone());
                                } else {
                                    let down = ui
                                        .add_enabled_ui(index + 1 < layout.order.len(), |ui| {
                                            widgets::icon_button(ui, icons::CARET_DOWN, 48.0, false)
                                                .tip(tr!("common-move-down"))
                                        })
                                        .inner;
                                    let up = ui
                                        .add_enabled_ui(index > 0, |ui| {
                                            widgets::icon_button(ui, icons::CARET_UP, 48.0, false)
                                                .tip(tr!("common-move-up"))
                                        })
                                        .inner;
                                    if up.clicked() {
                                        layout.order.swap(index, index - 1);
                                    } else if down.clicked() {
                                        layout.order.swap(index, index + 1);
                                    }
                                }
                            }
                            None => {
                                if widgets::icon_button(ui, icons::EYE, 48.0, false)
                                    .tip(tr!("common-show"))
                                    .clicked()
                                {
                                    layout.hidden.retain(|id| id != &section.id);
                                    layout.order.push(section.id.clone());
                                }
                            }
                        }
                    });
                });
            }
            ui.add_space(12.0);
        }

        let featured = layout.order.iter().find_map(|id| {
            sections
                .iter()
                .find(|section| &section.id == id)
                .and_then(|section| section.items.iter().find(|item| item.kind.playable()))
        });
        if let Some(item) = featured {
            go = home_feature(ui, v, item);
        }
        for id in &layout.order {
            if let Some(section) = sections.iter().find(|section| &section.id == id) {
                go = go.or(item_row(
                    ui,
                    v,
                    &section.title,
                    section.items,
                    section.landscape,
                    true,
                ));
            }
        }
        if layout != original {
            v.settings.nuvio_home_rows.insert(profile_scope, layout);
        }
    } else {
        go = item_row(ui, v, tr!("jf-my-media"), &h.libraries, true, false);
        go = go.or(item_row(ui, v, tr!("jf-continue"), &h.resume, true, false));
        go = go.or(item_row(ui, v, tr!("jf-next-up"), &h.next_up, true, false));
        for (library, items) in &h.latest {
            let title = tr!("jf-latest-in", library = library.name.as_str());
            go = go.or(item_row(ui, v, &title, items, false, false));
        }
    }
    if h.libraries.is_empty() {
        page::empty_state(
            ui,
            icons::MONITOR_PLAY,
            tr!("jf-no-libraries"),
            tr!("jf-no-libraries-desc"),
            |_| {},
        );
    }
    go
}

struct HomeSection<'a> {
    id: String,
    title: String,
    items: &'a [CatalogItem],
    landscape: bool,
}

fn home_sections(home: &CatalogHome) -> Vec<HomeSection<'_>> {
    let mut sections = Vec::new();
    if !home.resume.is_empty() {
        sections.push(HomeSection {
            id: "continue".into(),
            title: tr!("jf-continue").into(),
            items: &home.resume,
            landscape: true,
        });
    }
    if !home.next_up.is_empty() {
        sections.push(HomeSection {
            id: "next-up".into(),
            title: tr!("jf-next-up").into(),
            items: &home.next_up,
            landscape: true,
        });
    }
    sections.extend(
        home.latest
            .iter()
            .filter(|(_, items)| !items.is_empty())
            .map(|(library, items)| HomeSection {
                id: format!("latest:{}", library.id),
                title: tr!("jf-latest-in", library = library.name.as_str()),
                items,
                landscape: false,
            }),
    );
    sections
}

fn reconcile_home_rows(layout: &mut crate::settings::NuvioHomeRows, available: &[String]) {
    let mut shown = std::collections::HashSet::new();
    layout
        .order
        .retain(|id| available.contains(id) && shown.insert(id.clone()));
    let mut hidden = std::collections::HashSet::new();
    layout
        .hidden
        .retain(|id| available.contains(id) && !shown.contains(id) && hidden.insert(id.clone()));
    for id in available {
        if !shown.contains(id) && !hidden.contains(id) {
            shown.insert(id.clone());
            layout.order.push(id.clone());
        }
    }
}

/// One stable featured item from the catalog's visible home rows.
fn home_feature(ui: &mut egui::Ui, v: &mut View, item: &CatalogItem) -> Option<Go> {
    let image = item
        .backdrop
        .as_deref()
        .or(item.landscape.as_deref())
        .or(item.poster.as_deref());
    let mut go = None;
    page::banner(ui, v.thumbs, image, 300.0, |ui| {
        widgets::section_label(ui, tr!("home-featured"));
        ui.add_space(5.0);
        ui.label(
            RichText::new(item.full_title())
                .font(theme::font(Weight::Bold, 38.0))
                .color(theme::TEXT),
        );
        ui.add_space(4.0);
        ui.label(RichText::new(card_facts(item)).color(theme::TEXT_2));
        if let Some(overview) = item
            .overview
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            let mut chars = overview.chars();
            let mut summary: String = chars.by_ref().take(180).collect();
            if chars.next().is_some() {
                summary.push('…');
            }
            ui.add_space(6.0);
            ui.label(RichText::new(summary).color(theme::TEXT));
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if item.kind.playable() {
                let label = if item.position > 0.0 {
                    tr!("library-resume")
                } else {
                    tr!("player-play")
                };
                if widgets::button(ui, Some(icons::PLAY), label, Kind::Primary).clicked() {
                    go = Some(Go::Play(item.clone(), false));
                }
            }
            if widgets::button(
                ui,
                Some(icons::INFO),
                tr!("library-details"),
                Kind::Secondary,
            )
            .clicked()
            {
                go = Some(Go::Details(item.clone()));
            }
        });
    });
    go
}

/// Search results, a row per kind. Typing in the header's search field
/// searches again on this page.
#[allow(clippy::too_many_arguments)]
fn search_results(
    ui: &mut egui::Ui,
    v: &mut View,
    search: &str,
    typed: &mut Option<Instant>,
    asked: &str,
    results: &[(&'static str, Vec<CatalogItem>)],
    loading: bool,
    prefer_source_selection: bool,
) -> Option<Go> {
    if let Some(t) = *typed {
        if t.elapsed() >= SEARCH_DELAY {
            *typed = None;
            if let Some(load) = search_reload(search, asked) {
                return Some(Go::Reload(load));
            }
        } else {
            ui.ctx().request_repaint_after(SEARCH_DELAY);
        }
    }
    ui.add_space(6.0);
    let mut go = None;
    for (section, items) in results {
        let section = if prefer_source_selection {
            match *section {
                "Movies" => tr!("nuvio-search-movies"),
                "Series" => tr!("nuvio-search-series"),
                "Collections" => tr!("nuvio-search-collections"),
                "Videos" => tr!("nuvio-search-videos"),
                other => other,
            }
        } else {
            *section
        };
        go = go.or(item_row(
            ui,
            v,
            section,
            items,
            false,
            prefer_source_selection,
        ));
    }
    if results.is_empty() && !loading && !asked.trim().is_empty() {
        page::empty_state(
            ui,
            icons::MAGNIFYING_GLASS,
            tr!("jf-nothing-found"),
            &tr!("jf-nothing-found-desc", text = asked),
            |_| {},
        );
    }
    go
}

/// Reloads results when a completed edit changes the query, including clear.
fn search_reload(search: &str, asked: &str) -> Option<Load> {
    let text = search.trim();
    (text != asked).then(|| Load::Search(text.to_owned()))
}

/// A listing's search field, filters and sorts, its Filters drawer too.
fn grid_controls(
    ui: &mut egui::Ui,
    v: &mut View,
    g: &mut Grid,
    caps: CatalogCapabilities,
) -> Option<Go> {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if page::search_field(ui, &mut g.query.search, tr!("jf-search"), 220.0) {
            g.typed = Some(Instant::now());
        }
        if page::filters_button(ui, g.on().len()).clicked() {
            g.filters_open = !g.filters_open;
        }
        ui.add_space(10.0);
        for (f, label) in [
            (CatalogFilter::All, tr!("filter-all")),
            (CatalogFilter::Unplayed, tr!("filter-unwatched")),
            (CatalogFilter::Resumable, tr!("filter-in-progress")),
            (CatalogFilter::Favorites, tr!("filter-favorites")),
        ] {
            if f == CatalogFilter::Favorites && !caps.favorites {
                continue;
            }
            if widgets::chip(ui, label, g.query.filter == f).clicked() && g.query.filter != f {
                g.query.filter = f;
                changed = true;
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if page::sort_bar(
            ui,
            &[
                (CatalogSort::Name, tr!("sort-title")),
                (CatalogSort::Added, tr!("sort-date-added")),
                (CatalogSort::Released, tr!("sort-release-date")),
                (CatalogSort::Rating, tr!("filter-rating")),
                (CatalogSort::Runtime, tr!("filter-length")),
                (CatalogSort::LastWatched, tr!("sort-last-watched")),
                (CatalogSort::Random, tr!("sort-shuffle")),
            ],
            &mut g.query.sort,
        ) {
            g.query.descending = g.query.sort.default_descending();
            changed = true;
        }
        changed |= if g.query.sort == CatalogSort::Random {
            page::shuffle_again(ui)
        } else {
            page::direction(
                ui,
                &mut g.query.descending,
                [tr!("sort-largest-first"), tr!("sort-smallest-first")],
            )
        };
        page::count_and_view(
            ui,
            &tr!("count-items", count = g.total),
            &mut v.settings.list_view,
        );
    });
    match page::active_filters(ui, &g.labels()) {
        Some(page::FilterEdit::Remove(i)) => {
            g.take_off(i);
            changed = true;
        }
        Some(page::FilterEdit::Clear) => {
            g.clear_filters();
            changed = true;
        }
        None => {}
    }
    ui.add_space(8.0);
    if let Some(t) = g.typed {
        if t.elapsed() >= SEARCH_DELAY {
            g.typed = None;
            changed = true;
        } else {
            ui.ctx().request_repaint_after(SEARCH_DELAY);
        }
    }
    let mut go = None;
    if g.filters_open {
        if let Some(query) = g.unasked_facets() {
            go = Some(Go::Facets(query));
        }
        let mut open = true;
        let count = tr!("count-items", count = g.total);
        let clear = page::filter_drawer(ui, &mut open, &count, |ui| changed |= drawer(ui, g, caps));
        g.filters_open = open;
        if clear {
            g.clear_filters();
            changed = true;
        }
    }
    if changed {
        go = Some(Go::Reload(Load::Grid(g.restart())));
    }
    go
}

/// A listing's cards, loading more as their end shows.
fn grid_with_options(
    ui: &mut egui::Ui,
    v: &mut View,
    g: &Grid,
    loading: bool,
    prefer_source_selection: bool,
) -> Option<Go> {
    if g.items.is_empty() {
        return (g.next_start.is_some() && !loading).then(|| Go::Reload(Load::Grid(g.next_page())));
    }
    // Room for a card of the first row to lift.
    ui.add_space(8.0);
    let mut go = None;
    let items = &g.items;
    let portrait = items.iter().filter(|i| i.kind.portrait()).count() * 2 >= items.len();
    let width = if portrait {
        page::PORTRAIT.x
    } else {
        page::LANDSCAPE.x
    };
    let list = v.settings.list_view;
    page::tiles(ui, list, items.len(), width, |ui, i| {
        let c = item_card(ui, v, &items[i], portrait, list);
        go = go
            .take()
            .or_else(|| card_go(c, items, i, prefer_source_selection));
    });
    if items.len() < g.total && page::load_more(ui, loading) {
        go = Some(Go::Reload(Load::Grid(g.next_page())));
    }
    go
}

/// The Filters drawer's sections, those the library has choices for; true
/// when a filter changed.
fn drawer(ui: &mut egui::Ui, g: &mut Grid, caps: CatalogCapabilities) -> bool {
    let facets = match std::mem::replace(&mut g.facets, Facets::Asked) {
        Facets::Got(f) => f,
        other => {
            match &other {
                Facets::Failed(e) => {
                    ui.label(
                        RichText::new(format!("{}  {e}", icons::WARNING_CIRCLE))
                            .color(theme::ERROR),
                    );
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr!("jf-asking")).color(theme::TEXT_2));
                    });
                }
            }
            g.facets = other;
            return false;
        }
    };
    let mut changed = false;
    let toggle = |list: &mut Vec<String>, name: &str| match list.iter().position(|x| x == name) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(name.to_string()),
    };
    let q = &mut g.query;
    let lists = &mut g.lists;
    let mut list = |ui: &mut egui::Ui,
                    title: &'static str,
                    hint: &str,
                    names: &[&str],
                    chosen: &mut Vec<String>| {
        if names.is_empty() {
            return false;
        }
        let choices: Vec<(&str, Option<usize>)> = names.iter().map(|n| (*n, None)).collect();
        let state = lists.entry(title).or_default();
        let on = |n: &str| chosen.iter().any(|c| c == n);
        let picked = page::filter_list(ui, title, hint, &choices, on, state);
        if let Some(name) = picked {
            toggle(chosen, name);
        }
        picked.is_some()
    };
    let genres: Vec<&str> = facets.genres.iter().map(String::as_str).collect();
    changed |= list(
        ui,
        tr!("filter-genres"),
        tr!("filter-find-genre"),
        &genres,
        &mut q.genres,
    );
    let decades = decades(&facets.years);
    if !decades.is_empty() {
        let on = decades_on(&q.years);
        page::filter_section(ui, tr!("filter-released"), |ui| {
            for d in decades {
                if page::filter_chip(ui, &tr!("filter-decade", decade = d), None, on.contains(&d)) {
                    if on.contains(&d) {
                        q.years.retain(|y| !(d..d + 10).contains(y));
                    } else {
                        q.years.extend(d..d + 10);
                    }
                    changed = true;
                }
            }
        });
    }
    // Series and folders have no width of their own.
    let videos = q.types.is_empty() || q.types.iter().any(|t| t.playable());
    if videos {
        page::filter_section(ui, tr!("adjust-resolution"), |ui| {
            for (w, label) in RESOLUTIONS {
                if matches!(w, CatalogWidth::AtLeast(w) if !caps.widths.contains(&w)) {
                    continue;
                }
                let on = q.width == Some(w);
                if page::filter_chip(ui, label, None, on) {
                    q.width = (!on).then_some(w);
                    changed = true;
                }
            }
        });
    }
    if videos && !facets.video_types.is_empty() {
        page::filter_section(ui, tr!("filter-video-type"), |ui| {
            for &t in &facets.video_types {
                let on = q.video_types.contains(&t);
                if page::filter_chip(ui, type_label(t), None, on) {
                    if on {
                        q.video_types.retain(|x| *x != t);
                    } else {
                        q.video_types.push(t);
                    }
                    changed = true;
                }
            }
        });
    }
    let studios: Vec<&str> = facets.studios.iter().map(String::as_str).collect();
    changed |= list(
        ui,
        tr!("filter-studios"),
        tr!("filter-find-studio"),
        &studios,
        &mut q.studios,
    );
    // The page's own tag is no choice.
    let tags: Vec<&str> = facets
        .tags
        .iter()
        .filter(|t| caps.tags && !g.base_tags.contains(t))
        .map(String::as_str)
        .collect();
    changed |= list(
        ui,
        tr!("filter-tags"),
        tr!("filter-find-tag"),
        &tags,
        &mut q.tags,
    );
    if facets.genres.is_empty() && facets.studios.is_empty() && tags.is_empty() && !videos {
        ui.label(RichText::new(tr!("jf-no-filters")).color(theme::TEXT_2));
    }
    g.facets = Facets::Got(facets);
    changed
}

/// Year, rating and other facts about an item.
fn item_facts(item: &CatalogItem) -> Vec<String> {
    let mut f = Vec::new();
    if let Some(y) = item.year {
        f.push(y.to_string());
    }
    if item.kind.playable()
        && let Some(d) = item.runtime
    {
        f.push(fmt_time(d));
    }
    if let Some(r) = &item.official_rating {
        f.push(r.clone());
    }
    if let Some(r) = item.community_rating {
        f.push(page::rating(r));
    }
    if let Some(b) = format_badge(item.shown_format()) {
        f.push(b);
    }
    if item.played {
        f.push(tr!("jf-watched").into());
    }
    f
}

/// The favourite and watched toggles.
fn mark_chips(ui: &mut egui::Ui, item: &CatalogItem, caps: CatalogCapabilities) -> Option<Go> {
    let mut go = None;
    let heart = if item.favorite {
        tr!("feed-favorite")
    } else {
        tr!("feed-add-favorite")
    };
    if caps.favorites && widgets::chip_icon(ui, Some(icons::HEART), heart, item.favorite).clicked()
    {
        go = Some(Go::Mark(item.id.clone(), Mark::Favorite, !item.favorite));
    }
    if widgets::chip_icon(ui, Some(icons::CHECK), tr!("jf-watched"), item.played).clicked() {
        go = Some(Go::Mark(item.id.clone(), Mark::Played, !item.played));
    }
    go
}

/// The start of a long text, cut at a word.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map(|(a, _)| a).unwrap_or(&cut);
    format!("{}…", cut.trim_end_matches([',', '.', ';']))
}

#[allow(clippy::too_many_arguments)]
fn series_page(
    ui: &mut egui::Ui,
    v: &mut View,
    series: &CatalogItem,
    seasons: &[CatalogItem],
    season: &mut Option<String>,
    episodes: &[CatalogItem],
    selected_episode: &mut Option<String>,
    next_up: Option<&CatalogItem>,
    caps: CatalogCapabilities,
    nuvio: bool,
    choose_source: bool,
) -> Option<Go> {
    let mut go = None;
    ui.add_space(4.0);
    let key = series
        .backdrop
        .clone()
        .or_else(|| series.landscape.clone())
        .or_else(|| series.poster.clone());
    page::banner(ui, v.thumbs, key.as_deref(), BANNER, |inner| {
        inner.add_space(14.0);
        let room = inner.available_width();
        widgets::title_line(
            inner,
            &series.name,
            theme::font(Weight::Bold, 40.0),
            Color32::WHITE,
            room,
        );
        let mut f = item_facts(series);
        if !seasons.is_empty() {
            f.push(tr!("count-seasons", count = seasons.len()));
        }
        page::facts(inner, &f);
        if !nuvio && let Some(o) = &series.overview {
            inner.add_space(4.0);
            page::prose(inner, &clip(o, 220));
        }
        inner.add_space(14.0);
        inner.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let play_episode = if nuvio {
                selected_episode
                    .as_deref()
                    .and_then(|id| episodes.iter().find(|episode| episode.id == id))
            } else {
                next_up
            };
            if let Some(n) = play_episode {
                let ep = n.episode_label().unwrap_or_default();
                let label = if nuvio {
                    tr!("jf-play-episode", episode = ep.as_str())
                } else if n.position > 1.0 {
                    tr!("jf-resume-episode", episode = ep.as_str())
                } else {
                    tr!("jf-play-episode", episode = ep.as_str())
                };
                if widgets::button(ui, Some(icons::PLAY), &label, Kind::Primary).clicked() {
                    go = Some(if choose_source {
                        Go::Sources(n.clone())
                    } else {
                        Go::Play(n.clone(), false)
                    });
                }
            }
            go = go.take().or(mark_chips(ui, series, caps));
        });
    });
    ui.add_space(18.0);
    if nuvio {
        if let Some(overview) = &series.overview {
            ui.group(|ui| {
                widgets::section_label(ui, tr!("nuvio-synopsis"));
                page::prose(ui, overview);
            });
            ui.add_space(14.0);
        }
        if !series.cast_members.is_empty() {
            nuvio_cast(ui, v, &series.cast_members);
        }
        let crew: Vec<_> = series
            .people
            .iter()
            .filter(|(_, role)| matches!(role.as_str(), "Director" | "Writer" | "Producer"))
            .map(|(name, role)| format!("{name} ({role})"))
            .collect();
        if !crew.is_empty() {
            widgets::section_label(ui, tr!("jf-crew"));
            ui.label(crew.join("  ·  "));
            ui.add_space(14.0);
        }
    }
    if !seasons.is_empty() {
        if nuvio {
            widgets::section_label(ui, tr!("nuvio-seasons"));
            ui.add_space(8.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for s in seasons {
                let selected = season.as_deref() == Some(s.id.as_str());
                if widgets::chip(ui, &s.name, selected).clicked() && !selected {
                    *season = Some(s.id.clone());
                    *selected_episode = None;
                    go = Some(Go::Reload(Load::Episodes {
                        series: series.id.clone(),
                        season: s.id.clone(),
                    }));
                }
            }
        });
        ui.add_space(12.0);
    }
    if nuvio && !episodes.is_empty() {
        ui.horizontal(|ui| {
            widgets::section_label(ui, tr!("nuvio-episodes"));
            if let Some(selected) = selected_episode
                .as_deref()
                .and_then(|id| episodes.iter().find(|episode| episode.id == id))
            {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(tr!(
                        "nuvio-selected-episode",
                        episode = selected.episode_label().unwrap_or_default()
                    ))
                    .color(theme::TEXT_2),
                );
                if widgets::button(
                    ui,
                    Some(icons::PLAY),
                    &tr!(
                        "jf-play-episode",
                        episode = selected.episode_label().unwrap_or_default()
                    ),
                    Kind::Primary,
                )
                .clicked()
                {
                    go = Some(if choose_source {
                        Go::Sources(selected.clone())
                    } else {
                        Go::Play(selected.clone(), false)
                    });
                }
            }
        });
        ui.add_space(8.0);
    }
    for e in episodes {
        let selected = nuvio && selected_episode.as_deref() == Some(e.id.as_str());
        let (play, more) = episode_row(ui, v, e, selected);
        if play {
            if nuvio {
                *selected_episode = Some(e.id.clone());
            } else {
                go = Some(if choose_source {
                    Go::Sources(e.clone())
                } else {
                    Go::Play(e.clone(), false)
                });
            }
        }
        if more {
            go = Some(Go::Details(e.clone()));
        }
    }
    ui.add_space(20.0);
    go
}

/// One episode: still, number and title, facts, the start of its story;
/// returns (play clicked, details clicked).
fn episode_row(ui: &mut egui::Ui, v: &mut View, e: &CatalogItem, selected: bool) -> (bool, bool) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 132.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return (false, false);
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(14),
        if selected {
            theme::ACCENT.gamma_multiply(0.22 + t * 0.16)
        } else {
            theme::SURFACE.gamma_multiply(t)
        },
    );
    let thumb =
        egui::Rect::from_min_size(rect.min + Vec2::new(10.0, 12.0), Vec2::new(192.0, 108.0));
    page::picture(
        ui,
        v.thumbs,
        e.landscape.as_deref().or(e.poster.as_deref()),
        thumb,
        10,
        icons::FILM_STRIP,
    );
    let painter = ui.painter();
    if let Some(p) = e.progress().filter(|p| *p > 0.005) {
        let bar = egui::Rect::from_min_max(
            egui::pos2(thumb.left() + 8.0, thumb.bottom() - 8.0),
            egui::pos2(thumb.right() - 8.0, thumb.bottom() - 4.0),
        );
        painter.rect_filled(
            bar,
            egui::CornerRadius::same(2),
            Color32::from_black_alpha(140),
        );
        let mut done = bar;
        done.set_width(bar.width() * p);
        painter.rect_filled(done, egui::CornerRadius::same(2), theme::ACCENT);
    }
    if t > 0.01 {
        painter.circle_filled(
            thumb.center(),
            24.0,
            Color32::from_black_alpha((t * 150.0) as u8),
        );
        widgets::play_mark(
            painter,
            thumb.center(),
            20.0,
            Color32::from_white_alpha((t * 255.0) as u8),
        );
    }
    let left = thumb.right() + 18.0;
    let width = rect.right() - left - 70.0;
    let text = |s: String, font: egui::FontId, color: Color32, rows: usize| {
        let mut job =
            egui::text::LayoutJob::single_section(s, egui::TextFormat::simple(font, color));
        job.wrap = egui::text::TextWrapping {
            max_width: width,
            max_rows: rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        ui.fonts(|f| f.layout_job(job))
    };
    let title = match e.index {
        Some(n) => format!("{n}. {}", e.name),
        None => e.name.clone(),
    };
    let mut facts = Vec::new();
    if let Some(d) = e.runtime {
        facts.push(fmt_time(d));
    }
    if e.position > 1.0
        && let Some(d) = e.runtime
    {
        let left = fmt_time(d - e.position);
        facts.push(tr!("jf-time-left", time = left));
    }
    if let Some(b) = vr_badge(e) {
        facts.push(b);
    }
    let full_title = title.clone();
    let title = text(title, theme::font(Weight::SemiBold, 18.0), theme::TEXT, 1);
    let line = egui::Rect::from_min_size(egui::pos2(left, rect.top() + 14.0), title.size());
    // A title cut short shows whole while it is pointed at.
    let resp = if title.elided && resp.hover_pos().is_some_and(|p| line.contains(p)) {
        resp.tip_over(&full_title, line)
    } else {
        resp
    };
    let facts = text(
        facts.join("  ·  "),
        theme::font(Weight::Regular, 15.0),
        theme::TEXT_2,
        1,
    );
    let story = text(
        e.overview.clone().unwrap_or_default(),
        theme::font(Weight::Regular, 15.0),
        theme::TEXT_3,
        2,
    );
    let painter = ui.painter();
    painter.galley(egui::pos2(left, rect.top() + 14.0), title, theme::TEXT);
    painter.galley(egui::pos2(left, rect.top() + 40.0), facts, theme::TEXT_2);
    painter.galley(egui::pos2(left, rect.top() + 64.0), story, theme::TEXT_3);
    if e.played {
        painter.text(
            egui::pos2(rect.right() - 60.0, rect.center().y),
            Align2::CENTER_CENTER,
            icons::CHECK_CIRCLE,
            theme::icon_fill(26.0),
            theme::ACCENT_HOVER,
        );
    }
    let more = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 24.0, rect.center().y),
        Vec2::splat(36.0),
    );
    let more_resp = ui.interact(more, resp.id.with("more"), Sense::click());
    let m = ui
        .ctx()
        .animate_bool_with_time(more_resp.id, more_resp.hovered(), 0.12);
    let painter = ui.painter();
    painter.circle_filled(
        more.center(),
        18.0,
        Color32::from_white_alpha((m * 20.0) as u8),
    );
    painter.text(
        more.center(),
        Align2::CENTER_CENTER,
        icons::DOTS_THREE,
        theme::icon(24.0),
        theme::TEXT_2.lerp_to_gamma(Color32::WHITE, m.max(t * 0.6)),
    );
    let more_clicked = more_resp.tip(tr!("jf-details")).clicked();
    (resp.clicked() && !more_clicked, more_clicked)
}

/// A film's, episode's or video's page.
fn details(
    ui: &mut egui::Ui,
    v: &mut View,
    source: &str,
    item: &mut CatalogItem,
    caps: CatalogCapabilities,
    pre_show_count: &mut u8,
) -> Option<Go> {
    let mut go = None;
    let nuvio = v
        .services
        .opener
        .source(source)
        .is_some_and(|src| src.kind() == fp_sources::SourceKind::Nuvio);
    let select_source = nuvio
        && !v.settings.nuvio_auto_source
        && !v
            .services
            .source_config(source)
            .and_then(|config| match config {
                fp_sources::SourceConfig::Nuvio(config) => Some(config.skip_source_selection),
                _ => None,
            })
            .unwrap_or(false);
    ui.add_space(4.0);
    let key = item
        .backdrop
        .clone()
        .or_else(|| item.landscape.clone())
        .or_else(|| item.poster.clone());
    if nuvio {
        go = nuvio_details_hero(
            ui,
            v,
            item,
            caps,
            select_source,
            key.as_deref(),
            pre_show_count,
        );
    } else {
        page::banner(ui, v.thumbs, key.as_deref(), BANNER, |inner| {
            inner.add_space(14.0);
            if let (Some(series), Some(ep)) = (&item.series_name, item.episode_label()) {
                widgets::section_label(inner, &format!("{series} · {ep}"));
            }
            let room = inner.available_width();
            widgets::title_line(
                inner,
                &item.name,
                theme::font(Weight::Bold, 40.0),
                Color32::WHITE,
                room,
            );
            page::facts(inner, &item_facts(item));
            inner.add_space(16.0);
            inner.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let resume = item.position > 1.0;
                let label = if resume {
                    tr!("jf-resume-from", time = fmt_time(item.position))
                } else {
                    tr!("player-play").to_string()
                };
                if widgets::button(ui, Some(icons::PLAY), &label, Kind::Primary).clicked() {
                    go = Some(if select_source {
                        Go::Sources(item.clone())
                    } else if *pre_show_count > 0 && item.kind == CatalogKind::Movie {
                        Go::PlayWithPreshow(item.clone(), false, *pre_show_count)
                    } else {
                        Go::Play(item.clone(), false)
                    });
                }
                if let Some(url) = &item.trailer_url
                    && widgets::button(
                        ui,
                        Some(icons::PLAY),
                        tr!("nuvio-trailer-preview"),
                        Kind::Secondary,
                    )
                    .clicked()
                {
                    go = Some(Go::Trailer(url.clone()));
                }
                if resume
                    && widgets::button(
                        ui,
                        Some(icons::ARROW_COUNTER_CLOCKWISE),
                        tr!("jf-start-over"),
                        Kind::Secondary,
                    )
                    .clicked()
                {
                    go = Some(if select_source {
                        Go::Sources(item.clone())
                    } else {
                        Go::Play(item.clone(), true)
                    });
                }
            });
            if matches!(
                item.kind,
                CatalogKind::Movie
                    | CatalogKind::Episode
                    | CatalogKind::Video
                    | CatalogKind::MusicVideo
            ) {
                inner.add_space(8.0);
                inner.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let button = |ui: &mut egui::Ui, icon, label| {
                        widgets::button(ui, Some(icon), label, Kind::Secondary).clicked()
                    };
                    if button(ui, icons::SKIP_FORWARD, tr!("jf-play-next")) {
                        go = Some(Go::Queue(item.clone(), true));
                    }
                    if button(ui, icons::QUEUE, tr!("jf-add-to-queue")) {
                        go = Some(Go::Queue(item.clone(), false));
                    }
                    if button(ui, icons::PLAYLIST, tr!("jf-add-to-playlist")) {
                        go = Some(Go::AddToPlaylist(item.clone()));
                    }
                    let parts = super::downloads::Parts {
                        state: v.state,
                        services: v.services,
                        actions: v.actions,
                    };
                    super::downloads::button(ui, parts, &request(source, item, false), &item.name);
                    if item.can_delete && super::delete_button(ui, v.state, &item.location) {
                        go = Some(Go::Delete(item.clone()));
                    }
                });
            }
            inner.add_space(8.0);
            inner.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                go = go.take().or(mark_chips(ui, item, caps));
                if item.kind == CatalogKind::Episode
                    && let Some(id) = &item.series_id
                    && widgets::chip_icon(ui, Some(icons::MONITOR_PLAY), tr!("jf-series"), false)
                        .clicked()
                {
                    go = Some(Go::Open(CatalogItem {
                        id: id.clone(),
                        name: item.series_name.clone().unwrap_or_default(),
                        kind: CatalogKind::Series,
                        ..CatalogItem::default()
                    }));
                }
            });
        });
    }
    if item.kind == CatalogKind::Movie {
        preshow_section(ui, item, pre_show_count, select_source, &mut go);
    }
    ui.add_space(20.0);
    ui.set_max_width(1100.0);
    if !nuvio && item.versions.len() > 1 {
        if let Some(version) = version_chips(ui, item) {
            item.version = version.clone();
            go = Some(Go::Version(item.location.clone(), version));
        }
        ui.add_space(14.0);
    }
    if nuvio {
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                widgets::section_label(ui, tr!("nuvio-synopsis"));
                if let Some(overview) = &item.overview {
                    page::prose(ui, overview);
                }
            });
            columns[1].group(|ui| {
                widgets::section_label(ui, tr!("nuvio-ratings"));
                if let Some(rating) = item.community_rating {
                    ui.label(tr!("nuvio-rating-imdb", rating = format!("{rating:.1}")));
                }
                if let Some(rating) = &item.official_rating {
                    ui.label(tr!("nuvio-rating-age", rating = rating.as_str()));
                }
            });
        });
        ui.add_space(18.0);
    } else if let Some(o) = &item.overview {
        page::prose(ui, o);
        ui.add_space(14.0);
    }
    let line = |ui: &mut egui::Ui, label: &str, text: String| {
        if text.is_empty() {
            return;
        }
        widgets::section_label(ui, label);
        ui.label(RichText::new(text).color(theme::TEXT_2));
        ui.add_space(10.0);
    };
    line(ui, tr!("filter-genres"), item.genres.join("  ·  "));
    let (cast, crew): (Vec<_>, Vec<_>) = item
        .people
        .iter()
        .partition(|(_, role)| !matches!(role.as_str(), "Director" | "Writer" | "Producer"));
    if nuvio && !item.cast_members.is_empty() {
        nuvio_cast(ui, v, &item.cast_members);
    } else {
        line(
            ui,
            tr!("jf-cast"),
            cast.iter()
                .take(12)
                .map(|(n, r)| {
                    if r.is_empty() || r == "Actor" {
                        n.clone()
                    } else {
                        format!("{n} ({r})")
                    }
                })
                .collect::<Vec<_>>()
                .join(",  "),
        );
    }
    line(
        ui,
        tr!("jf-crew"),
        crew.iter()
            .map(|(n, r)| format!("{n} ({r})"))
            .collect::<Vec<_>>()
            .join(",  "),
    );
    line(ui, tr!("filter-studios"), item.studios.join("  ·  "));
    for (label, value) in &item.details {
        line(ui, label, value.clone());
    }
    if !item.links.is_empty() {
        widgets::section_label(ui, tr!("nuvio-links"));
        for (name, url) in &item.links {
            ui.hyperlink_to(name, url);
        }
        ui.add_space(10.0);
    }
    if caps.tags && !item.tags.is_empty() {
        widgets::section_label(ui, tr!("filter-tags"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for t in &item.tags {
                if widgets::chip(ui, t, false).clicked() {
                    go = Some(Go::Tag(t.clone()));
                }
            }
        });
    }
    ui.add_space(20.0);
    go
}

fn nuvio_cast(ui: &mut egui::Ui, v: &mut View, cast: &[fp_sources::CatalogCastMember]) {
    widgets::section_label(ui, tr!("jf-cast"));
    let show = |ui: &mut egui::Ui, members: &[fp_sources::CatalogCastMember], v: &mut View| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for member in members {
                let (card, response) =
                    ui.allocate_exact_size(Vec2::new(150.0, 156.0), Sense::hover());
                ui.painter()
                    .rect_filled(card, egui::CornerRadius::same(10), theme::SURFACE);
                let picture = egui::Rect::from_min_size(
                    card.min + Vec2::new(6.0, 6.0),
                    Vec2::new(138.0, 94.0),
                );
                page::picture(
                    ui,
                    v.thumbs,
                    member.photo.as_deref(),
                    picture,
                    8,
                    icons::USER,
                );
                let name = widgets::one_line(
                    ui.painter(),
                    member.name.clone(),
                    theme::font(Weight::SemiBold, 15.0),
                    theme::TEXT,
                    136.0,
                );
                ui.painter()
                    .galley(card.min + Vec2::new(7.0, 105.0), name, theme::TEXT);
                if let Some(character) = &member.character {
                    let role = widgets::one_line(
                        ui.painter(),
                        tr!("nuvio-cast-role", character = character.as_str()),
                        theme::font(Weight::Regular, 13.0),
                        theme::TEXT_2,
                        136.0,
                    );
                    ui.painter()
                        .galley(card.min + Vec2::new(7.0, 128.0), role, theme::TEXT_2);
                }
                let tooltip = member.character.as_ref().map_or_else(
                    || member.name.clone(),
                    |role| {
                        tr!(
                            "nuvio-cast-member",
                            name = member.name.as_str(),
                            character = role.as_str()
                        )
                    },
                );
                response.tip(&tooltip);
            }
        });
    };
    show(ui, &cast[..cast.len().min(5)], v);
    if cast.len() > 5 {
        ui.collapsing(tr!("nuvio-cast-more"), |ui| show(ui, &cast[5..], v));
    }
    ui.add_space(14.0);
}

fn nuvio_details_hero(
    ui: &mut egui::Ui,
    v: &mut View,
    item: &CatalogItem,
    caps: CatalogCapabilities,
    select_source: bool,
    art: Option<&str>,
    pre_show_count: &mut u8,
) -> Option<Go> {
    let mut go = None;
    let image_width = (ui.available_width() * 0.42).clamp(280.0, 600.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(image_width, image_width * 9.0 / 16.0),
            Sense::hover(),
        );
        page::picture(ui, v.thumbs, art, rect, 16, icons::FILM_STRIP);
        ui.add_space(22.0);
        ui.vertical(|ui| {
            if let (Some(series), Some(ep)) = (&item.series_name, item.episode_label()) {
                widgets::section_label(ui, &format!("{series} · {ep}"));
            }
            let room = ui.available_width();
            widgets::title_line(
                ui,
                &item.name,
                theme::font(Weight::Bold, 40.0),
                Color32::WHITE,
                room,
            );
            page::facts(ui, &item_facts(item));
            ui.add_space(20.0);
            ui.horizontal_wrapped(|ui| {
                if widgets::button(ui, Some(icons::PLAY), tr!("player-play"), Kind::Primary)
                    .clicked()
                {
                    go = Some(if select_source {
                        Go::Sources(item.clone())
                    } else if *pre_show_count > 0 && item.kind == CatalogKind::Movie {
                        Go::PlayWithPreshow(item.clone(), false, *pre_show_count)
                    } else {
                        Go::Play(item.clone(), false)
                    });
                }
                if let Some(url) = &item.trailer_url
                    && widgets::button(
                        ui,
                        Some(icons::PLAY),
                        tr!("nuvio-trailer-preview"),
                        Kind::Secondary,
                    )
                    .clicked()
                {
                    go = Some(Go::Trailer(url.clone()));
                }
                go = go.take().or(mark_chips(ui, item, caps));
            });
        });
    });
    go
}

fn preshow_section(
    ui: &mut egui::Ui,
    item: &CatalogItem,
    pre_show_count: &mut u8,
    select_source: bool,
    go: &mut Option<Go>,
) {
    ui.add_space(18.0);
    widgets::section_label(ui, tr!("nuvio-preshow-title"));
    ui.label(tr!("nuvio-preshow-desc"));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("details-preshow", &item.id))
            .selected_text(if *pre_show_count == u8::MAX {
                tr!("nuvio-preshow-random").to_owned()
            } else if *pre_show_count == 0 {
                tr!("nuvio-preshow-off").to_owned()
            } else {
                tr!("nuvio-preshow-count", count = usize::from(*pre_show_count))
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(pre_show_count, 0, tr!("nuvio-preshow-off"));
                ui.selectable_value(pre_show_count, u8::MAX, tr!("nuvio-preshow-random"));
                for count in 1..=5 {
                    ui.selectable_value(
                        pre_show_count,
                        count,
                        tr!("nuvio-preshow-count", count = usize::from(count)),
                    );
                }
            });
        if *pre_show_count > 0
            && widgets::button(
                ui,
                Some(icons::PLAY),
                tr!("nuvio-preshow-play"),
                Kind::Secondary,
            )
            .clicked()
        {
            *go = Some(if select_source {
                Go::Sources(item.clone())
            } else {
                Go::PlayWithPreshow(item.clone(), true, *pre_show_count)
            });
        }
    });
}

fn source_choices(
    ui: &mut egui::Ui,
    v: &mut View,
    source: &str,
    item: &CatalogItem,
    loading: bool,
    provider: &mut Option<String>,
    pre_show_count: u8,
) -> Option<Go> {
    let width = ui.available_width().clamp(1.0, 1240.0);
    ui.set_max_width(width);
    let compact = width < 900.0;
    let short = ui.ctx().screen_rect().height() < 480.0;
    let image = item
        .backdrop
        .as_deref()
        .or(item.landscape.as_deref())
        .or(item.poster.as_deref());
    let banner_height = if short {
        64.0
    } else if compact {
        100.0
    } else {
        172.0
    };
    page::banner(ui, v.thumbs, image, banner_height, |ui| {
        let heading = match item.kind {
            CatalogKind::Episode => tr!("nuvio-episode-sources"),
            CatalogKind::Series => tr!("nuvio-series-sources"),
            _ => tr!("nuvio-movie-sources"),
        };
        if !short {
            widgets::section_label(ui, heading);
            ui.add_space(3.0);
        }
        ui.label(
            RichText::new(item.full_title())
                .font(theme::font(
                    Weight::Bold,
                    if short {
                        24.0
                    } else if compact {
                        32.0
                    } else {
                        46.0
                    },
                ))
                .color(theme::TEXT),
        );
        let facts = card_facts(item);
        if !short && !facts.is_empty() {
            ui.label(
                RichText::new(facts)
                    .font(theme::font(
                        Weight::Medium,
                        if compact { 16.0 } else { 21.0 },
                    ))
                    .color(theme::TEXT_2),
            );
        }
    });
    ui.add_space(10.0);

    let mut providers = Vec::<String>::new();
    for version in &item.versions {
        let name = version.presentation().provider;
        if !name.is_empty() && !providers.contains(&name) {
            providers.push(name);
        }
    }
    if provider
        .as_ref()
        .is_some_and(|selected| !providers.contains(selected))
    {
        *provider = None;
    }
    let mut filter_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
        if widgets::chip(ui, tr!("nuvio-all-sources"), provider.is_none()).clicked() {
            filter_changed = provider.is_some();
            *provider = None;
        }
        for name in &providers {
            if widgets::chip(ui, name, provider.as_ref() == Some(name)).clicked() {
                filter_changed = provider.as_ref() != Some(name);
                *provider = Some(name.clone());
            }
        }
    });
    if filter_changed {
        ui.scroll_to_cursor(Some(egui::Align::Min));
    }
    ui.add_space(8.0);
    let versions = sorted_source_versions(&item.versions, provider.as_deref());
    widgets::section_label(ui, &tr!("nuvio-source-count", count = versions.len()));
    ui.add_space(8.0);
    let all_blocked = versions.iter().all(|version| version.unavailable);

    if versions.is_empty() {
        if item.versions.is_empty() && loading {
            ui.label(tr!("nuvio-sources-loading"));
            for index in 0..3 {
                ui.push_id(
                    ("nuvio-stream-placeholder", source, &item.id, index),
                    |ui| {
                        egui::Frame::new()
                            .fill(theme::SURFACE)
                            .corner_radius(egui::CornerRadius::same(14))
                            .inner_margin(egui::Margin::symmetric(20, 20))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    [ui.available_width(), 28.0],
                                    egui::Label::new(
                                        RichText::new(" ").background_color(theme::SURFACE_2),
                                    ),
                                );
                            });
                    },
                );
                ui.add_space(8.0);
            }
        } else if item.versions.is_empty() {
            page::empty_state(
                ui,
                icons::MAGNIFYING_GLASS,
                tr!("nuvio-no-sources"),
                tr!("nuvio-no-sources-desc"),
                |_| {},
            );
        } else {
            ui.horizontal(|ui| {
                ui.label(tr!("nuvio-no-matching-sources"));
                if widgets::button(ui, None, tr!("nuvio-all-sources"), Kind::Secondary).clicked() {
                    *provider = None;
                }
            });
        }
        return None;
    }

    let mut selected = None;
    for version in versions {
        let presentation = version.presentation();
        let unavailable = version.unavailable;
        let row_height = if compact {
            if presentation.description.is_some() || unavailable {
                112.0
            } else {
                88.0
            }
        } else if presentation.description.is_some() || unavailable {
            92.0
        } else {
            76.0
        };
        let frame = egui::Frame::new()
            .fill(theme::SURFACE)
            .corner_radius(egui::CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.set_min_height(row_height - 20.0);
                if compact {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if presentation.provider.is_empty() {
                                    &presentation.headline
                                } else {
                                    &presentation.provider
                                })
                                .font(theme::font(Weight::Bold, 20.0))
                                .color(theme::TEXT),
                            );
                            if !presentation.headline.is_empty()
                                && !presentation.provider.is_empty()
                            {
                                ui.label(
                                    RichText::new(&presentation.headline)
                                        .font(theme::font(Weight::Regular, 16.0))
                                        .color(theme::TEXT_2),
                                );
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            source_row_action(ui);
                        });
                    });
                    ui.add_space(4.0);
                    let mut quality = presentation.quality.clone();
                    if let Some(format) = format_badge(version.format) {
                        if !quality.is_empty() {
                            quality.push_str(" · ");
                        }
                        quality.push_str(&format);
                    }
                    let metrics = [
                        if quality.is_empty() {
                            tr!("nuvio-unknown").to_owned()
                        } else {
                            quality
                        },
                        if presentation.audio.is_empty() {
                            tr!("nuvio-unknown").to_owned()
                        } else {
                            audio_summary(&presentation.audio)
                        },
                        presentation
                            .size
                            .clone()
                            .unwrap_or_else(|| tr!("nuvio-unknown").into()),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for metric in metrics {
                            ui.label(RichText::new(metric).color(theme::TEXT_2));
                        }
                    });
                    if let Some(description) = &presentation.description {
                        ui.label(RichText::new(description).color(theme::TEXT_2));
                    }
                } else {
                    let usable = (width - 88.0).max(1.0);
                    let provider_w = usable * 0.36;
                    let quality_w = usable * 0.26;
                    let audio_w = usable * 0.20;
                    let size_w = usable - provider_w - quality_w - audio_w;
                    ui.horizontal(|ui| {
                        ui.allocate_ui(Vec2::new(provider_w, row_height - 20.0), |ui| {
                            ui.vertical_centered_justified(|ui| {
                                ui.label(
                                    RichText::new(if presentation.provider.is_empty() {
                                        &presentation.headline
                                    } else {
                                        &presentation.provider
                                    })
                                    .font(theme::font(Weight::Bold, 20.0))
                                    .color(theme::TEXT),
                                );
                                if !presentation.headline.is_empty()
                                    && !presentation.provider.is_empty()
                                {
                                    ui.label(
                                        RichText::new(&presentation.headline)
                                            .font(theme::font(Weight::Regular, 16.0))
                                            .color(theme::TEXT_2),
                                    );
                                }
                            });
                        });
                        ui.allocate_ui(Vec2::new(quality_w, row_height - 20.0), |ui| {
                            ui.vertical_centered_justified(|ui| {
                                let mut quality = presentation.quality.clone();
                                if let Some(format) = format_badge(version.format) {
                                    if !quality.is_empty() {
                                        quality.push_str(" · ");
                                    }
                                    quality.push_str(&format);
                                }
                                ui.label(
                                    RichText::new(if quality.is_empty() {
                                        tr!("nuvio-unknown").to_owned()
                                    } else {
                                        quality
                                    })
                                    .font(theme::font(Weight::SemiBold, 17.0))
                                    .color(theme::TEXT),
                                );
                            });
                        });
                        ui.allocate_ui(Vec2::new(audio_w, row_height - 20.0), |ui| {
                            ui.vertical_centered_justified(|ui| {
                                if presentation.audio.is_empty() {
                                    ui.label(tr!("nuvio-unknown"));
                                } else {
                                    ui.label(audio_summary(&presentation.audio))
                                        .tip(&presentation.audio.join(", "));
                                }
                            });
                        });
                        ui.allocate_ui(Vec2::new(size_w, row_height - 20.0), |ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(
                                            presentation
                                                .size
                                                .as_deref()
                                                .unwrap_or(tr!("nuvio-unknown")),
                                        )
                                        .font(theme::font(Weight::SemiBold, 17.0))
                                        .color(theme::TEXT),
                                    );
                                },
                            );
                        });
                        ui.allocate_ui(Vec2::new(48.0, row_height - 20.0), |ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                source_row_action,
                            );
                        });
                    });
                    if let Some(description) = &presentation.description {
                        ui.label(RichText::new(description).color(theme::TEXT_2));
                    }
                }
                if unavailable {
                    ui.label(
                        RichText::new(
                            presentation
                                .unavailable_reason
                                .as_deref()
                                .unwrap_or(tr!("nuvio-source-unavailable")),
                        )
                        .color(theme::TEXT_2),
                    );
                }
            });
        let rect = frame.response.rect;
        let response = ui.interact(
            rect,
            ui.id()
                .with(("nuvio-stream", source, &item.id, &version.id)),
            if unavailable {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        paint_source_action(ui, rect, unavailable, &response);
        if response.hovered() || response.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(2.0),
                egui::CornerRadius::same(12),
                egui::Stroke::new(3.0_f32, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        if response.clicked() {
            selected = stream_choice(item, version, pre_show_count);
        }
        ui.add_space(8.0);
    }
    if all_blocked {
        ui.horizontal(|ui| {
            if provider.is_some() {
                if widgets::button(ui, None, tr!("nuvio-all-sources"), Kind::Secondary).clicked() {
                    *provider = None;
                }
            } else if widgets::button(
                ui,
                Some(icons::ARROWS_CLOCKWISE),
                tr!("feed-refresh"),
                Kind::Secondary,
            )
            .clicked()
            {
                selected = Some(Go::Reload(Load::Item {
                    id: item.id.clone(),
                }));
            }
        });
    }
    selected
}

fn sorted_source_versions<'a>(
    versions: &'a [fp_sources::CatalogVersion],
    provider: Option<&str>,
) -> Vec<&'a fp_sources::CatalogVersion> {
    let mut visible: Vec<_> = versions
        .iter()
        .filter(|version| {
            provider.is_none_or(|selected| version.presentation().provider == selected)
        })
        .collect();
    visible.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| b.height.cmp(&a.height)));
    visible
}

fn stream_choice(
    item: &CatalogItem,
    version: &fp_sources::CatalogVersion,
    pre_show_count: u8,
) -> Option<Go> {
    if version.unavailable {
        return None;
    }
    if pre_show_count > 0 && item.kind == CatalogKind::Movie {
        Some(Go::PlayStreamWithPreshow(
            item.clone(),
            version.id.clone(),
            pre_show_count,
        ))
    } else {
        Some(Go::PlayStream(item.clone(), version.id.clone()))
    }
}

fn audio_summary(audio: &[String]) -> String {
    let shown = audio
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ");
    if audio.len() > 2 {
        format!("{shown} +{}", audio.len() - 2)
    } else {
        shown
    }
}

fn source_row_action(ui: &mut egui::Ui) {
    ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
}

fn paint_source_action(
    ui: &egui::Ui,
    row: egui::Rect,
    unavailable: bool,
    response: &egui::Response,
) {
    if !unavailable && !response.hovered() && !response.has_focus() {
        return;
    }
    let center = egui::pos2(row.right() - 40.0, row.center().y);
    let color = if unavailable {
        theme::TEXT_2
    } else if response.is_pointer_button_down_on() {
        theme::ACCENT_PRESSED
    } else {
        theme::ACCENT
    };
    ui.painter().circle_filled(center, 20.0, color);
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        if unavailable { icons::X } else { icons::PLAY },
        theme::icon_fill(16.0),
        theme::BG,
    );
}

fn legacy_source_choices(
    ui: &mut egui::Ui,
    item: &CatalogItem,
    loading: bool,
    provider: &mut Option<String>,
    pre_show_count: u8,
) -> Option<Go> {
    let width = ui.available_width().min(1240.0);
    ui.set_max_width(width);
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(theme::SURFACE_2)
        .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
        .corner_radius(egui::CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(22, 18))
        .show(ui, |ui| {
            widgets::section_label(
                ui,
                match item.kind {
                    CatalogKind::Episode => "Episode sources",
                    CatalogKind::Series => "Show sources",
                    _ => "Movie sources",
                },
            );
            widgets::title_line(
                ui,
                &item.name,
                theme::font(Weight::Bold, 34.0),
                Color32::WHITE,
                ui.available_width(),
            );
            ui.label(RichText::new("Available streams").color(theme::TEXT_2));
        });
    ui.add_space(14.0);
    if item.versions.is_empty() {
        ui.label(if loading {
            "Loading sources…"
        } else {
            "No playback sources available"
        });
        return None;
    }
    let mut providers = Vec::<String>::new();
    for version in &item.versions {
        let name = source_provider(&version.name).to_owned();
        if !providers.iter().any(|p| p == &name) {
            providers.push(name);
        }
    }
    if provider
        .as_ref()
        .is_some_and(|selected| !providers.iter().any(|name| name == selected))
    {
        *provider = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        if widgets::chip(ui, tr!("nuvio-all-sources"), provider.is_none()).clicked() {
            *provider = None;
        }
        for name in &providers {
            if widgets::chip(ui, name, provider.as_ref() == Some(name)).clicked() {
                *provider = Some(name.clone());
            }
        }
    });
    ui.add_space(12.0);
    let mut versions: Vec<_> = item
        .versions
        .iter()
        .filter(|version| {
            provider
                .as_deref()
                .is_none_or(|selected| source_provider(&version.name) == selected)
        })
        .collect();
    versions.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| b.height.cmp(&a.height)));
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_label(ui, "Available streams");
            ui.label(RichText::new(format!("{} streams", versions.len())).color(theme::TEXT_2));
        });
        ui.add_space(16.0);
        ui.label(RichText::new("Size ↓ · Resolution ↓").color(theme::TEXT_2));
    });
    ui.add_space(10.0);
    let mut selected = None;
    for version in versions {
        let headline = source_headline(&version.name);
        let width = ui.available_width();
        let mut text = egui::text::LayoutJob::default();
        text.wrap.max_width = (width - 76.0).max(1.0);
        text.wrap.max_rows = 3;
        text.wrap.overflow_character = Some('…');
        text.append(
            &headline.split_whitespace().collect::<Vec<_>>().join(" "),
            0.0,
            egui::TextFormat::simple(theme::font(Weight::Bold, 18.0), theme::TEXT),
        );
        if let Some(description) = version.description.as_deref().filter(|v| !v.is_empty()) {
            let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
            text.append(
                &format!("\n{description}"),
                0.0,
                egui::TextFormat::simple(theme::font(Weight::Regular, 14.0), theme::TEXT_2),
            );
        }
        if let Some(size) = version.size {
            text.append(
                &format!("\n{:.2} GB", size as f64 / 1e9),
                0.0,
                egui::TextFormat::simple(theme::font(Weight::Regular, 14.0), theme::TEXT_2),
            );
        }
        let galley = ui.painter().layout_job(text);
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(width, (galley.size().y + 14.0).max(54.0)),
            Sense::click(),
        );
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(14),
            if response.hovered() {
                theme::SURFACE_3
            } else {
                theme::SURFACE
            },
        );
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.galley(
            egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0),
            galley,
            theme::TEXT,
        );
        painter.text(
            egui::pos2(rect.right() - 26.0, rect.center().y),
            Align2::CENTER_CENTER,
            icons::PLAY,
            theme::icon_fill(18.0),
            theme::TEXT,
        );
        if response.clicked() {
            selected = Some(if pre_show_count > 0 && item.kind == CatalogKind::Movie {
                Go::PlayStreamWithPreshow(item.clone(), version.id.clone(), pre_show_count)
            } else {
                Go::PlayStream(item.clone(), version.id.clone())
            });
        }
        ui.add_space(6.0);
    }
    selected
}

fn source_provider(name: &str) -> &str {
    name.split_once(" · ")
        .map_or(name, |(provider, _)| provider)
}

fn source_headline(name: &str) -> &str {
    name.split_once(" · ")
        .map_or(name, |(_, headline)| headline)
}

/// The versions the server keeps of a film or video (4K and 1080p, a
/// director's cut); the one clicked, to play it from wherever it is opened.
fn version_chips(ui: &mut egui::Ui, item: &CatalogItem) -> Option<Option<String>> {
    let mut chosen = None;
    widgets::section_label(ui, tr!("jf-version"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        if widgets::chip(ui, tr!("jf-version-automatic"), item.version.is_none())
            .tip(tr!("jf-version-automatic-tip"))
            .clicked()
        {
            chosen = Some(None);
        }
        for version in &item.versions {
            let on = item.version.as_deref() == Some(version.id.as_str());
            let label = match format_badge(version.format) {
                Some(b) => format!("{} · {b}", version.label()),
                None => version.label(),
            };
            if widgets::chip(ui, &label, on).clicked() {
                chosen = Some(Some(version.id.clone()));
            }
        }
    });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nuvio_discovery_keeps_search_when_scope_changes() {
        let library = CatalogItem {
            id: "shows".into(),
            kind: CatalogKind::Library,
            collection_type: Some("tvshows".into()),
            ..CatalogItem::default()
        };
        let query = discovery_query(&library, Some("Drama".into()), "blue harbor".into());
        assert_eq!(query.parent.as_deref(), Some("shows"));
        assert_eq!(query.genres, ["Drama"]);
        assert_eq!(query.search, "blue harbor");
        assert_eq!(query.start, 0);
    }

    #[test]
    fn completed_search_edit_clears_old_results() {
        assert!(matches!(
            search_reload("  blue harbor  ", "old query"),
            Some(Load::Search(text)) if text == "blue harbor"
        ));
        assert!(matches!(
            search_reload("", "old query"),
            Some(Load::Search(text)) if text.is_empty()
        ));
        assert!(search_reload("old query", "old query").is_none());
        assert!(search_reload("  ", "").is_none());
    }

    #[test]
    fn series_default_selects_next_up_then_unwatched_episode() {
        let first = CatalogItem {
            id: "episode-1".into(),
            kind: CatalogKind::Episode,
            played: true,
            ..Default::default()
        };
        let second = CatalogItem {
            id: "episode-2".into(),
            kind: CatalogKind::Episode,
            ..Default::default()
        };
        let third = CatalogItem {
            id: "episode-3".into(),
            kind: CatalogKind::Episode,
            ..Default::default()
        };
        let episodes = [first.clone(), second.clone(), third.clone()];
        assert_eq!(
            default_episode(None, &episodes).as_deref(),
            Some("episode-2")
        );
        assert_eq!(
            default_episode(Some(&third), &episodes).as_deref(),
            Some("episode-3")
        );
        assert_eq!(
            default_episode(Some(&second), &episodes).as_deref(),
            Some("episode-2")
        );
        assert!(default_episode(None, &[first]).is_none());
    }

    #[test]
    fn nuvio_home_rows_keep_order_and_hidden_rows_while_appending_new_ids() {
        let mut layout = crate::settings::NuvioHomeRows {
            order: vec![
                "latest:b".into(),
                "continue".into(),
                "removed".into(),
                "continue".into(),
            ],
            hidden: vec!["next-up".into(), "latest:missing".into(), "continue".into()],
        };
        reconcile_home_rows(
            &mut layout,
            &[
                "continue".into(),
                "next-up".into(),
                "latest:a".into(),
                "latest:b".into(),
            ],
        );
        assert_eq!(layout.order, ["latest:b", "continue", "latest:a"]);
        assert_eq!(layout.hidden, ["next-up"]);
    }

    #[test]
    fn first_nuvio_home_load_shows_available_rows_in_provider_order() {
        let mut layout = crate::settings::NuvioHomeRows::default();
        reconcile_home_rows(
            &mut layout,
            &[
                "continue".into(),
                "latest:films".into(),
                "latest:series".into(),
            ],
        );
        assert_eq!(layout.order, ["continue", "latest:films", "latest:series"]);
        assert!(layout.hidden.is_empty());
    }

    #[test]
    fn nuvio_stream_rows_keep_ids_and_sort_size_then_height_stably() {
        let versions = vec![
            fp_sources::CatalogVersion {
                id: "orbit-1080".into(),
                name: "Orbit · 1080p WEB-DL".into(),
                height: Some(1080),
                size: Some(1_800_000_000),
                ..Default::default()
            },
            fp_sources::CatalogVersion {
                id: "orbit-2160".into(),
                name: "Orbit · 2160p REMUX".into(),
                height: Some(2160),
                size: Some(18_200_000_000),
                ..Default::default()
            },
            fp_sources::CatalogVersion {
                id: "other-provider".into(),
                name: "Other · 2160p REMUX".into(),
                height: Some(2160),
                size: Some(18_200_000_000),
                ..Default::default()
            },
            fp_sources::CatalogVersion {
                id: "orbit-1080-second".into(),
                name: "Orbit · 1080p WEB-DL".into(),
                height: Some(1080),
                size: Some(1_800_000_000),
                ..Default::default()
            },
        ];
        let all = sorted_source_versions(&versions, None);
        assert_eq!(
            all.iter()
                .map(|version| version.id.as_str())
                .collect::<Vec<_>>(),
            [
                "orbit-2160",
                "other-provider",
                "orbit-1080",
                "orbit-1080-second"
            ]
        );
        assert_eq!(
            all.iter()
                .map(|version| version.presentation().size.unwrap())
                .collect::<Vec<_>>(),
            ["18.2 GB", "18.2 GB", "1.8 GB", "1.8 GB"]
        );
        let orbit = sorted_source_versions(&versions, Some("Orbit"));
        assert_eq!(
            orbit
                .iter()
                .map(|version| version.id.as_str())
                .collect::<Vec<_>>(),
            ["orbit-2160", "orbit-1080", "orbit-1080-second"]
        );
    }

    #[test]
    fn nuvio_stream_activation_preserves_version_and_preshow_mode() {
        let movie = item("movie", CatalogKind::Movie);
        let version = fp_sources::CatalogVersion {
            id: "720p-exact-version".into(),
            ..Default::default()
        };
        assert!(matches!(
            stream_choice(&movie, &version, 0),
            Some(Go::PlayStream(item, id)) if item.id == "movie" && id == "720p-exact-version"
        ));
        assert!(matches!(
            stream_choice(&movie, &version, u8::MAX),
            Some(Go::PlayStreamWithPreshow(item, id, count))
                if item.id == "movie" && id == "720p-exact-version" && count == u8::MAX
        ));
        let episode = item("episode", CatalogKind::Episode);
        assert!(matches!(
            stream_choice(&episode, &version, 3),
            Some(Go::PlayStream(item, id)) if item.id == "episode" && id == "720p-exact-version"
        ));
        let blocked = fp_sources::CatalogVersion {
            id: "blocked".into(),
            unavailable: true,
            ..Default::default()
        };
        assert!(stream_choice(&movie, &blocked, 0).is_none());
    }

    fn item(id: &str, kind: CatalogKind) -> CatalogItem {
        CatalogItem {
            id: id.into(),
            name: id.into(),
            kind,
            ..CatalogItem::default()
        }
    }

    #[test]
    fn play_all_queues_the_videos_shown_or_fetches_a_grids_first() {
        let films: Vec<CatalogItem> = (0..5)
            .map(|i| item(&format!("f{i}"), CatalogKind::Movie))
            .collect();
        let grid = |items: Vec<CatalogItem>, total: usize| {
            let mut g = Grid::new("Films".into(), CatalogQuery::default());
            g.items = items;
            g.total = total;
            Body::Grid(Box::new(g))
        };
        let ids = |go: Option<Go>| match go {
            Some(Go::PlayAll(items)) => items.into_iter().map(|i| i.id).collect::<Vec<_>>(),
            _ => panic!("not a list to play"),
        };
        // All loaded: those, folders left out.
        let mut mixed = films.clone();
        mixed.insert(1, item("dir", CatalogKind::Folder));
        let body = grid(mixed, 6);
        assert!(shows_videos(&body));
        assert_eq!(ids(play_all_of(&body)), ["f0", "f1", "f2", "f3", "f4"]);
        // More than are loaded: the first PLAY_ALL_LIMIT fetched in order,
        // a shuffle by its own order.
        let mut big = Grid::new("Films".into(), CatalogQuery::default());
        big.items = films.clone();
        big.total = 1000;
        big.order = Some((0..1000).map(|i| format!("s{i}")).collect());
        match play_all_of(&Body::Grid(Box::new(big))) {
            Some(Go::PlayFirst(q)) => {
                assert_eq!(
                    (q.start, q.limit, q.ids.len()),
                    (0, PLAY_ALL_LIMIT, PLAY_ALL_LIMIT)
                );
                assert_eq!(q.ids[0], "s0");
            }
            _ => panic!("not fetched"),
        }
        // A grid of series has nothing to play.
        assert!(!shows_videos(&grid(
            vec![item("show", CatalogKind::Series)],
            1
        )));
    }

    #[test]
    fn addon_pages_advance_by_server_offset_and_stop_on_repeats() {
        let mut view = CatalogView::new(1);
        view.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: true,
            error: None,
            body: Body::Grid(Box::new(Grid::new(
                "Discover".into(),
                CatalogQuery::default(),
            ))),
        });
        let page = || Loaded::Grid {
            page: CatalogPage {
                items: vec![item("one", CatalogKind::Movie)],
                total: 1,
                next_start: Some(25),
            },
            append: false,
            order: None,
            by_id: false,
        };
        view.loaded(2, Ok(page()));
        let Body::Grid(grid) = &view.pages[1].body else {
            panic!()
        };
        assert_eq!(grid.next_page().start, 25);
        view.loaded(
            2,
            Ok(Loaded::Grid {
                page: CatalogPage {
                    items: vec![item("one", CatalogKind::Movie)],
                    total: 26,
                    next_start: Some(50),
                },
                append: true,
                order: None,
                by_id: false,
            }),
        );
        let Body::Grid(grid) = &view.pages[1].body else {
            panic!()
        };
        assert_eq!(
            (grid.items.len(), grid.total, grid.next_start),
            (1, 1, None)
        );
    }

    #[test]
    fn answers_reach_the_page_that_asked() {
        let mut j = CatalogView::new(1);
        j.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: true,
            error: None,
            body: Body::Grid(Box::new(Grid::new(
                "Movies".into(),
                CatalogQuery {
                    parent: Some("lib".into()),
                    ..CatalogQuery::default()
                },
            ))),
        });
        let page = |n: usize| CatalogPage {
            next_start: None,
            items: (0..n)
                .map(|i| item(&i.to_string(), CatalogKind::Movie))
                .collect(),
            total: 100,
        };
        let grid = |page: CatalogPage, append: bool| Loaded::Grid {
            page,
            append,
            order: None,
            by_id: false,
        };
        j.loaded(2, Ok(grid(page(60), false)));
        j.loaded(2, Ok(grid(page(40), true)));
        // An answer for a page that is gone is dropped.
        j.loaded(9, Ok(grid(page(5), false)));
        let Body::Grid(g) = &j.pages[1].body else {
            panic!()
        };
        assert_eq!((g.items.len(), g.total), (100, 100));
        assert!(!j.pages[1].loading);
        // The home page is still waiting.
        assert!(j.pages[0].loading);
        j.loaded(1, Err("offline".into()));
        assert_eq!(j.pages[0].error.as_deref(), Some("offline"));

        // The header's trail names the page.
        assert_eq!(page_name(&j.pages[1]), "Movies");

        // A reload covers everything shown.
        let (seq, load) = j.reload().unwrap();
        assert_eq!(seq, 2);
        let Load::Grid(q) = load else { panic!() };
        assert_eq!((q.start, q.limit), (0, 100));
    }

    #[test]
    fn late_unfiltered_answers_cannot_replace_a_studio_filtered_listing() {
        let mut view = CatalogView::new(1);
        let query = CatalogQuery::default();
        view.pages[0].body = Body::Grid(Box::new(Grid::new("Movies".into(), query.clone())));
        let old = view.begin_request(1, 2, &Load::Grid(query)).unwrap();
        let Body::Grid(grid) = &mut view.pages[0].body else {
            panic!()
        };
        grid.query.studios = vec!["Selected studio".into()];
        let query = grid.restart();
        let current = view
            .begin_request(1, 3, &Load::Grid(query.clone()))
            .unwrap();
        let facets = view.begin_request(1, 4, &Load::Facets(query)).unwrap();
        assert_eq!(facets, 1, "facets retain the page's independent identity");

        view.loaded(old, Err("an obsolete request failed".into()));
        assert!(view.pages[0].loading);
        assert!(view.pages[0].error.is_none());
        view.loaded(
            facets,
            Ok(Loaded::Facets(Ok(CatalogFacets {
                studios: vec!["Selected studio".into()],
                ..Default::default()
            }))),
        );
        assert!(view.pages[0].loading, "facets do not finish the listing");
        let reply = |id: &str| Loaded::Grid {
            page: CatalogPage {
                next_start: None,
                items: vec![item(id, CatalogKind::Movie)],
                total: 1,
            },
            append: false,
            order: None,
            by_id: false,
        };
        view.loaded(current, Ok(reply("filtered")));
        view.loaded(old, Ok(reply("unfiltered")));
        view.loaded(old, Err("another stale failure".into()));
        let page = &view.pages[0];
        assert_eq!(page.seq, 1);
        assert!(!page.loading);
        assert!(page.error.is_none());
        let Body::Grid(grid) = &page.body else {
            panic!()
        };
        assert_eq!(grid.items[0].id, "filtered");
        assert_eq!(grid.query.studios, ["Selected studio"]);
        assert!(matches!(&grid.facets, Facets::Got(f) if f.studios == ["Selected studio"]));

        view.loaded(current, Err("the current listing failed".into()));
        view.loaded(facets, Ok(Loaded::Facets(Ok(CatalogFacets::default()))));
        assert_eq!(
            view.pages[0].error.as_deref(),
            Some("the current listing failed")
        );
    }

    #[test]
    fn changing_filters_discards_old_shuffle_ids_and_in_flight_pages() {
        let mut view = CatalogView::new(1);
        let mut grid = Grid::new(
            "Movies".into(),
            CatalogQuery {
                sort: CatalogSort::Random,
                ..Default::default()
            },
        );
        grid.items = vec![item("old-first", CatalogKind::Movie)];
        grid.order = Some(vec!["old-first".into(), "old-next".into()]);
        grid.total = 2;
        let next = grid.next_page();
        assert_eq!(next.ids, ["old-next"]);
        view.pages[0].body = Body::Grid(Box::new(grid));
        let old_page = view.begin_request(1, 2, &Load::Grid(next)).unwrap();
        let Body::Grid(grid) = &mut view.pages[0].body else {
            panic!()
        };
        grid.query.studios = vec!["New studio".into()];
        let changed = grid.restart();
        assert!(changed.ids.is_empty());
        assert!(grid.order.is_none());
        let first_filter = view.begin_request(1, 3, &Load::Grid(changed)).unwrap();

        // Refreshing before the filtered response arrives must not reuse
        // IDs from the old shuffle, even though its cards are still visible.
        let (page, reload) = view.reload().unwrap();
        let Load::Grid(query) = &reload else { panic!() };
        assert_eq!(query.studios, ["New studio"]);
        assert!(query.ids.is_empty());
        let refreshed = view.begin_request(page, 4, &reload).unwrap();
        let reply = |id: &str, append: bool| Loaded::Grid {
            page: CatalogPage {
                next_start: None,
                items: vec![item(id, CatalogKind::Movie)],
                total: 1,
            },
            append,
            order: (!append).then(|| vec![id.into()]),
            by_id: true,
        };
        view.loaded(old_page, Ok(reply("old-next", true)));
        view.loaded(first_filter, Ok(reply("earlier-filter", false)));
        assert!(view.pages[0].loading);
        view.loaded(refreshed, Ok(reply("new-studio", false)));
        view.loaded(old_page, Ok(reply("old-next", true)));
        let Body::Grid(grid) = &view.pages[0].body else {
            panic!()
        };
        assert_eq!(grid.items.len(), 1);
        assert_eq!(grid.items[0].id, "new-studio");
        assert_eq!(grid.order.as_deref().unwrap(), ["new-studio"]);
    }

    #[test]
    fn a_reload_that_supersedes_a_facet_action_does_not_strand_the_drawer() {
        let mut view = CatalogView::new(1);
        let mut grid = Grid::new("Movies".into(), CatalogQuery::default());
        grid.filters_open = true;
        let first_facets = grid.unasked_facets().unwrap();

        // The drawer offers a facets action, but the search debounce
        // expires in the same frame and its reload takes precedence.
        grid.query.search = "film".into();
        let query = grid.restart();
        view.pages[0].body = Body::Grid(Box::new(grid));
        view.begin_request(1, 2, &Load::Grid(query)).unwrap();
        let Body::Grid(grid) = &view.pages[0].body else {
            panic!()
        };
        assert!(grid.unasked_facets().is_some());
        assert!(matches!(grid.facets, Facets::Unasked));

        // On the next frame a dispatched facets request is marked Asked
        // and can finish independently of the pending search response.
        let seq = view
            .begin_request(1, 3, &Load::Facets(first_facets))
            .unwrap();
        let Body::Grid(grid) = &view.pages[0].body else {
            panic!()
        };
        assert!(grid.unasked_facets().is_none());
        assert!(matches!(grid.facets, Facets::Asked));
        view.loaded(seq, Ok(Loaded::Facets(Ok(CatalogFacets::default()))));
        assert!(view.pages[0].loading);
        assert!(
            matches!(&view.pages[0].body, Body::Grid(grid) if matches!(grid.facets, Facets::Got(_)))
        );
    }

    #[test]
    fn a_shuffle_pages_through_its_own_order() {
        let mut j = CatalogView::new(1);
        let mut g = Grid::new("Movies".into(), CatalogQuery::default());
        g.query.sort = CatalogSort::Random;
        j.pages[0].body = Body::Grid(Box::new(g));
        let order: Vec<String> = (0..150).map(|i| format!("id{i}")).collect();
        let items = |ids: &[String]| CatalogPage {
            next_start: None,
            items: ids.iter().map(|i| item(i, CatalogKind::Movie)).collect(),
            total: 0,
        };
        j.loaded(
            1,
            Ok(Loaded::Grid {
                page: items(&order[..60]),
                append: false,
                order: Some(order.clone()),
                by_id: true,
            }),
        );
        let Body::Grid(g) = &j.pages[0].body else {
            panic!()
        };
        assert_eq!(g.total, 150, "the shuffle's length");
        // The next page is the order's next 60, by id.
        let next = g.next_page();
        assert_eq!((next.start, next.ids.len()), (60, 60));
        assert_eq!(next.ids[0], "id60");
        j.loaded(
            1,
            Ok(Loaded::Grid {
                page: items(&next.ids),
                append: true,
                order: None,
                by_id: true,
            }),
        );
        // A reload (after watching something) keeps the order.
        let Some((_, Load::Grid(q))) = j.reload() else {
            panic!()
        };
        assert_eq!(q.ids.len(), 120);
        assert_eq!(q.ids[..3], order[..3]);
        j.loaded(
            1,
            Ok(Loaded::Grid {
                page: items(&q.ids),
                append: false,
                order: None,
                by_id: true,
            }),
        );
        let Body::Grid(g) = &j.pages[0].body else {
            panic!()
        };
        assert_eq!((g.items.len(), g.total), (120, 150));
        assert!(g.order.is_some());
        // The drawer's choices don't end the page's loading.
        j.pages[0].loading = true;
        j.loaded(1, Ok(Loaded::Facets(Ok(CatalogFacets::default()))));
        assert!(j.pages[0].loading);
    }

    #[test]
    fn filters_are_chips_until_taken_off() {
        let mut g = Grid::new("Tagged sea".into(), CatalogQuery::tagged("sea"));
        assert!(g.labels().is_empty(), "the page's own tag is no filter");
        g.query.genres = vec!["Drama".into()];
        g.query.years = (1990..2000).chain([2004]).collect();
        g.query.width = Some(CatalogWidth::AtLeast(3840));
        g.query.video_types = vec![CatalogVideoType::ThreeD];
        g.query.tags.push("night".into());
        assert_eq!(
            g.labels(),
            ["Genre · Drama", "1990s", "4K and up", "3D", "Tag · night"],
            "a decade counts whole"
        );
        g.take_off(1);
        assert_eq!(g.query.years, [2004]);
        g.clear_filters();
        assert!(g.labels().is_empty());
        assert_eq!(g.query.tags, ["sea"]);
        assert_eq!(decades(&[2021, 1999, 2020, 1985]), [2020, 1990, 1980]);
    }

    #[test]
    fn marks_show_everywhere() {
        let mut j = CatalogView::new(1);
        let mut watched = item("e1", CatalogKind::Episode);
        watched.position = 300.0;
        j.loaded(
            1,
            Ok(Loaded::Home(CatalogHome {
                resume: vec![watched.clone()],
                ..CatalogHome::default()
            })),
        );
        j.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: false,
            error: None,
            body: Body::Item {
                item: Box::new(watched),
            },
        });
        j.mark("e1", Mark::Played, true);
        j.mark("e1", Mark::Favorite, true);
        let Body::Item { item } = &j.pages[1].body else {
            panic!()
        };
        assert!(item.played && item.favorite && item.position == 0.0);
        let Body::Home { home: Some(h), .. } = &j.pages[0].body else {
            panic!()
        };
        assert!(h.resume[0].played);
    }

    #[test]
    fn search_pages_show_rows_by_kind() {
        let mut j = CatalogView::new(1);
        j.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: true,
            error: None,
            body: Body::Search {
                search: "alien".into(),
                typed: None,
                asked: "alien".into(),
                results: vec![],
            },
        });
        assert!(!has_content(&j.pages[1].body));
        j.loaded(
            2,
            Ok(Loaded::Search {
                text: "aliens".into(),
                results: vec![
                    ("Movies", vec![item("m1", CatalogKind::Movie)]),
                    ("Shows", vec![item("s1", CatalogKind::Series)]),
                ],
            }),
        );
        let Body::Search { asked, results, .. } = &j.pages[1].body else {
            panic!()
        };
        assert_eq!(asked, "aliens");
        assert_eq!(results.len(), 2);
        assert_eq!(page_name(&j.pages[1]), "Search \"aliens\"");

        // Marks show in the results; a reload searches again.
        j.mark("s1", Mark::Favorite, true);
        let Body::Search { results, .. } = &j.pages[1].body else {
            panic!()
        };
        assert!(results[1].1[0].favorite);
        let (seq, load) = j.reload().unwrap();
        assert_eq!(seq, 2);
        assert!(matches!(load, Load::Search(t) if t == "aliens"));
    }

    #[test]
    fn requests_resume_from_the_server() {
        let mut m = item("m1", CatalogKind::Movie);
        m.location = "mb:http://jf#item=m1".into();
        assert_eq!(request("jf", &m, false).start_at, None);
        m.position = 120.0;
        assert_eq!(request("jf", &m, false).start_at, Some(120.0));
        assert_eq!(request("jf", &m, true).start_at, Some(0.0));
        let r = request("jf", &m, false);
        assert_eq!(r.source_id.as_deref(), Some("jf"));
        assert_eq!(r.entry.unwrap().location, "mb:http://jf#item=m1");
        assert_eq!(clip("one two three four", 9), "one two…");
        assert_eq!(clip("short", 9), "short");
    }

    #[test]
    fn remove_item_clears_pages_and_pops_item_details() {
        let mut m1 = item("m1", CatalogKind::Movie);
        m1.location = "fp-source://jf/mediabrowser/m1".into();
        m1.poster = Some("https://jf/m1/poster".into());
        let mut m2 = item("m2", CatalogKind::Movie);
        m2.location = "fp-source://jf/mediabrowser/m2".into();

        let mut j = CatalogView::new(1);
        let mut grid = Grid::new("Movies".into(), CatalogQuery::default());
        grid.items = vec![m1.clone(), m2.clone()];
        grid.total = 2;
        grid.order = Some(vec!["m1".into(), "m2".into()]);
        j.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: false,
            error: None,
            body: Body::Grid(Box::new(grid)),
        });
        j.pages.push(Page {
            seq: 3,
            request_seq: None,
            loading: false,
            error: None,
            body: Body::Item { item: Box::new(m1) },
        });

        let forgotten = j.remove_item(Some("m1"), &["fp-source://jf/mediabrowser/m1".into()]);
        assert_eq!(
            forgotten,
            vec![
                "https://jf/m1/poster".to_string(),
                "https://jf/m1/poster".to_string()
            ]
        );
        assert_eq!(j.pages.len(), 2, "home + grid kept, details popped");
        let Body::Grid(g) = &j.pages[1].body else {
            panic!()
        };
        assert_eq!(g.items.len(), 1);
        assert_eq!(g.items[0].id, "m2");
        assert_eq!(g.total, 1);
        assert_eq!(g.order.as_deref(), Some(&["m2".into()][..]));
    }

    #[test]
    fn a_video_deleted_by_location_leaves_a_shuffles_order() {
        let mut m1 = item("m1", CatalogKind::Movie);
        m1.location = "fp-source://jf/mediabrowser/m1".into();
        let mut m2 = item("m2", CatalogKind::Movie);
        m2.location = "fp-source://jf/mediabrowser/m2".into();
        let mut j = CatalogView::new(1);
        let mut grid = Grid::new("Movies".into(), CatalogQuery::default());
        grid.items = vec![m1, m2];
        grid.total = 3;
        grid.order = Some(vec!["m1".into(), "m2".into(), "m3".into()]);
        j.pages.push(Page {
            seq: 2,
            request_seq: None,
            loading: false,
            error: None,
            body: Body::Grid(Box::new(grid)),
        });
        // From history: the location alone.
        j.remove_item(None, &["fp-source://jf/mediabrowser/m1".into()]);
        let Body::Grid(g) = &j.pages[1].body else {
            panic!()
        };
        assert_eq!(g.order.as_deref(), Some(&["m2".into(), "m3".into()][..]));
        // The next page starts after what is shown.
        assert_eq!(g.next_page().ids, ["m3"]);
    }
}
