//! Cursor-based pulls for the selected Nuvio profile. Each refresh builds a
//! complete new state before publishing it, so a failed page cannot leave a
//! half-applied account snapshot in the UI.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::NuvioSource;
use crate::error::{Error, Result};

const PAGE: usize = 500;
const DELTA_PAGE: usize = 1000;

type LibraryKey = (String, String);
type HistoryKey = (String, String, Option<u32>, Option<u32>);

#[derive(Clone, Default)]
pub(super) struct SyncState {
    revision: u64,
    ready: bool,
    last_refresh: Option<Instant>,
    library_cursor: u64,
    history_cursor: u64,
    progress_cursor: u64,
    library: BTreeMap<LibraryKey, Value>,
    history: BTreeMap<HistoryKey, Value>,
    progress: BTreeMap<String, Value>,
}

impl SyncState {
    #[cfg(test)]
    pub(super) fn ready_for_test(&mut self) {
        self.ready = true;
        self.last_refresh = Some(Instant::now());
    }

    fn publish(&mut self, next: Self) {
        if self.revision == next.revision {
            *self = next;
        }
    }
}

fn text<'a>(row: &'a Value, field: &str) -> Result<&'a str> {
    row.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::parse("Nuvio sync", format!("missing {field}")))
}

fn library_key(row: &Value) -> Result<LibraryKey> {
    Ok((
        text(row, "content_type")?.into(),
        text(row, "content_id")?.into(),
    ))
}

fn history_key(row: &Value) -> Result<HistoryKey> {
    let index = |field| row.get(field).and_then(Value::as_u64).map(|n| n as u32);
    Ok((
        text(row, "content_type")?.into(),
        text(row, "content_id")?.into(),
        index("season"),
        index("episode"),
    ))
}

fn progress_key(row: &Value) -> Result<String> {
    Ok(text(row, "progress_key")?.into())
}

fn array(value: Value) -> Result<Vec<Value>> {
    value
        .as_array()
        .cloned()
        .ok_or_else(|| Error::parse("Nuvio sync", "expected array"))
}

