//! Nuvio account authentication and profile selection.

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fp_core::source::{ByteSource, Entry};
use serde::{Deserialize, Serialize};

use crate::Source;
use crate::catalog::Catalog;
use crate::config::{NuvioConfig, SourceConfig, SourceKind};
use crate::error::{Error, Result};
use crate::http::{HttpClient, HttpOptions, HttpReply};

mod addon;
mod catalog;
mod collections;
mod playback;
mod sync;
pub use addon::{Addon, AddonCatalog, AddonMeta, AddonStream, AddonSubtitle, AddonVideo};

const BASE: &str = "https://api.nuvio.tv";
// Public client key published at https://nuvio.tv/docs/server-api.
const API_KEY: &str = "sb_publishable_1Clq8rlTVACkdcZuqr6_AD__xUUC_EN";
const MAX_RESPONSE: u64 = 1024 * 1024;

/// Checks whether the Nuvio API can answer without account credentials.
/// The short timeout keeps offline-first startup responsive.
pub fn check_connectivity() -> Result<()> {
    check_connectivity_at(BASE)
}

fn check_connectivity_at(base: &str) -> Result<()> {
    let opts = HttpOptions {
        connect_timeout: Duration::from_secs(3),
        read_timeout: Duration::from_secs(3),
        max_retries: 0,
        ..Default::default()
    };
    let client = HttpClient::new(opts, None);
    let url = format!("{base}/functions/v1/health-check");
    let reply = client.request("GET", &url, &[], None, 64 * 1024)?;
    if (200..500).contains(&reply.status) {
        Ok(())
    } else {
        Err(Error::HttpStatus {
            status: reply.status,
            url,
        })
    }
}

#[derive(Clone)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

