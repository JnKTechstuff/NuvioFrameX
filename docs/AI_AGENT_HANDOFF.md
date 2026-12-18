# NuvioFrameX: AI agent handoff

## Objective and boundaries

Build a native Steam Frame VR app by adding Nuvio account and addon support to [FramePlayerX](https://github.com/remotesojourner/frameplayerx). The new fork is [JnKTechstuff/NuvioFrameX](https://github.com/JnKTechstuff/NuvioFrameX). Preserve FramePlayerX's OpenXR, Vulkan, V4L2 hardware decode, cinema, controller, and existing media-source implementations. Implement the Nuvio integration as isolated Rust modules with small wiring changes so upstream updates remain mergeable.

Priority order:

1. Nuvio email/password sign-in, token refresh, and profile selection.
2. Read the selected profile's enabled addon URLs; browse catalogs, search, show metadata and series episodes.
3. Query stream choices and subtitles, then play supported media through FramePlayerX's existing pipeline. Preserve required request headers and identify unsupported stream types explicitly.
4. Two-way library, watch progress, and watched-history sync, including deletion events and stable content/episode IDs.
5. Collections and home layout where they fit the existing UI.

Nuvio JavaScript provider plugins and exhaustive app-setting parity are low priority. Do not introduce an Android player stack or a separate live translation layer. This is a FramePlayerX fork with native Nuvio source integration; no third-party plugin SDK is documented for FramePlayerX. Do not claim device playback works until tested on the Steam Frame.

## Verified Nuvio interfaces

The [public Nuvio Server API](https://nuvio.tv/docs/server-api) documents a Supabase-compatible REST/auth service at `https://api.nuvio.tv`. Use its **published publishable key**, not a service-role key or the older anonymous key. The documented sign-in flow is email/password at `/auth/v1/token?grant_type=password`, followed by refresh-token rotation. Store tokens in FramePlayerX's existing restricted-permission source configuration or another equivalently protected local store; never log credentials or tokens.

The public API exposes profiles (`sync_pull_profiles`, up to six public-client slots), ordered profile addons (`GET /rest/v1/addons?...`), library snapshots and delta cursors, watch-progress snapshots and deltas, watched-history snapshots and deltas, collections, and profile/home settings. Library has incremental item upsert/delete RPCs. Progress/history pushes merge; deletion needs explicit RPCs. `sync_push_addons`, `sync_push_profiles`, `sync_push_collections`, and legacy `sync_push_library` are **full replacement** and can delete omitted data. Prefer read-only addon/profile pulls initially. For delta bootstrap, capture a cursor, pull all snapshot pages, then apply events after that cursor in order. Preserve Nuvio `content_id`, `content_type`, `video_id`, season, and episode so sync does not conflate versions or episodes.

Nuvio's server API stores account state; it does **not** provide a documented endpoint for ready-to-play streams. The [addon protocol](https://nuvio.tv/docs/addon-protocol) supplies `manifest`, `catalog`, `meta`, `stream`, and `subtitles` resources over HTTP. Addon manifest URLs can carry a query string that must be appended to resource requests. Match manifest `types`/`idPrefixes`, URL-encode path segments, respect addon order, page catalogs using `skip`, use the first valid metadata response, and combine stream/subtitle results from matching addons. Preserve stream `behaviorHints.proxyHeaders.request` and subtitle headers when present. Stream results can contain a media URL, an external page, or a YouTube ID; only playable media URLs can go directly to FramePlayerX. Verify HLS, DASH, and torrent/magnet behavior against the actual player before claiming support. Nuvio-specific `player` and `library` addon events are documented separately in [tracking events](https://nuvio.tv/docs/tracking-events).

Nuvio's on-device JavaScript provider plugins are distinct from HTTP addons. Their execution runtime is outside the current scope. [Nuvio TV's plugin manager](https://github.com/NuvioMedia/NuvioTV/blob/dev/app/src/full/java/com/nuvio/tv/core/plugin/PluginManager.kt) shows the separate repository/scraper model.

## FramePlayerX integration points

- `crates/fp-sources/src/lib.rs`: `Source` trait, `build()` factory, and source exports.
- `crates/fp-sources/src/config.rs`: `SourceKind`, `SourceConfig`, credentials, and source persistence.
- `crates/fp-sources/src/catalog.rs`: rich catalog model and `Catalog` trait. Map Nuvio addon catalogs and metadata here.
- `crates/frameplayerx/src/app/sources.rs`: source browsing and UI routing.
- `crates/frameplayerx/src/playback.rs`: playback selection, source I/O, and watch reporting.
- `crates/frameplayerx/src/services.rs`: source lifecycle and background services.
- `docs/DEVELOPMENT.md`: upstream build and test instructions. The Rust workspace builds on Linux or WSL2, not native Windows. ARM64 packages use `cargo zigbuild`.

Keep all Nuvio HTTP/auth/sync protocol code under a dedicated `crates/fp-sources/src/nuvio/` module or crate; wire it into the existing `Source`/`Catalog` interfaces. Network work must run off the XR frame loop. Reuse FramePlayerX's playback, decoder, subtitle, and VR rendering paths.

## Repository and upstream maintenance

Local checkout: `NuvioFrameX/` beside the earlier NuvioFrame work. `origin` points to `JnKTechstuff/NuvioFrameX`; `upstream` points to `remotesojourner/frameplayerx`. The fork was created from upstream `main` with only its main branch. Keep integration changes easy to review and merge; use feature branches for substantial work. Do not merge or publish a release merely because a build passes; headset testing is a separate gate.

At the time this handoff was written, `.github/workflows/sync-upstream.yml` and an edit to `.github/workflows/ci.yml` existed **locally and uncommitted**. The sync workflow proposes a daily upstream merge; the CI edit removes automatic push/tag builds while retaining PR and manual runs. Inspect and finalize these before pushing. Upstream merges can conflict and need manual resolution; a scheduled workflow cannot guarantee conflict-free updates. Avoid two simultaneous package builds.

The earlier `JnKTechstuff/NuvioFrame` repository is the old Nuvio-based project. It is separate from this fork. Its Steam Frame decoder and VR experiments are background evidence, not code to copy wholesale into FramePlayerX.

## Verification gates

1. Confirm the new source appears and can sign in without exposing credentials in logs.
2. Verify one profile's addon catalog, search, series episode, multiple stream choices, and subtitle selection using controlled addon responses.
3. Verify ID mapping and snapshot/delta sync for library, progress, and history, including deletes and another Nuvio client changing the same profile.
4. Build one ARM64 package; test launch, controller navigation, hardware decode, cinema, and VR media on the Steam Frame. Report supported and unsupported stream types from actual tests.

Sources: [Nuvio Server API](https://nuvio.tv/docs/server-api), [Nuvio addon protocol](https://nuvio.tv/docs/addon-protocol), [Nuvio tracking events](https://nuvio.tv/docs/tracking-events), [FramePlayerX development guide](https://github.com/remotesojourner/frameplayerx/blob/main/docs/DEVELOPMENT.md), [FramePlayerX source contract](https://github.com/remotesojourner/frameplayerx/blob/main/crates/fp-sources/src/lib.rs).