fn event_id(row: &Value) -> Result<u64> {
    row.get("event_id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::parse("Nuvio sync", "missing event_id"))
}

fn apply_events<K: Ord>(
    store: &mut BTreeMap<K, Value>,
    cursor: &mut u64,
    mut events: Vec<Value>,
    key: impl Fn(&Value) -> Result<K>,
) -> Result<()> {
    events.sort_by_key(|e| e.get("event_id").and_then(Value::as_u64).unwrap_or(0));
    for row in events {
        let id = event_id(&row)?;
        if id <= *cursor {
            continue;
        }
        let identity = key(&row)?;
        match text(&row, "operation")? {
            "upsert" => {
                store.insert(identity, row);
            }
            "delete" => {
                store.remove(&identity);
            }
            _ => return Err(Error::parse("Nuvio sync", "unknown delta operation")),
        }
        *cursor = id;
    }
    Ok(())
}

impl NuvioSource {
    fn profile_id(&self) -> u8 {
        self.state.lock().unwrap().config.profile_index
    }

    fn sync_cursor(&self, name: &str, profile_id: u8) -> Result<u64> {
        self.rpc(name, json!({ "p_profile_id": profile_id }))?
            .as_u64()
            .ok_or_else(|| Error::parse("Nuvio sync cursor", "expected integer"))
    }

    fn pull_library_snapshot(&self, state: &mut SyncState, profile_id: u8) -> Result<()> {
        state.library_cursor = self.sync_cursor("sync_get_library_delta_cursor", profile_id)?;
        let mut offset = 0;
        loop {
            let rows = array(self.rpc(
                "sync_pull_library",
                json!({
                    "p_profile_id": profile_id, "p_limit": PAGE, "p_offset": offset
                }),
            )?)?;
            let count = rows.len();
            for row in rows {
                state.library.insert(library_key(&row)?, row);
            }
            if count < PAGE {
                break;
            }
            offset += count;
        }
        Ok(())
    }

    fn pull_history_snapshot(&self, state: &mut SyncState, profile_id: u8) -> Result<()> {
        state.history_cursor =
            self.sync_cursor("sync_get_watched_items_delta_cursor", profile_id)?;
        let mut page = 1;
        loop {
            let rows = array(self.rpc(
                "sync_pull_watched_items",
                json!({
                    "p_profile_id": profile_id, "p_page": page, "p_page_size": PAGE
                }),
            )?)?;
            let count = rows.len();
            for row in rows {
                state.history.insert(history_key(&row)?, row);
            }
            if count < PAGE {
                break;
            }
            page += 1;
        }
        Ok(())
    }

    fn pull_progress_snapshot(&self, state: &mut SyncState, profile_id: u8) -> Result<()> {
        // Capture the cursor first. The public snapshot is capped at 200
        // recent entries; the delta replay below reconciles concurrent writes
        // and keeps the cursor stable for subsequent refreshes.
        state.progress_cursor =
            self.sync_cursor("sync_get_watch_progress_delta_cursor", profile_id)?;
        let rows = array(self.rpc(
            "sync_pull_watch_progress",
            json!({
                "p_profile_id": profile_id, "p_limit": 200
            }),
        )?)?;
        for row in rows {
            state.progress.insert(progress_key(&row)?, row);
        }
        Ok(())
    }

    fn pull_deltas(&self, state: &mut SyncState, profile_id: u8) -> Result<()> {
        loop {
            let rows = array(self.rpc(
                "sync_pull_library_delta",
                json!({
                    "p_profile_id": profile_id, "p_since_event_id": state.library_cursor,
                    "p_limit": DELTA_PAGE
                }),
            )?)?;
            let count = rows.len();
            let before = state.library_cursor;
            apply_events(
                &mut state.library,
                &mut state.library_cursor,
                rows,
                library_key,
            )?;
            if count == DELTA_PAGE && state.library_cursor == before {
                return Err(Error::parse(
                    "Nuvio library delta",
                    "cursor did not advance",
                ));
            }
            if count < DELTA_PAGE {
                break;
            }
        }
        loop {
            let rows = array(self.rpc(
                "sync_pull_watched_items_delta",
                json!({
                    "p_profile_id": profile_id, "p_since_event_id": state.history_cursor,
                    "p_limit": DELTA_PAGE
                }),
            )?)?;
            let count = rows.len();
            let before = state.history_cursor;
            apply_events(
                &mut state.history,
                &mut state.history_cursor,
                rows,
                history_key,
            )?;
            if count == DELTA_PAGE && state.history_cursor == before {
                return Err(Error::parse(
                    "Nuvio history delta",
                    "cursor did not advance",
                ));
            }
            if count < DELTA_PAGE {
                break;
            }
        }
        loop {
            let rows = array(self.rpc(
                "sync_pull_watch_progress_delta",
                json!({
                    "p_profile_id": profile_id, "p_since_event_id": state.progress_cursor,
                    "p_limit": DELTA_PAGE
                }),
            )?)?;
            let count = rows.len();
            let before = state.progress_cursor;
            apply_events(
                &mut state.progress,
                &mut state.progress_cursor,
                rows,
                progress_key,
            )?;
            if count == DELTA_PAGE && state.progress_cursor == before {
                return Err(Error::parse(
                    "Nuvio progress delta",
                    "cursor did not advance",
                ));
            }
            if count < DELTA_PAGE {
                break;
            }
        }
        Ok(())
    }

    /// Apply current remote changes. Called only from catalog worker jobs.
    pub(super) fn refresh_sync(&self) -> Result<()> {
        let _refresh = self.sync_refresh.lock().unwrap();
        let current = self.sync.lock().unwrap().clone();
        if current.ready
            && current
                .last_refresh
                .is_some_and(|at| at.elapsed() < Duration::from_secs(30))
        {
            return Ok(());
        }
        let mut next = if current.ready {
            current.clone()
        } else {
            SyncState::default()
        };
        next.revision = current.revision;
        let profile_id = self.profile_id();
        if !next.ready {
            self.pull_library_snapshot(&mut next, profile_id)?;
            self.pull_history_snapshot(&mut next, profile_id)?;
            self.pull_progress_snapshot(&mut next, profile_id)?;
        }
        self.pull_deltas(&mut next, profile_id)?;
        next.ready = true;
        next.last_refresh = Some(Instant::now());
        let mut current = self.sync.lock().unwrap();
        // A successful local write during the pull must not be overwritten
        // by an older snapshot. The next refresh will consume its delta.
        current.publish(next);
        Ok(())
    }

    pub(super) fn saved(&self, content_type: &str, id: &str) -> bool {
        self.sync
            .lock()
            .unwrap()
            .library
            .contains_key(&(content_type.into(), id.into()))
    }

    pub(super) fn library_rows(&self) -> Vec<Value> {
        let mut rows: Vec<_> = self
            .sync
            .lock()
            .unwrap()
            .library
            .values()
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            let added = |row: &Value| row.get("added_at").and_then(Value::as_i64).unwrap_or(0);
            added(b).cmp(&added(a))
        });
        rows
    }

    pub(super) fn progress_rows(&self) -> Vec<Value> {
        let mut rows: Vec<_> = self
            .sync
            .lock()
            .unwrap()
            .progress
            .values()
            .filter(|&row| {
                let position = row.get("position").and_then(Value::as_u64).unwrap_or(0);
                let duration = row.get("duration").and_then(Value::as_u64).unwrap_or(0);
                position > 0 && duration > position && (position as f64 / duration as f64) < 0.9
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            let watched =
                |row: &Value| row.get("last_watched").and_then(Value::as_u64).unwrap_or(0);
            watched(b).cmp(&watched(a))
        });
        rows
    }

    pub(super) fn history_rows(&self) -> Vec<Value> {
        let mut rows: Vec<_> = self
            .sync
            .lock()
            .unwrap()
            .history
            .values()
            .cloned()
            .collect();
        rows.sort_by_key(|row| {
            std::cmp::Reverse(row.get("watched_at").and_then(Value::as_u64).unwrap_or(0))
        });
        rows
    }

    pub(super) fn watched(
        &self,
        content_type: &str,
        id: &str,
        season: Option<u32>,
        episode: Option<u32>,
    ) -> bool {
        self.sync.lock().unwrap().history.contains_key(&(
            content_type.into(),
            id.into(),
            season,
            episode,
        ))
    }

    pub(super) fn resume_ms(&self, progress_key: &str) -> Option<(u64, u64)> {
        let state = self.sync.lock().unwrap();
        let entry = state.progress.get(progress_key)?;
        Some((
            entry.get("position")?.as_u64()?,
            entry.get("duration")?.as_u64()?,
        ))
    }

    pub(super) fn set_saved(&self, content_type: &str, id: &str, row: Option<Value>) {
        let mut state = self.sync.lock().unwrap();
        state.revision = state.revision.wrapping_add(1);
        let key = (content_type.into(), id.into());
        if let Some(row) = row {
            state.library.insert(key, row);
        } else {
            state.library.remove(&key);
        }
    }

    pub(super) fn set_watched(
        &self,
        content_type: &str,
        id: &str,
        season: Option<u32>,
        episode: Option<u32>,
        watched: bool,
    ) {
        let mut state = self.sync.lock().unwrap();
        state.revision = state.revision.wrapping_add(1);
        let key = (content_type.into(), id.into(), season, episode);
        if watched {
            state.history.insert(
                key,
                json!({ "content_type": content_type, "content_id": id,
                "season": season, "episode": episode, "watched_at": fp_core::playback::now_ms() }),
            );
        } else {
            state.history.remove(&key);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_progress(
        &self,
        content_type: &str,
        id: &str,
        season: Option<u32>,
        episode: Option<u32>,
        video_id: &str,
        position: u64,
        duration: u64,
    ) {
        let progress_key = match (season, episode) {
            (Some(s), Some(e)) => format!("{id}_s{s}e{e}"),
            _ => id.to_string(),
        };
        let mut state = self.sync.lock().unwrap();
        state.revision = state.revision.wrapping_add(1);
        state.progress.insert(
            progress_key.clone(),
            json!({
                "progress_key": progress_key, "content_type": content_type, "content_id": id,
                "season": season, "episode": episode, "video_id": video_id,
                "position": position, "duration": duration,
                "last_watched": fp_core::playback::now_ms(),
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_cannot_overwrite_a_local_write() {
        let mut state = SyncState::default();
        let mut snapshot = state.clone();
        snapshot.ready = true;
        state.revision += 1;
        state
            .library
            .insert(("movie".into(), "id".into()), json!({}));
        state.publish(snapshot);
        assert!(!state.ready);
        assert!(state.library.contains_key(&("movie".into(), "id".into())));
    }

    #[test]
    fn deltas_apply_in_order_and_remove_exact_episode_identity() {
        let mut store = BTreeMap::new();
        let mut cursor = 0;
        apply_events(&mut store, &mut cursor, vec![
            json!({"event_id":3,"operation":"delete","content_type":"series","content_id":"show","season":1,"episode":2}),
            json!({"event_id":1,"operation":"upsert","content_type":"series","content_id":"show","season":1,"episode":2}),
            json!({"event_id":2,"operation":"upsert","content_type":"series","content_id":"show","season":1,"episode":3}),
        ], history_key).unwrap();
        assert_eq!(cursor, 3);
        assert!(!store.contains_key(&("series".into(), "show".into(), Some(1), Some(2))));
        assert!(store.contains_key(&("series".into(), "show".into(), Some(1), Some(3))));
    }

    #[test]
    fn progress_deltas_keep_episode_keys_separate_and_honor_delete() {
        let mut store = BTreeMap::new();
        let mut cursor = 0;
        apply_events(&mut store, &mut cursor, vec![
            json!({"event_id":10,"operation":"upsert","progress_key":"show_s1e1","content_id":"show","content_type":"series","season":1,"episode":1,"position":100}),
            json!({"event_id":11,"operation":"upsert","progress_key":"show_s1e2","content_id":"show","content_type":"series","season":1,"episode":2,"position":200}),
            json!({"event_id":12,"operation":"delete","progress_key":"show_s1e1","content_id":"show","content_type":"series","season":1,"episode":1}),
        ], progress_key).unwrap();
        assert_eq!(cursor, 12);
        assert!(!store.contains_key("show_s1e1"));
        assert_eq!(store["show_s1e2"]["position"], 200);
    }
}