#[derive(Clone, Deserialize)]
pub struct Profile {
    pub profile_index: u8,
    pub name: String,
    #[serde(default)]
    pub uses_primary_addons: bool,
    #[serde(default)]
    pub pin_enabled: bool,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Profile")
            .field("profile_index", &self.profile_index)
            .field("name", &self.name)
            .field("uses_primary_addons", &self.uses_primary_addons)
            .field("pin_enabled", &self.pin_enabled)
            .finish()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

fn client(access_token: Option<&str>) -> HttpClient {
    client_at(BASE, access_token)
}

fn client_at(base: &str, access_token: Option<&str>) -> HttpClient {
    // Refresh tokens rotate; replaying a POST after an uncertain response can
    // invalidate the only usable token.
    let options = HttpOptions {
        max_retries: 0,
        ..Default::default()
    };
    let mut headers = vec![("apikey".into(), API_KEY.into())];
    if let Some(token) = access_token {
        headers.push(("Authorization".into(), format!("Bearer {token}")));
    }
    HttpClient::new_with_headers(options, headers, base)
}

fn json_reply(reply: HttpReply, what: &str) -> Result<Vec<u8>> {
    match reply.status {
        200..=299 => Ok(reply.body),
        401 => Err(Error::Auth("Nuvio".into())),
        status => Err(Error::HttpStatus {
            status,
            url: format!("{BASE}/{what}"),
        }),
    }
}

fn token_request(body: serde_json::Value, grant: &str) -> Result<Session> {
    token_request_at(BASE, body, grant)
}

fn token_request_at(base: &str, body: serde_json::Value, grant: &str) -> Result<Session> {
    let url = format!("{base}/auth/v1/token?grant_type={grant}");
    let body = serde_json::to_vec(&body)?;
    let reply = client_at(base, None).request(
        "POST",
        &url,
        &[("Content-Type", "application/json")],
        Some(&body),
        MAX_RESPONSE,
    )?;
    let bytes = match reply.status {
        400 | 401 => return Err(Error::Auth("Nuvio".into())),
        _ => json_reply(reply, "auth/v1/token")?,
    };
    let session: Session = serde_json::from_slice(&bytes)?;
    if session.access_token.is_empty() || session.refresh_token.is_empty() {
        return Err(Error::parse("Nuvio session", "missing token"));
    }
    Ok(session)
}

/// Sign in without persisting the password. Call from a worker thread.
pub fn sign_in(email: &str, password: &str) -> Result<Session> {
    token_request(
        serde_json::json!({ "email": email, "password": password }),
        "password",
    )
}

fn refresh_saved(refresh_token: &str) -> Result<Session> {
    refresh_saved_at(BASE, refresh_token)
}

fn refresh_saved_at(base: &str, refresh_token: &str) -> Result<Session> {
    token_request_at(
        base,
        serde_json::json!({ "refresh_token": refresh_token }),
        "refresh_token",
    )
    .map_err(|e| match e {
        Error::Auth(_) => Error::SignedOut("Nuvio".into()),
        other => other,
    })
}

fn pull_profiles(session: &Session) -> Result<Vec<Profile>> {
    pull_profiles_at(BASE, session)
}

fn pull_profiles_at(base: &str, session: &Session) -> Result<Vec<Profile>> {
    let reply = client_at(base, Some(&session.access_token)).request(
        "POST",
        &format!("{base}/rest/v1/rpc/sync_pull_profiles"),
        &[],
        None,
        MAX_RESPONSE,
    )?;
    let bytes = json_reply(reply, "rest/v1/rpc/sync_pull_profiles")?;
    let profiles: Vec<Profile> = serde_json::from_slice(&bytes)?;
    Ok(profiles
        .into_iter()
        .filter(|p| (1..=6).contains(&p.profile_index))
        .collect())
}

/// Sign in and list the account's supported profile slots in one background job.
pub fn sign_in_profiles(email: &str, password: &str) -> Result<(Session, Vec<Profile>)> {
    let session = sign_in(email, password)?;
    let profiles = pull_profiles(&session)?;
    Ok((session, profiles))
}

/// Resume a saved session and return its rotated tokens if renewal was needed.
pub fn resume_profiles(saved: &NuvioConfig) -> Result<(Session, Vec<Profile>)> {
    resume_profiles_at(BASE, saved)
}

fn resume_profiles_at(base: &str, saved: &NuvioConfig) -> Result<(Session, Vec<Profile>)> {
    let session = Session {
        access_token: saved.access_token.clone(),
        refresh_token: saved.refresh_token.clone(),
    };
    match pull_profiles_at(base, &session) {
        Ok(profiles) => Ok((session, profiles)),
        Err(Error::Auth(_)) => {
            let session = refresh_saved_at(base, &saved.refresh_token)?;
            let profiles = pull_profiles_at(base, &session)?;
            Ok((session, profiles))
        }
        Err(e) => Err(e),
    }
}

pub struct NuvioSource {
    state: Mutex<State>,
    addons: Mutex<Option<Arc<Vec<Addon>>>>,
    selected_versions: Mutex<HashMap<String, String>>,
    sync: Mutex<sync::SyncState>,
    sync_refresh: Mutex<()>,
    search_generation: AtomicU64,
    id: String,
    name: String,
}

struct State {
    config: NuvioConfig,
    dirty: bool,
}

impl NuvioSource {
    pub fn new(config: &NuvioConfig) -> Self {
        Self {
            state: Mutex::new(State {
                config: config.clone(),
                dirty: false,
            }),
            addons: Mutex::new(None),
            selected_versions: Mutex::new(HashMap::new()),
            sync: Mutex::new(sync::SyncState::default()),
            sync_refresh: Mutex::new(()),
            search_generation: AtomicU64::new(0),
            id: config.id.clone(),
            name: config.name.clone(),
        }
    }

    /// Read profiles, renewing an expired access token once. Rotation is
    /// serialized so concurrent callers cannot reuse the same refresh token.
    pub fn profiles(&self) -> Result<Vec<Profile>> {
        let mut state = self.state.lock().unwrap();
        let session = Session {
            access_token: state.config.access_token.clone(),
            refresh_token: state.config.refresh_token.clone(),
        };
        match pull_profiles(&session) {
            Ok(profiles) => Ok(profiles),
            Err(Error::Auth(_)) => {
                let renewed = refresh_saved(&state.config.refresh_token)?;
                state.config.access_token = renewed.access_token.clone();
                state.config.refresh_token = renewed.refresh_token.clone();
                state.dirty = true;
                pull_profiles(&renewed)
            }
            Err(e) => Err(e),
        }
    }

