//! Downloads watched while their server was out of reach: once it answers,
//! it is told where each was left, as if it had been watched then.

use crate::services::Opener;
use fp_core::source::{Entry, EntryKind};
use fp_library::{Library, OfflinePlay};
use fp_sources::{Error, Source, SourceKind, WatchEvent, WatchKind};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

/// How often servers are tried while they have something to hear.
const EVERY: Duration = Duration::from_secs(60);

/// Tells the servers from now on, on a thread of its own.
pub fn start(library: Library, opener: Arc<Opener>) {
    let spawned = std::thread::Builder::new()
        .name("fp-offline-plays".into())
        .spawn(move || {
            loop {
                tell(&library, &opener);
                std::thread::sleep(EVERY);
            }
        });
    if let Err(e) = spawned {
        log::warn!("offline plays won't be sent: {e}");
    }
}

fn tell(library: &Library, opener: &Opener) {
    let plays = library.offline_plays().unwrap_or_else(|e| {
        log::warn!("offline plays: {e}");
        Vec::new()
    });
    let mut away = HashSet::new();
    for play in plays {
        let Some(source) = opener.source(&play.source_id) else {
            continue;
        };
        if away.contains(&play.source_id) {
            continue;
        }
        match send(&*source, &play) {
            Ok(()) => log::info!("{} knows of an offline play", source.name()),
            Err(e) if refused(&e) => {
                log::warn!("{} doesn't take an offline play: {e}", source.name());
            }
            Err(e) => {
                log::debug!("{} can't hear of offline plays yet: {e}", source.name());
                away.insert(play.source_id);
                continue;
            }
        }
        if let Err(e) = library.offline_play_heard(&play) {
            log::warn!("offline plays: {e}");
        }
    }
}

fn send(source: &dyn Source, play: &OfflinePlay) -> fp_sources::Result<()> {
    let video = source.details(&Entry::new(&play.title, &play.location, EntryKind::Video))?;
    // Watched on elsewhere since.
    if video.last_played.is_some_and(|at| at > play.at) {
        return Ok(());
    }
    // Plex doesn't count one that starts and stops near its end; Jellyfin
    // and Emby do, with when it was played.
    if play.watched
        && source.kind() == SourceKind::Plex
        && let Some(catalog) = source.as_catalog()
        && let Some(id) = catalog.id_of(&video.location)
    {
        return catalog.set_played(&id, true);
    }
    // A source that doesn't keep track has nothing to hear.
    let Some(session) = source.watch_session(&video) else {
        return Ok(());
    };
    for kind in [WatchKind::Start, WatchKind::Stop] {
        source.report_watch(
            &session,
            WatchEvent {
                kind,
                position: play.position,
                paused: false,
                speed: 1.0,
            },
        )?;
    }
    Ok(())
}

/// Whether asking again would get the same answer: the video is gone, or
/// the server doesn't understand.
fn refused(e: &Error) -> bool {
    match e {
        Error::NotFound(_) | Error::Unsupported(_) | Error::InvalidLocation { .. } => true,
        Error::HttpStatus { status, .. } => matches!(status, 400 | 405..=407 | 409..=424),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_core::sync::lock;
    use fp_library::MediaUpsert;
    use fp_sources::{Result, WatchSession};
    use std::sync::Mutex;

    /// A server that is out of reach until `reachable`.
    #[derive(Default)]
    struct Server {
        reachable: Mutex<bool>,
        last_played: Option<i64>,
        gone: bool,
        told: Mutex<Vec<(String, WatchKind, f64)>>,
    }

    impl Source for Server {
        fn id(&self) -> &str {
            "s"
        }
        fn name(&self) -> &str {
            "Server"
        }
        fn kind(&self) -> SourceKind {
            SourceKind::MediaBrowser
        }
        fn describe(&self) -> String {
            String::new()
        }
        fn list(&self, _: Option<&str>) -> Result<Vec<Entry>> {
            Ok(Vec::new())
        }
        fn open(&self, l: &str) -> Result<Arc<dyn fp_core::ByteSource>> {
            Err(Error::NotFound(l.into()))
        }
        fn details(&self, entry: &Entry) -> Result<Entry> {
            if !*lock(&self.reachable) {
                return Err(Error::Io(std::io::Error::other("unreachable")));
            }
            if self.gone {
                return Err(Error::NotFound(entry.location.clone()));
            }
            Ok(Entry {
                last_played: self.last_played,
                ..entry.clone()
            })
        }
        fn watch_session(&self, video: &Entry) -> Option<WatchSession> {
            Some(WatchSession {
                item: video.location.clone(),
                title: video.name.clone(),
                endpoint: None,
                id: "session".into(),
                duration_ms: None,
                media_id: None,
                audio_stream: None,
                subtitle_stream: None,
            })
        }
        fn report_watch(&self, session: &WatchSession, event: WatchEvent) -> Result<()> {
            lock(&self.told).push((session.item.clone(), event.kind, event.position));
            Ok(())
        }
    }

    /// What `server` hears of a video left at 40 s, and whether the headset
    /// still has it to tell, out of reach and then not.
    fn told(server: Server) -> (Vec<(String, WatchKind, f64)>, bool) {
        let library = Library::open_in_memory().unwrap();
        let id = library.upsert(&MediaUpsert::new("mb:a", "s")).unwrap().id;
        let session = library.start_playback(id).unwrap();
        library.update_playback(session, 40.0, false).unwrap();
        library.set_played_offline(id, true).unwrap();
        let server = Arc::new(server);
        let opener = Opener::new();
        opener.insert_source(server.clone());
        tell(&library, &opener);
        assert!(library.played_offline(id).unwrap(), "out of reach");
        *lock(&server.reachable) = true;
        tell(&library, &opener);
        tell(&library, &opener);
        (
            lock(&server.told).clone(),
            library.played_offline(id).unwrap(),
        )
    }

    #[test]
    fn a_server_back_in_reach_hears_once_where_a_video_was_left() {
        let want = [WatchKind::Start, WatchKind::Stop].map(|k| ("mb:a".into(), k, 40.0));
        assert_eq!(told(Server::default()), (want.to_vec(), false));
        // An earlier play of its own changes nothing.
        let earlier = Server {
            last_played: Some(1),
            ..Default::default()
        };
        assert_eq!(told(earlier), (want.to_vec(), false));
    }

    #[test]
    fn a_play_the_server_is_past_or_has_no_video_for_is_dropped() {
        let later = Server {
            last_played: Some(i64::MAX),
            ..Default::default()
        };
        assert_eq!(told(later), (Vec::new(), false));
        let gone = Server {
            gone: true,
            ..Default::default()
        };
        assert_eq!(told(gone), (Vec::new(), false));
    }
}