    fn account_request(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<Vec<u8>> {
        let mut state = self.state.lock().unwrap();
        let request = |session: &Session| {
            let headers: &[(&str, &str)] = if body.is_some() {
                &[("Content-Type", "application/json")]
            } else {
                &[]
            };
            let reply = client(Some(&session.access_token)).request(
                method,
                &format!("{BASE}{path}"),
                headers,
                body,
                8 * MAX_RESPONSE,
            )?;
            json_reply(reply, path)
        };
        let session = Session {
            access_token: state.config.access_token.clone(),
            refresh_token: state.config.refresh_token.clone(),
        };
        match request(&session) {
            Ok(bytes) => Ok(bytes),
            Err(Error::Auth(_)) => {
                let renewed = refresh_saved(&state.config.refresh_token)?;
                state.config.access_token = renewed.access_token.clone();
                state.config.refresh_token = renewed.refresh_token.clone();
                state.dirty = true;
                request(&renewed)
            }
            Err(e) => Err(e),
        }
    }

    fn account_get(&self, path: &str) -> Result<Vec<u8>> {
        self.account_request("GET", path, None)
    }

    pub(super) fn rpc(&self, name: &str, body: serde_json::Value) -> Result<serde_json::Value> {
        if !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err(Error::Config("invalid Nuvio RPC name".into()));
        }
        let body = serde_json::to_vec(&body)?;
        let bytes = self.account_request("POST", &format!("/rest/v1/rpc/{name}"), Some(&body))?;
        if bytes.is_empty() {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(Into::into)
    }

    /// Enabled profile addons, in account order. Profiles sharing addons use
    /// the primary profile's list.
    pub fn addons(&self) -> Result<Arc<Vec<Addon>>> {
        let started = std::time::Instant::now();
        let mut cache = self.addons.lock().unwrap();
        if let Some(addons) = cache.as_ref() {
            return Ok(addons.clone());
        }
        let selected = self.state.lock().unwrap().config.profile_index;
        let profiles = self.profiles()?;
        let profile = profiles
            .iter()
            .find(|p| p.profile_index == selected)
            .ok_or_else(|| Error::NotFound("selected Nuvio profile".into()))?;
        let addon_profile = if profile.uses_primary_addons {
            1
        } else {
            selected
        };
        let path = format!(
            "/rest/v1/addons?select=url,name,enabled,sort_order&profile_id=eq.{addon_profile}&order=sort_order.asc"
        );
        let bytes = self.account_get(&path)?;
        let rows: Vec<AddonRow> = serde_json::from_slice(&bytes)?;
        let urls: Vec<_> = rows
            .into_iter()
            .filter(|row| row.enabled)
            .map(|row| row.url)
            .collect();
        let mut addons = Vec::new();
        let mut first_error = None;
        let results = std::thread::scope(|scope| {
            urls.iter()
                .map(|url| scope.spawn(|| Addon::load(url.clone())))
                .collect::<Vec<_>>()
                .into_iter()
                .map(std::thread::ScopedJoinHandle::join)
                .collect::<Vec<_>>()
        });
        for result in results {
            match result {
                Ok(Ok(addon)) => addons.push(addon),
                Ok(Err(error)) if first_error.is_none() => first_error = Some(error),
                Err(_) if first_error.is_none() => {
                    first_error = Some(Error::Config("Nuvio addon load failed".into()));
                }
                _ => {}
            }
        }
        if addons.is_empty()
            && let Some(error) = first_error
        {
            return Err(error);
        }
        let addons = Arc::new(addons);
        *cache = Some(addons.clone());
        log::info!(
            "Nuvio loaded {} addon manifests in {:.2} s",
            addons.len(),
            started.elapsed().as_secs_f32()
        );
        Ok(addons)
    }
}

#[derive(Deserialize)]
struct AddonRow {
    url: String,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

impl Source for NuvioSource {
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn kind(&self) -> SourceKind {
        SourceKind::Nuvio
    }
    fn describe(&self) -> String {
        format!("Nuvio \"{}\"", self.name)
    }
    fn as_catalog(&self) -> Option<&dyn Catalog> {
        Some(self)
    }

    fn list(&self, location: Option<&str>) -> Result<Vec<Entry>> {
        if location.is_some() {
            return Err(Error::NotFound("Nuvio folder".into()));
        }
        let selected = self.state.lock().unwrap().config.profile_index;
        if !self.profiles()?.iter().any(|p| p.profile_index == selected) {
            return Err(Error::NotFound("selected Nuvio profile".into()));
        }
        Ok(Vec::new())
    }

    fn open(&self, location: &str) -> Result<Arc<dyn ByteSource>> {
        self.open_resource(location)
    }

    fn sidecars(&self, video: &Entry) -> Result<crate::Sidecars> {
        self.subtitles_for(video)
    }

    fn watch_session(&self, video: &Entry) -> Option<crate::WatchSession> {
        self.start_watch(video)
    }

    fn report_watch(&self, session: &crate::WatchSession, event: crate::WatchEvent) -> Result<()> {
        self.push_watch(session, event)
    }

    fn updated_config(&self) -> Option<SourceConfig> {
        let mut state = self.state.try_lock().ok()?;
        if !state.dirty {
            return None;
        }
        state.dirty = false;
        Some(SourceConfig::Nuvio(state.config.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, resp};

    #[test]
    fn connectivity_check_uses_no_account_credentials() {
        let server = TestServer::start(|request| {
            assert_eq!(request.path(), "/functions/v1/health-check");
            assert_eq!(request.header("apikey"), None);
            assert_eq!(request.header("Authorization"), None);
            resp(200, "ok", &[])
        });
        check_connectivity_at(&server.base).unwrap();
    }

    #[test]
    fn connectivity_check_treats_a_server_failure_as_offline() {
        let server = TestServer::start(|_| resp(503, "", &[]));
        assert!(check_connectivity_at(&server.base).is_err());
    }

    #[test]
    fn signs_in_lists_profiles_and_rotates_an_expired_session() {
        let server = TestServer::start(|request| {
            assert_eq!(request.header("apikey"), Some(API_KEY));
            match (request.path(), request.header("Authorization")) {
                ("/auth/v1/token", None) if request.url.contains("grant_type=password") => {
                    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
                    assert_eq!(body["email"], "user@example.com");
                    assert_eq!(body["password"], "secret");
                    resp(
                        200,
                        r#"{"access_token":"fresh","refresh_token":"rotated"}"#,
                        &[],
                    )
                }
                ("/auth/v1/token", None) if request.url.contains("grant_type=refresh_token") => {
                    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
                    assert_eq!(body["refresh_token"], "saved-refresh");
                    resp(
                        200,
                        r#"{"access_token":"fresh","refresh_token":"rotated"}"#,
                        &[],
                    )
                }
                ("/rest/v1/rpc/sync_pull_profiles", Some("Bearer saved-access")) => {
                    resp(401, "", &[])
                }
                ("/rest/v1/rpc/sync_pull_profiles", Some("Bearer fresh")) => resp(
                    200,
                    r#"[{"profile_index":1,"name":"Main","uses_primary_addons":false,"pin_enabled":false},{"profile_index":7,"name":"Unsupported"}]"#,
                    &[],
                ),
                _ => resp(404, "", &[]),
            }
        });

        let session = token_request_at(
            &server.base,
            serde_json::json!({
                "email": "user@example.com", "password": "secret"
            }),
            "password",
        )
        .unwrap();
        let profiles = pull_profiles_at(&server.base, &session).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Main");

        let saved = NuvioConfig {
            id: "account".into(),
            name: "Nuvio".into(),
            email: "user@example.com".into(),
            access_token: "saved-access".into(),
            refresh_token: "saved-refresh".into(),
            profile_index: 1,
            profile_name: "Main".into(),
            skip_source_selection: false,
        };
        let (rotated, profiles) = resume_profiles_at(&server.base, &saved).unwrap();
        assert_eq!(rotated.refresh_token, "rotated");
        assert_eq!(profiles.len(), 1);
        assert_eq!(
            server.count(|r| r.url.contains("grant_type=refresh_token")),
            1
        );
    }

    #[test]
    fn debug_output_never_contains_tokens_or_passwords() {
        let config = NuvioConfig {
            id: "account".into(),
            name: "Nuvio".into(),
            email: "user@example.com".into(),
            access_token: "private-access-token".into(),
            refresh_token: "private-refresh-token".into(),
            profile_index: 1,
            profile_name: "Main".into(),
            skip_source_selection: false,
        };
        let session = Session {
            access_token: config.access_token.clone(),
            refresh_token: config.refresh_token.clone(),
        };
        let debug = format!("{config:?} {session:?} {:?}", Secret("password".into()));
        assert!(!debug.contains("private-access-token"));
        assert!(!debug.contains("private-refresh-token"));
        assert!(!debug.contains("password"));
    }
}
