# Developing FramePlayerX

How to build, test and release FramePlayerX, and how the code fits
together. For using the app, see the [user guide](USER-GUIDE.md).

## Requirements

- **Linux** (Ubuntu or Debian), or **Windows with Ubuntu under WSL2**. The
  workspace doesn't build on Windows itself.
- Rust through rustup, which installs the version in `rust-toolchain.toml`
  (the one CI uses) with clippy, rustfmt and the ARM64 target.
- The tools in `tools/requirements.txt`, from a virtualenv (the file says
  how): zig and cargo-zigbuild for builds for the Frame, meson for dav1d
  and libass's libraries (Ubuntu's 1.3 can't use zig's linker), and
  git-cliff for releases.
- For FFmpeg and libass: ninja, nasm, pkg-config and a C++ compiler
  (HarfBuzz).

On Ubuntu, `tools/local-xr.sh setup` installs Monado and the tools FFmpeg
needs with apt, then builds FFmpeg, in one go.

## Build and test

```bash
tools/build-ffmpeg.sh x86_64 aarch64      # FFmpeg 7.1 with dav1d and zlib, and libass, into third_party/
export LD_LIBRARY_PATH=$PWD/third_party/ffmpeg/x86_64/lib
cargo test --workspace                    # GPU tests use any Vulkan device (lavapipe is fine)
cargo clippy --workspace --all-targets   # lints are in [workspace.lints]
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
(cd tools/frame-desktop-install && python3 -m unittest)   # the Desktop Mode installer
shellcheck packaging/*.sh tools/*.sh tools/frame-desktop-install/*.sh   # as CI does
```

Under WSL, keep the Linux build off the Windows drive with
`export CARGO_TARGET_DIR=~/.cache/frameplayerx-target`, as
`tools/local-xr.sh` does.

## Code style

`cargo fmt` formats. Clippy, with the lints in `[workspace.lints]`, has to
pass with warnings denied, as it does in CI.

Comments say what the code can't:

- Each module starts with `//!`: what it is for, in a sentence or a short
  paragraph.
- `///` documents an item when its name and signature leave something out:
  units, what `None` means, that it blocks, what it costs. A field called
  `title` needs no `/// Title.`
- `//` inside a function says why: a hardware or server quirk, an
  invariant, a workaround and what it works around. Not what the next line
  does.
- Every `unsafe` block has a `// SAFETY:` comment saying why it is sound
  (clippy checks).
- No commented-out code. A known gap is an issue, not a `TODO`.

## Translations

The interface's text is in [Fluent](https://projectfluent.org/) files, one
per language: `crates/frameplayerx/i18n/<language>/frameplayerx.ftl`.
English is the source; every other language translates its messages, and a
message a language lacks shows in English. Translators work on
[Codeberg Translate](https://translate.codeberg.org/projects/frameplayerx/),
which sends their changes as pull requests (see [Help translate](../README.md#help-translate)).
What's New lines aren't among them: see [What's New](#whats-new).

- Text the interface shows goes through `tr!("message-id")`, or
  `tr!("message-id", name = value)` with arguments. Add the message to the
  English file only, with a comment saying where it shows, "Short." for a
  button, chip or tab. The build checks each `tr!` against the English
  file: an unknown id or arguments that don't match don't compile.
- `tr!` without arguments returns a `&'static str`, kept until the
  language changes. `const` and `static` items can't call it, so lists of
  labels are functions.
- Errors from `fp-sources` and `fp-media` are put into words in
  `ui/errors.rs`. Text from servers, decoders and drivers shows as it comes.
- The phone remote's pages (`crates/fp-remote/src/web/`) are filled in as
  they are served, with the messages `remote_page_text` in `services.rs`
  hands over in the app's language: `{{remote-send:Send}}` in the HTML,
  `t('remote-sent', 'Sent to headset')` in `app.js`, each with the English
  for one it doesn't.
- A new language: its folder (Weblate adds it) and an entry in `LANGUAGES`
  in `src/i18n.rs`, named in itself. Steam's name for it goes in
  `steam_code` if Steam has it. egui can't yet show right-to-left text or
  scripts that need shaping (Arabic, Hebrew, Thai, the Indic scripts).

```bash
cargo test -p frameplayerx every_translation -- --nocapture   # each file parses, uses only English's ids and arguments; prints how much is translated
UI_LANGUAGE=pseudo tools/ui-preview.sh /tmp/pseudo   # every screen in a made-up language
UI_LANGUAGE=de tools/ui-preview.sh /tmp/de           # or es, fr, pl, ja, zh-CN, zh-TW
```

The made-up language is English with its letters accented and its vowels
doubled: text left untranslated stands out, and text that only just fits
in English shows where German won't. Japanese and Chinese use the
headset's Noto Sans CJK; for the preview, install it with
`sudo apt install fonts-noto-cjk`.

## Repository layout

| Crate | Purpose |
|---|---|
| `frameplayerx` | The app: the XR loop, the interface, and wiring everything together |
| `fp-core` | Shared types: formats and their detection, view settings, the source contract, data folders |
| `fp-ffmpeg-sys` | Bindings to the bundled FFmpeg 7.1, per architecture (`tools/gen-ffmpeg-bindings.sh`) |
| `fp-media` | Demuxing, decoding (V4L2 hardware, 10-bit HEVC as Q10C; software; 3D Blu-ray and MV-HEVC rewritten for the hardware decoder), Dolby Vision RPUs, the A/V clock, audio output (ALSA, or PulseAudio's client library for an output picked), subtitles (libass for ASS), thumbnails |
| `fp-render` | The Vulkan renderer: the projection shader for every format, the Q10C to P010 conversion (Dolby Vision applied in it), egui panels, quads |
| `fp-xr` | OpenXR: the session and swapchains, controller input, passthrough |
| `fp-xr-loader` | Finds the active OpenXR runtime and loads it directly, with no Khronos loader to ship (shared with `frame-probe`) |
| `fp-library` | The SQLite database: folder scanning, the metadata and thumbnail worker, search, watch history |
| `fp-sources` | Sources: local folders, HTTP, WebDAV, DLNA, SMB, SFTP, NFS, DeoVR and HereSphere feeds, Jellyfin, Emby and Plex |
| `fp-haptics` | Funscripts, the sync engine, and TCode, Buttplug and Handy devices |
| `fp-remote` | The DeoVR remote API and the phone web remote |
| `fp-updater` | Signed update manifests, download, install and rollback; the `fp-release` maintainer tool |
| `frameplayerx-install` | The PC installer: pairs with the headset and installs over SSH |
| `frame-probe` | Reports what a Steam Frame offers a native app (see [The platform probe](#the-platform-probe)) |

| Folder | What's in it |
|---|---|
| `assets/` | The logo (`logo.svg`), the Steam library artwork made from it, the docs' install buttons, and the README's website and Discord icons |
| `site/` | The website at frameplayerx.org.uk (see [Project website](#project-website)), including the page the README's Frame Control button opens (see [Install buttons](#install-buttons)) |
| `packaging/` | What goes in the release zip besides the binary: the launcher, a README and the licences |
| `tools/` | Build, package, preview and test scripts |
| `tools/frame-desktop-install/` | The Desktop Mode installer: a Python script, and the install and uninstall `.desktop` launchers and the `install.sh` that download and run it (see its [README](../tools/frame-desktop-install/README.md)) |
| `tools/crash-relay/` | Cloudflare Worker and build script for the [website](#project-website) and [crash relay](#crash-reports) |

## How it fits together

**The app loop.** One loop owns the OpenXR session and the Vulkan device.
Each frame it reads the controllers, builds the interface with egui and
draws both eyes: the video through the projection shader, then the panels
as quads in the scene. Interface code doesn't change the app's state
itself: it returns `Action`s that `App::apply` carries out. Anything slow
(opening a video, browsing a server, scanning folders, checking for
updates) runs as a background job whose result comes back on a channel, so
a frame doesn't wait on the network.

**Video.** FFmpeg demuxes through fp-core's `ByteSource`, so every network
protocol is implemented in Rust and looks like a file to FFmpeg. H.264 and
HEVC go to the Frame's V4L2 stateful decoder; anything it can't take is
decoded in software. Frames are uploaded to Vulkan as YUV and converted in
the shader, which maps each pixel of each eye onto the video for the chosen
projection and stereo layout. HDR is tone mapped there too, with BT.2390's
curve to the scene's peak, after compressing BT.2020 colours into BT.709
(`fp-render/src/hdr.rs`); a small compute pass counts each new HDR frame's
brightness into a histogram the peak comes from (`peak.rs`). 10-bit HEVC
comes out of the decoder as Q10C (Qualcomm's compressed TP10), which only
the GPU can read: `fp-render/src/q10c.rs` reads it through TP10 texture
descriptors made from Turnip's own (`VK_EXT_descriptor_buffer`) and turns
it into P010 planes in a compute pass.

The player's hardware-decoded frames aren't copied at all on the Frame:
the decoder lends each frame its buffer, exported as a DMA-BUF
(`VideoFrame::shared`), and the renderer imports each buffer once and
reads it where it is (`fp-render/src/shared.rs`), NV12 and Q10C by the eye
passes. A frame holds its buffer until the GPU is done with it, then the
decoder has it back. When the driver would be left with fewer buffers than
it needs, or an import fails, frames are copied out as before. So are 8-bit
HDR frames, whose scenes are measured in the planes the renderer uploads.

A 10-bit frame read in place isn't converted either: the eye passes
sample its Q10C planes through TP10 descriptors (`fp-render/src/tp10_eyes.rs`,
`shaders/planes_tp10.wgsl`), which saves the conversion pass, about 6 ms for
an 8K frame. A descriptor reads at most 2^24 samples, so each plane is read in
overlapping bands of rows, and a sample comes from the band whose middle is
nearest, where its bilinear neighbours are too. TP10 descriptors exist only
as bytes, so this pipeline takes all its descriptors from descriptor
buffers, the scene's parameters included. An HDR frame's brightness is
counted through the same descriptors (`shaders/peak_tp10.wgsl`). A frame the
decoder had to copy out, and Dolby Vision's below, are still converted.

Dolby Vision pictures with no HDR10 or SDR base (IPT-PQ-c2: profile 5, and
profile 20, the 3D films of streaming services) are turned into BT.2020 PQ
as their RPUs say, so the rest of the renderer sees HDR10.
`fp-media/src/dovi.rs` reads each picture's RPU (FFmpeg's decoder attaches
it; the hardware decoder's frames get it from their packet, by pts) into
reshaping curves and matrices. A Q10C frame gets them in the conversion
itself, the `dovi` entry of `shaders/q10c.wgsl` with `dovi.wgsl`, which
reads TP10 once and writes P010 once, so it costs about what the plain
copy did (4 ms for a 4K-per-eye pair on the Frame). A software decoder's frame gets them in place after its
upload (`dovi_planes.wgsl`), and a thumbnail on the CPU after scaling
(`Dovi::pq_rgb`). Chroma is reshaped once per chroma sample, with the mean
luma of its four pixels. A stream is IPT-PQ-c2 by its colour fields or, when
they say nothing, by its Dolby Vision configuration (`dovi::ipt_stream`).

Comfort focus (`fp-render/src/focus.rs`) measures how close what the
viewer looks at is, 20 times a second. After the eye passes, the scene
shader's `fs_focus` draws strips of both eyes' luma round the aim into a
small float target with the eye passes' own pipeline layout and bindings,
so it reads every frame they read, one in the decoder's buffer included.
The strips lie on a lattice of angles about the cameras' baseline, whose
rows are the lines both cameras see a point on, so a disparity is a shift
along a row wherever the aim is; `shaders/focus.wgsl` then matches the
strips in a compute pass, at 192 candidate disparities that reach from
far away to 0.1 m, the scores are read back once the slot's fence
has signalled, and the disparity found is triangulated into a distance
(`focus::nearness`). The aim is the gaze smoothed in head axes
(`focus::AimFilter`), measured on every new video frame and after every
eye movement of a degree or more. The distance in focus moves once two
readings in a row agree on another distance, not when the eyes move:
measurements with nothing to match don't come between them, within half a
second, so something that reads only now and then still takes over.
Something more than a fifth nearer takes over only once it has stayed: a
quarter of a second after the eyes landed for it or where the head aims,
a second while the eyes rest where they were, so what passes in front of
what is looked at and is gone again moves nothing (the runtime gives one
gaze for both eyes, not what they converge on); a distance the eyes were
on in the last five seconds needn't wait when they land back on it. The
easing follows it only for a change of a fifth or more, more to the
side where readings are less precise, and then by what is beyond that
fifth only, so the eyes going back and forth between two parts of
something move it once (`focus::ComfortFocus`). A patch gives a reading
only with texture within 6° of the aim: matches between things farther
out, with a plain patch between them, are chance. It glides in
over about a second, and out once something farther has stayed in
focus for a quarter of a second, or once the distance it was for hasn't
been read for a second. The re-projection follows the distance
only once keeping its own would misalign what is looked at by more than
0.15° (`focus::redraw_lever`): never with the head level and facing the
video's front, closely lying down, where the pictures would come apart
up and down. The part of each eye's offset from its camera that lies along
the line through the eyes (all of it with the head turned to one side of
the video and the eyes level) only moves the pictures towards or away from
each other, which the eyes follow: that part is drawn for a distance of
its own, which goes by what is beyond a fifth as the easing does
(`params::set_comfort_focus` stretches it by how much nearer that distance
is), so the eyes going over something near there don't move the pictures
at every look. Towards the video's left and right edges (from 30° to the
side, fully past 45°) it gives twice the 0.15° and glides after a landing
too, rather than going at once. Those changes are gentle because they
show while the eyes rest on something. When the eyes jump, the aim goes
where they land at once (`AimFilter::take_landed`: the smoothing has
caught up and two samples running are close together), and what is read
there in the next 0.3 s is acted on while they are still converging on it: the
re-projection in about 0.06 s, the easing out for something farther in
about 0.13 s and without the wait, the easing in for something nearer in
about 0.3 s (later, the eyes have converged on it all the way and must
let go again as it comes). The eye passes start each eye's rays at its
offset from its camera, taken from the headset's eye poses, and intersect them with a sphere of the measured
radius round that camera (`Params.focus.w` and `eyes`), and turn the eyes'
pictures apart about the head's up to ease close things (`focus.z` and
`relief`); the measurement leaves both out, reading the video as filmed.

A frame whose eye pictures wouldn't change isn't drawn. `Renderer::prepare`
works out the eye passes and compares them with the last drawn: the
scene's parameters without each eye's view (nor, for a 180°/360° video,
where the picture is placed, which follows the head's position), the
video frame, the subtitle overlay, the cinema, the foveation and the quads
drawn into the eyes (the subtitle strip, a menu while it fades), each
panel's picture by its version and within 3 mm of where it was. With them
all the same, comfort focus off, the eyes within 3 mm (0.3 mm in a cinema,
whose nearest seats would jump) and 5° of where they were and the gaze
within 15° (well inside foveation's 30° of full detail), for at most half
a second, `Renderer::reuse_eyes` records nothing
and `XrSession::end_frame` submits the eye images last released again
with the views they were drawn for; the runtime turns them to where the
head is (by rotation only, as no depth is submitted). Otherwise
`XrSession::acquire_eyes` takes new ones for `Renderer::record_eyes`. An
HDR scene's peak, read back two frames late, draws again only once it
moves by more than 0.01 of a PQ code.

**Sources and browsing.** Every source implements one `Source` trait
(`list`, `open`, `details`). Each kind gets its own browser in `ui/`:
`local.rs`, `folders.rs`, `catalog.rs` and `feeds.rs`, built from the
shared pieces in `ui/page.rs`. Network browsing does not index new videos
in the database; a video gets a row when it's opened. Browsing can migrate
existing rows after learning their stable identities.

Persistent source references use
`source://source/<encoded-source-id>/<kind>/<encoded-key>`
(`fp-sources/src/location.rs`). Each component is encoded separately; the
key is one opaque segment, including any encoded path separators. HTTP(S),
WebDAV, SMB, SFTP and NFS keys are relative to the configured root; a whole
NFS server's can name the export they are in as an encoded first segment
(`%2Fvolume1%2Fvideos/clip.mp4`), so an NFS source edited between the whole
server and an export, or to another export on the same server, has its saved
locations moved over (`nfs::rekey`). Jellyfin and Emby
keys retain item and version IDs, and DLNA uses object IDs rather than
resource URLs. Feeds use published stable scene IDs where available;
otherwise scene, media and asset URLs remain exactly as published,
including external and signed URLs. Changing the configured feed address
does not rebase those URLs. Plex keeps its existing format described below.
Sources resolve these references against their current configuration at
open time. The configured source ID is the namespace: editing its endpoint
preserves identity, while removing and adding it again creates a new one.
Local paths and removable-volume identities keep their existing formats.

`Source::canonical_location` performs no I/O: it recognizes owned legacy
locations from configuration or aliases learned while browsing. External
or signed URLs are not guessed; a published feed ID can identify a signed
scene URL, while an unknown old DLNA URL cannot be mapped from its address
alone. The opener dispatches every source-qualified location to its exact
owner, including artwork, scripts and subtitles; missing or mismatched
owners fail without trying another source or plain HTTP.

`Services` migrates legacy references before starting the metadata worker
and before replacing source configurations, while the old endpoint/root
is still known. Browsing retries migration after learning aliases.
`Library::rewrite_source_locations` updates only locator columns, including
sidecars, artwork and selected subtitle files, in one source-scoped
transaction. Media primary keys, user settings and history/playlist
foreign keys stay intact. A row whose new location another row already has
keeps its own, while the rest of the source moves; rows are never merged or
replaced.

Jellyfin, Emby and Plex implement `fp_sources::Catalog`, the shared catalog
query, item and capability contract. `ui/catalog.rs` owns their page stack;
wire parsing stays in `mediabrowser/` and `plex/`. Capability flags hide
unsupported server favorites and filters. The old `Mb*` names remain
aliases for callers of the MediaBrowser API.

A video's intro, recap and credits (`fp_core::source::Segment`) come with
its details: Jellyfin's media segments (a `/MediaSegments` request; its
Outro is the credits), Emby's `IntroStart`, `IntroEnd` and `CreditsStart`
marker chapters, and Plex's markers (`includeMarkers`); only Jellyfin marks
recaps. `skips.rs` turns them into Skip intro, Skip recap, Skip credits or
the Up next card in the last credits. `catalog::next_episode` finds the
episode after one with `Catalog::item`, `episodes` and `seasons`, so every
server shares it; the app adds it to Up next while the queue began with one
video opened alone (`Queue::follows_series`), and the card offers only it
(`Queue::next_episode`).

Plex genre filters use facet IDs. Studio filters use studio names with the
string equality operator (`studio==...`), encoded once; PMS may already
URL-encode studio choice keys.

Plex linking (`ui/plex.rs`, `app/plex.rs`) uses the existing action/job
flow. Its default **Link with code** method displays a code to enter at
`plex.tv/link` on a phone or computer, then polls for approval; it reuses
the common pairing-code and cancellation labels. **Access token** is the
secondary method for an existing server URL and token. A tested configuration
records the machine identifier, connection choices, server token and account
credentials. New links use Plex's traditional short-PIN flow at
`plex.tv/api/v2/pins`, without JWK registration or a device assertion, for
PMS compatibility. Existing saved device-key/JWT credentials remain readable
and retain their refresh path; credential updates are persisted without
rebuilding active sources. A live test confirmed server identity and library
access with a traditional token after the same server rejected a JWT with
HTTP 401. Playback and remote access still need live validation.
`plex://source/<source-id>/<machine-id>/...` locations contain no tokens;
the opener routes them only to their owning source. Artwork and external
subtitles use that same authenticated opener. Named HTTP headers are
origin-scoped, including range reads and redirects.

The Plex form has one **Connection** selector: **Local only** (the default
for new sources), **Direct connections**, or **Direct + Relay**. Its UI enum
maps to the existing `PlexConfig.local_only`/`allow_relay` flags, so saved
configurations need no migration and edits retain their previous mode.
The descriptions distinguish free local playback from remote video, which
requires Plex Pass for the viewer or server owner, or Remote Watch Pass for
the viewer. A LAN address does not guarantee local classification: Plex can
treat another subnet or VLAN as remote. Relay uses the same subscription
requirements and is limited to 2 Mbit/s.

`HttpClient` also supports an origin-scoped address fallback after DNS
resolution or connection failure, including a TLS handshake timeout. It
reserves time for the advertised socket within the connection timeout and
logs the attempt at Info level. The URL hostname, TLS SNI and certificate
verification stay unchanged; certificate rejection never triggers a retry.
Plex supplies the same discovered connection's advertised IP address and
port only for non-relay `plex.direct` URLs; server machine
identity validation still applies. This resolves DNS rebinding failures
where the server is reachable, without changing routing or firewall rules.

Original Plex playback requests a decision with `directPlay=1`, `hasMDE=1`
and explicit `mediaIndex`/`partIndex` values. `subtitles=none` leaves
subtitle rendering to the local player while keeping embedded tracks and
sidecars available. Codec and container support is decided by the local
player instead of Plex's generic client profile;
authentication and server playback denials still apply. If the local
player cannot open the original, Automatic uses the existing transcode
fallback. Both MDE and legacy decision errors are checked before opening
the original Part.

Plex transcodes use progressive Matroska over `ByteSource`, not FFmpeg
networking. Restarting after a seek creates an encoding session distinct
from the watch-report session and stops the previous encoding. Original
server track IDs survive the restart. Plex (1.43.6) plays the audio and burns
in the subtitles saved for the video, whatever the address asks for, so a
picked track is saved there first (`PUT /library/parts/<id>`). Its other apps
follow what is saved, so the Audio language setting isn't.

**Libraries and cards.** A library is a source (`SourceConfig::Library`)
whose folder is scanned into the database under its own id
(`Library::scan_folder`), on start, when its card is mounted, when its page
opens and on Scan now (`app/tasks.rs`). Files on microSD cards and USB
drives are located as `volume:<filesystem ID>/<path on the card>`
(`fp_core::volume`): the local source lists them so, the scanner stores
them so, and the opener resolves them to wherever the card is mounted, so
two cards with the same label and folders never share rows. A card's ID
comes from `/dev/disk/by-uuid`.

**Files that moved.** A row is found by its location, so a file under a new
one gets a new row. `media.known_by` holds what a video is known by wherever
its file goes: `file:<size>:<hash>` of its first and last 64 KB
(`fp_core::fingerprint`) and, from a media server, `movie:` or `episode:`
IMDb and TMDb IDs (`Entry::ids`). It is written once a video has opened, and
by the library's worker for older rows with something to keep. A new row
absorbs an earlier one (`fp-library/src/follow.rs`) when they share a file
key, or an ID on the same server at a similar length, and the earlier file
is gone: only a source answering "not found" counts, never one that is
offline, a card that is out or a filesystem that isn't mounted, for which
`media.mounted_from` keeps what it was mounted from. Scans do this for
libraries; the rest is done when a video opens
(`frameplayerx/src/follow.rs`), which asks about earlier files only for a
match, and looks for the new place of an entry whose file is gone. Jellyfin
and Emby give a replaced or renamed file a new item ID; Plex keeps the item
of a film or an episode.

**Watch sync.** Servers that keep watch state (Jellyfin, Emby and Plex, HereSphere
APIs that name an `eventServer`) also implement `Source::watch_session` and
`Source::report_watch` (`fp-sources/src/watch.rs`). The open video's `Watch`
(`frameplayerx/src/watch.rs`) turns what the player does each frame into
events: start, pause, resume, seek, speed, a tick every 10 s, and stop. One
thread sends every report in order, so a video's stop reaches the server
before the next one's start, and quitting waits up to 3 s for it. A
server's resume point (`Entry::resume`) wins over the database's.

**Audio track.** `frameplayerx/src/audio_track.rs` picks the one a video
starts with: the viewer's, else one in the Audio language setting, else the
file's own. A Jellyfin or Emby transcode has a single track, so it is asked
for by the server's own number (`AudioStreamIndex`), which isn't the stream's
place in the file. Servers encode AAC up to 5.1 only, so a 7.1 track is asked
for in Opus (`transcode::audio_codec`).

**Sound.** `fp-media/src/audio/mix.rs` turns decoded sound into the stereo
sent out, in pieces of 5 ms so that sound in place follows the head. Surround
is always decoded as 7.1. `surround.rs` knows where the speakers stand, and
`ears.rs` how sound from any direction reaches each ear, from measurements of
a dummy head that `tools/sound/make_ears.py` packs into `ears.bin`. With
Virtual surround off, the same 7.1 is mixed down as FFmpeg does it. The bass
channel, which FFmpeg leaves out, is added to both ears either way. Clearer
dialogue raises the centre channel, or the middle of a stereo mix around
2.5 kHz. Softer loud scenes is a compressor whose make-up gain keeps speech
(about -28 dB RMS in films) where it was. A limiter comes last, after the
volume, so nothing clips. A video's own sound settings are in its
`ViewSettings` with the rest of its adjustments, and go before
`Settings::sound`.

**Audio device.** Automatic plays through ALSA's `default`, which SteamOS
routes to PipeWire. An output picked in Settings plays through
`libpulse-simple` instead (`Pulse` in `fp-media/src/audio/output.rs`), with
numbered channels (`AUX0`, `AUX1`) in place of left and right. While the
headset's speakers are the default output, SteamOS 0.5.12 sends every stream
with ordinary channels through its spatial filter, which always ends at the
default output, whatever the stream asks for
(`/etc/wireplumber/scripts/spatial-node-config.lua`). `pactl` lists the
outputs (`frameplayerx/src/audio_outputs.rs`).

**Subtitles.** `frameplayerx/src/subtitles.rs` picks the track a video starts
with, from the Subtitles setting and the tracks' languages
(`fp_core::language` reads `ara`, `pt-BR`, `de.forced`). The player decodes
embedded tracks itself; files are loaded whole, their text turned into
UTF-8 first (`fp_media::subtitle_text`: `chardetng` finds the encoding and
`encoding_rs` decodes it), as FFmpeg drops each line that isn't. Text cues
are set by
cosmic-text (`ui/subtitle_text.rs`) with the system's fonts, loaded on a
thread at startup, so every script is shaped; egui sets them until then.
ASS and SSA tracks keep each event line as FFmpeg's decoder gives it
(`Cue::ass`) and the stream's or file's header; on a flat picture
`styled_subtitles.rs` hands them to libass (`fp_media::ass`, built by
`tools/build-ffmpeg.sh` without fontconfig, so fonts come from the video's
attachments, `fc-match` for the styles' families, and Noto Sans CJK as the
default) on a thread of its own, once a video frame, as animated
typesetting can take libass longer than a frame on the Frame; the renderer
lays the newest drawing over the picture (`Renderer::set_subtitle_overlay`,
binding 14 of the eye passes).

**OpenSubtitles.** The client lives in `fp-sources/src/opensubtitles`.
The app searches only when the search panel is opened or submitted, using
source-provided media identity and a bounded original-file hash where
available, and otherwise the file name, as Jellyfin's OpenSubtitles plugin
does. Every result page is fetched; results for another kind of video,
episode or IMDb ID are dropped, and the rest are ordered by file match,
downloads, rating and trusted uploader, also as the plugin does. Managed subtitle attachments are stored in the library and
resolved beneath `$XDG_DATA_HOME/frameplayerx/subtitles/`. The account
file is `$XDG_CONFIG_HOME/frameplayerx/opensubtitles-account.json` and has
owner-only permissions on Linux. Only the API client sends the account token
and consumer key. A separate HTTP client fetches the file links.

**The database.** SQLite, with the schema version in `PRAGMA user_version`
and forward-only migrations in `fp-library/src/schema.rs`. The file is
`library-<FORMAT>.sqlite3`, shared by every version with the same `FORMAT`
(8), whatever its schema. So a migration may only add: new tables, indexes,
and columns that are nullable or have a default (a test checks this). One
that has to change or remove something raises `FORMAT` to its own number.
That version then starts from a copy of the newest earlier file, and older
versions, finding a file in a newer format, open nothing, clean up nothing
and ask to be updated. Versions up to 0.25.0-beta.3 had a file for each
schema; only the newest of those is kept, and clean-ups spare the downloads
and subtitles it lists. The scanner marks files missing rather than
deleting them, so ratings, resume points and adjustments survive a card
being taken out.

**Settings and sources from another version.** A value in `settings.json`
that this version can't read goes back to its default on its own, not the
whole file with it. That value, and any setting this version doesn't know,
is written back on the next save unless the user has changed it since
(`fp_core::unread`). `sources.json` keeps entries and fields it doesn't
know the same way.

**One copy at a time.** Every install uses the same data folders, and
SteamVR closes the open copy as soon as another creates a session. So a copy
first takes the lock on `running.lock` (`running.rs`), before it touches
SteamVR. When another holds it, it asks that one through the same file and
quits; the open one stays and says in the headset that it is already open. A
copy that is closing is waited for, and one that hasn't answered or closed
after 10 seconds is taken to be frozen: the new one then starts.

**Blu-ray.** `fp-media/src/mvc` rewrites H.264 MVC's second view into
plain H.264 pictures any decoder takes, their picture order counts spread
out to make room for both views. A stream whose prediction goes by those
counts (temporal direct, implicit weights) and would come out differently
starts again from the last keyframe shown with them closer together. In MKV
the second view rides in the base view's packets. In transport streams
(`.ssif`, and `.m2ts` holding both views) it has a PID of its own,
0x1012, which FFmpeg's H.264 parser
holds back whole, so FFmpeg discards it and `second_view.rs` reads it from
the file, adding each access unit to the base view's packet of the same
decoding time. `fp-media/src/bluray` opens disc images: a read-only UDF
reader (`udf.rs`, 2.50 metadata partitions included), the playlists
(`mpls.rs`) and the main title, its longest playlist. `Input` plays its
clips one after another, their timestamps moved onto the title's clock;
3D titles read each clip's SSIF straight out of the image.

**MV-HEVC.** `fp-media/src/mv_hevc` does for MV-HEVC (streaming services'
3D films, iPhone and Vision Pro spatial video) what `mvc` does for 3D
Blu-ray: it rewrites the second view into the same plain HEVC stream, which
the Frame's decoder takes. Each picture of the second view keeps its view's
POC distances, 16384 past the base's, with its reference picture set
written out in every slice header and the base picture it predicts from as
a long-term reference. When that base picture is still a short-term
reference too, a skip-only copy of it (`copy.rs`, a tiny CABAC encoder) is
decoded first, not shown. The merged SPS asks for no reordering, which Iris
honours, so pictures come out in decoding order and pair up by access
unit; they wait their turn in display order. A stream the rewrite can't
take (temporal motion vector prediction from a copied picture, more than
two views, a POC reset) goes to FFmpeg's MV-HEVC decoder, which is given
the packets again from the keyframe before the oldest picture not yet
shown. Which view is which eye comes from the 3D reference displays SEI (an
iPhone's base view is its right eye). A 10-bit pair is one frame holding
both Q10C pictures (`frame::set_q10c_pair`), converted side by side. The
ITU conformance streams in `tests/data/mv-hevc` check the rewrite decodes
to exactly FFmpeg's pictures.

**Frame sequential 3D.** `fp-media/src/frame_seq.rs` wraps an ordinary
decoder and puts each left frame and the right frame after it side by side,
the same step 3D Blu-ray ends with. `StreamInfo` then reports what comes out:
twice the width and half the frame rate, and its format is
`StereoLayout::FrameSequential`, drawn as full side by side. A viewer who picks
another format, or frame sequential for an unlabelled file, reopens the video
with `PlayerConfig::frame_sequential` set. A frame's eye comes
from its timestamp, not a count, so a seek or a lost frame can't leave later
frames on the wrong eye. An odd gap in a file's timestamps would swap them,
which no file tried has.

**Interlaced video.** `info::interlaced` calls a stream coded as fields
when FFmpeg's field order says so or, for H.264, when a sequence parameter
set allows field pictures (`frame_mbs_only_flag` 0, `mvc::field_coded`):
FFmpeg reads an H.264 field order from the first picture alone, and none
from field pictures (PAFF camcorder clips). It gives VC-1 none at all, so
its sequence header's INTERLACE flag is read too. Interlaced H.264 never
goes to the hardware decoder: FFmpeg's V4L2 wrapper is refused every packet
of 1080i, and the native path gives up after seconds. `fp-media/src/deinterlace.rs`
runs a software decoder's frames through libavfilter's bwdif
(`mode=send_field`), the one filter the FFmpeg build enables: the frames
the decoder marks interlaced for a stream found by its headers
(`deint=interlaced`), every frame when the viewer turns it on (`deint=all`).
Each field comes out a picture, timed in a time base half the stream's, and
`StreamInfo` reports `deinterlaced` and twice the codec's frame rate.
`VideoFormat::interlaced` holds the viewer's choice from the Format tab's
**Interlaced** switch, reaching the player as `PlayerConfig::deinterlace`; a
change reopens the video, as frame sequential does.

**Telling 3D by the picture.** When only a video's shape says what it is,
`prober.rs` grabs a few of its frames just after it starts, once it has read
ahead, and `fp_core::halves` compares their two halves block by block: in
side by side and top and bottom 3D both show the same scene. It knows
YouTube's VR180 by the soft black frame round each eye. The answer is kept in
the database as detected by the picture, so the video opens right the next
time; the metadata worker asks the same of videos in a library.

**Reading ahead.** `fp-sources/src/cache.rs` serves a playing video's reads
from a small cache of blocks and fetches the next ones in the background. With
a source's Parallel downloads on, `spread.rs` spreads them over four
connections, as one fills only part of the headset's Wi-Fi. When a video's
sound is stored apart from its pictures, the read-ahead follows the pictures
and the last blocks read for the sound are kept. `Input::read_only` has FFmpeg
skip every track not playing: an MP4 can store each of dozens of subtitle
tracks gigabytes away, and a line in all of them is then a read at each.

**Keyboards and typing.** `evdev.rs` reads Bluetooth and USB keyboards, mice
and media remotes from `/dev/input`, with libxkbcommon for the layout set in
Desktop Mode, and `mouse.rs` and `km_bindings.rs` turn them into the pointer
and shortcuts. The on-screen keyboard (`ui/keyboard.rs`) takes its keys from
`ui/keyboard_layouts.rs`, which has one for every interface language; a test
fails when one is missing. Where a language composes its characters, the keys
of either kind of keyboard go through `app/typing.rs` to `ime.rs`, which runs
a private IBus, with a bus and settings of its own, around the input methods
SteamOS ships (`ibus-pinyin` for Pinyin and Zhuyin, `ibus-anthy` for
Japanese). The test that types with them is ignored unless asked for, as Anthy
remembers words in `~/.anthy`. On a system that has them, run it with
`cargo test -p frameplayerx ime:: -- --include-ignored`.

**Copying and pasting.** SteamOS runs two X displays, one for Steam and its
browser and one for the apps Steam starts, and each keeps a clipboard of its
own. `clipboard.rs` takes the newest copy of either, by the time its owner
gives, and offers what is copied in the app on both. It works on a thread of
its own, started by the first copy or paste, as another app may be slow to
answer. Tests keep to the app's own copies; the one that uses the displays is
ignored unless asked for, as it replaces what was copied:
`cargo test -p frameplayerx clipboard:: -- --include-ignored`. Under WSL that
is the Windows clipboard.

**Pictures.** A card shows `MediaRecord::picture`: the frame where a partly
watched video was left off, else its server's picture, else a thumbnail the
metadata worker made (`fp-library/src/worker.rs`; only for videos whose
server offers none). Each pass of the worker first deletes the files in its
folder no video points to (thumbnails of videos since removed, interrupted
writes), then makes the frames for videos left off since the last pass,
after playback, and deletes those of videos since watched; each new
position gets a new file name, so the UI never shows an old frame from its
texture cache. Settings › General › Thumbnails reaches a running worker
through `MetadataWorker::set_options` (`WorkerOptions::thumbnails`,
`resume_thumbnails`). Server pictures go through
`frameplayerx/src/image_cache.rs`: kept on disk up to Settings › General ›
Image cache, least recently used out first. One its server marks
`immutable` (Jellyfin's, whose address carries the image's tag) is never
checked again; any other is checked once a day with `If-None-Match` /
`If-Modified-Since`, shown from the cache meanwhile.

**Data on the headset.**

| Folder | What's in it |
|---|---|
| `~/frameplayerx` | The app: binary, launcher, `lib/` (FFmpeg with dav1d, libass, FriBidi), artwork, `VERSION` |
| `~/frameplayerx.old` | The previous version, kept for rollback |
| `~/.config/frameplayerx` | `settings.json`, `sources.json` (passwords, readable only by the user) and the optional `env` file |
| `~/.local/share/frameplayerx` | The database, `running.lock`, `frameplayerx.log` (and `.log.old`), `updates/` (downloaded updates, deleted once that version or a later one runs), and `Interactive/`, searched for scripts not next to their video |
| `~/.cache/frameplayerx` | `thumbnails/` (made thumbnails and the frames where videos were left off), `images/` (server pictures), and `feeds/`: each scene feed's last listing, shown at once the next time it's opened (readable only by the user: its URLs can carry the server's API key) |

## Running without a headset

### On this computer with Monado

`tools/local-xr.sh` runs FramePlayerX against [Monado](https://monado.freedesktop.org),
the open-source OpenXR runtime, so a change can be tried without building
and installing on the Frame. Monado shows both eyes in a desktop window and
fakes the headset and controllers from the keyboard and mouse. It works on
Ubuntu and Debian, and on Windows in Ubuntu under WSL2 (WSLg shows the
windows and plays the sound; Vulkan runs on llvmpipe there, so expect a low
frame rate).

```bash
tools/local-xr.sh setup                   # once: Monado, build tools, FFmpeg
tools/local-xr.sh run                     # Monado + FramePlayerX
tools/local-xr.sh run ~/Videos/clip.mp4   # ...opening a video
tools/local-xr.sh headless --exit-after 10 clip.mp4   # no window: smoke test
tools/local-xr.sh preview /tmp/shots      # every screen as PNGs (ui-preview.sh)
```

Click into Monado's debug window (*Monado!*) to drive it:

| Input | What it does |
|---|---|
| Keyboard and mouse | Move the headset |
| Left Ctrl / left Alt held | Move the left / right controller instead |
| WASD, Q/E | Move |
| Arrow keys, right-button drag | Turn |
| Left click | Trigger |
| Shift | Faster |

Its *Qwerty › Help* tab lists every key. The controllers present
themselves as Khronos simple controllers (select and menu), which
FramePlayerX binds.

- The window with the eyes opens at 1600×900; `LOCAL_XR_WINDOW=1280x720`
  picks another size, and it can be resized. Under WSL it's Monado's X11
  window, as the Wayland one stays black there.
- The eyes are 150% of the fake headset's 640×720.
  `XRT_COMPOSITOR_SCALE_PERCENTAGE=200 tools/local-xr.sh run` is sharper,
  `=60` smoother on a software renderer.
- Monado's log is in `/tmp/monado-service.log`; `-v` turns on
  FramePlayerX's debug log.

By hand, with Monado's simulated headset and no window:

```bash
XRT_COMPOSITOR_NULL=1 SIMULATED_ENABLE=1 monado-service &
XR_RUNTIME_JSON=/usr/share/openxr/1/openxr_monado.json \
  cargo run -p frameplayerx -- --exit-after 10 video.mp4
```

### The preview harness

`--preview` needs no OpenXR runtime at all: it renders offscreen with a
simulated head and right controller, driven by a script, and saves
screenshots. `tools/ui-preview.sh` uses it to render every screen; the
script commands are listed in `crates/frameplayerx/src/preview.rs`.

```bash
cat > /tmp/demo.fps <<'X'
wait 2
point main 0.24 0.04     # Watch history tab
click
shot history
open ~/Videos/clip_180_LR.mp4
wait-playing 20
shot playing
X
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
  cargo run -p frameplayerx -- --preview /tmp/shots --script /tmp/demo.fps
```

`environment classic` (or `luxe`, `den`, `park`) and `view cinema_row 4` show a
[cinema room](#cinema-rooms) from that row;
`tools/ui-preview.sh` ends with such shots. The beach, garden, lake, city and
aurora videos in its pictures are AI-generated test clips from
`crates/fp-media/tests/data`.

`tools/marketing-preview.sh OUT_DIR` renders pictures for the website and the
README the same way, from films and panoramas that may be shown freely. Its
header lists them with the credits a page showing them needs. The Alps ride is
not among them: the pictures with it were made apart, and the control bar over it
was recorded on the headset.

### Other modes

| Command | What it does |
|---|---|
| `frameplayerx --info FILE` | Prints what FramePlayerX detects about a video: format, streams, HDR |
| `frameplayerx --decode-bench FILE [--sw]` | Decodes without displaying and prints the decoder and frame rate |
| `frameplayerx --seek-test FILE\|URL` | Skips through a video headless, checking buffering and that hardware decoders are given back, and measures reads |

### Measuring stream reads

`--seek-test` reports what the demuxer read by each first picture and skip, and ends with medians. `--play SECONDS` plays first, reporting every 10 s. `--trace-reads` prints every read's offset and length, and each jump with how much was read in order before it. `--read-test SECONDS` plays nothing and just reads from the start as fast as the source delivers. `--read-ahead SECONDS` replaces the player's buffer of video read ahead.

```bash
frameplayerx --seek-test URL --rounds 1 --play 60 --seeks 8 --step 120   # playback and skips
frameplayerx --seek-test URL --rounds 5 --seeks 0 --play 0               # first picture
```

A skip slower than 2 s counts as a failure, so a slow route ends in `FAIL`; the numbers are still good. "Read speed while the buffer fills" counts only bursts of at least 16 MiB with no gap over 5 ms, so time the demuxer spends waiting with a full queue doesn't lower it, and reads served from the block cache don't raise it. A link's speed can swing 2x between runs, so compare builds in one session, on medians.

### Measuring GPU time

Every 10 s the log has a `frame GPU ms` line beside `frame CPU ms`: the GPU's time per frame (median, 95th percentile, longest) and the median of each part of a frame (`video`: an upload, a 10-bit conversion and HDR measuring; `eyes`: both eye passes; `panels`: painting the menus; `layers`: copying them into the compositor's layers), from timestamps the renderer writes between the parts. The compositor's own work isn't in it. The same work takes longer at a lower GPU clock, so the line ends with the clock. In `--preview`, the `gpu` script command prints the same line for the frames since the last one, and the run ends with one for the rest; `--size 2160` renders the eyes at the headset's size.

An `eye pictures` line follows: how many frames' eye pictures were drawn, with why (the first, a new video frame, changed, HDR, something in the eyes, comfort focus, the head moved or turned, the gaze moved, or half a second passed), and how many were shown again. Frames shown again count in `frame GPU ms` with no eye time, so with more than half of them shown again the `eyes` median reads 0.

While comfort focus draws, a `comfort focus` line follows: how many measurements it made a second, how many were read back and what share of them gave a distance, what is in focus now (its distance and the easing), in what share of frames the aim followed the eyes, and the eye passes' mean GPU time with a measurement and without, whose difference is what a measurement costs. A `--preview` run ends with the same line.

```bash
printf 'open clip_8k.mp4\nwait-playing 30\nwait 2\ngpu\nwait 10\ngpu\n' > /tmp/gpu.fps
frameplayerx --preview /tmp/shots --size 2160 --script /tmp/gpu.fps
```

To measure what a cinema room costs, play the same flat clip with
`environment dark` and then `environment classic` in one script, recording
`gpu` samples once each has settled, and compare the `eyes` medians on the
headset.

## On the headset

```bash
tools/build-frame.sh -p frameplayerx      # cross-compile for the Frame
tools/package.sh                          # release zip and manifests in dist/
frameplayerx-install --zip dist/frameplayerx-<version>-aarch64.zip
ssh frame tail -f .local/share/frameplayerx/frameplayerx.log
```

Builds target `aarch64-unknown-linux-gnu` with glibc 2.28, so they run on
any SteamOS image. `tools/package.sh` checks that the binary is ARM64,
needs nothing newer than glibc 2.28 and finds its libraries through
`$ORIGIN/lib`.

### OpenSubtitles key for local builds

Save the OpenSubtitles consumer key as plain text in `opensubtitles.key` at
the root of your checkout. Git ignores `*.key`. Both `tools/build-frame.sh`
and `tools/package.sh` pick it up automatically. A nonempty
`FP_OPENSUBTITLES_API_KEY` environment variable takes precedence.

For a desktop debug run from the same checkout, load the file before
calling Cargo.

```bash
export FP_OPENSUBTITLES_API_KEY="$(<opensubtitles.key)"
cargo run -p frameplayerx
```

### Cinema rooms

The rooms, Classic, Luxe, Den and Park, are in
`crates/fp-render/rooms/`, and `crates/fp-render/build.rs` embeds them in
the binary.
`tools/cinema/make_cinema.py` models them in Blender and bakes their
lighting into textures (`--preview` renders stills instead). The Luxe's
recliner is [Recliner Brown_Leather](https://sketchfab.com/3d-models/recliner-brown-leather-4e3e06cf74fe48c8b7472a3549f6b5d2)
by Puneet Sharma (CC-BY 4.0): download it as glTF from Sketchfab (it needs
an account), extract it into `target/cinema-models/recliner`, and pass its
`scene.gltf` with `--seat-model`.

```bash
blender -b --factory-startup --python tools/cinema/make_cinema.py -- \
  --room classic --out "$PWD/crates/fp-render/rooms/classic" --export
blender -b --factory-startup --python tools/cinema/make_cinema.py -- \
  --room luxe --seat-model "$PWD/target/cinema-models/recliner/scene.gltf" \
  --out "$PWD/crates/fp-render/rooms/luxe" --export
```

Before simplifying the recliner, the generator takes out its remote
control, the cable and all that is hidden inside, which hold 39% of the
model's triangles, so the cushions get them. `--seats-only` with `--export`
makes only the recliners again, in a few minutes, and leaves the rest of
the room as it is.

Each room folder holds `cinema.bin`, `cinema-hall.jpg`, `props.jpg`,
`detail.png` and `params.json`. `cinema.bin` is `FPXC` version 4: meshes
each drawn at a list of places, such as one seat at every seat, textured
from `cinema-hall.jpg` (the room) or `props.jpg` (the seats), with
`detail.png`'s tiling patterns (fabric, carpet, leather) laid over both,
finer than the baked textures can hold. `params.json` is in metres with
the origin at one seat's eyes looking along -Z:

```json
{
  "screen_width": 12.6,
  "screen_height": 6.63,
  "screen_center": [0.0, 0.15, -11.3],
  "max_curvature": 0.0403,
  "seats": [[0.0, -1.55, -4.6], [0.0, 0.0, 0.0], [0.0, 3.05, 8.05]]
}
```

`seats` are the eyes of each row's middle seat, on the screen's centre
line, front row first: the Row setting counts them. `max_curvature` is the
screen's deepest curve, 1 over its radius in metres, where Curvature is 1:
the generator stops the masking's edges 10 cm short of the stage's front.
The screen and its masking are cut into strips and marked to bend, and
the player bends them and the picture round the same circle. `screens`, if
there, lists the sizes the screen comes in, smallest first: each one's
`width`, `height`, `center` and `mesh`, the mesh of `cinema.bin` that is its
panel, drawn only while that size is chosen. The den has Small, Medium and
Large, and the screen above is Medium. `distances`, if there, is how near
the screen (`nearest`) and how far from it (`farthest`) you may sit in a
room without rows, metres; its one seat is where you start, and the meshes
in `yours` go with you from there. The park has them: your blanket, and the
grass round it. A vertex's last byte is how much of its light goes out
altogether with the house lights: a lantern's in the park, and in the den the
ceiling lights', the TV unit's own lamps' and part of what else shows beside
the picture. `dimmed`
is how much of the room's light stays with the house lights down, 0.042
unless given. `near` is how near your eyes the room is cut off, 0.05 m unless
given: 0.2 in the den and the park lets the player tell apart in depth things
45 m away, or a clock's face from its back.
`sky`, if there, is the mesh of a room under the open sky: the player draws
it last and works its colour out, with the aurora's stars
(`shaders/stars.wgsl`), its texture `sky.png` saying where trees hide it
(red) and where a light shines among them (green).

`tools/cinema/make_den.py` builds the den from free parts;
the room, its joinery, lamps and screen are made there. Download into
`target/cinema-models`:

- `polyhaven/<asset>/`: each [Poly Haven](https://polyhaven.com/) (CC0) model
  the script imports, as glTF with 2k textures, from
  `https://api.polyhaven.com/files/<asset>` (no account needed)
- `ambientcg/<material>/`: [ambientCG](https://ambientcg.com/) (CC0)
  `WoodFloor015`, `Plaster001`, `Carpet016`, `Marble012` and `Wood095`, the
  2K-JPG zips unpacked
- `couch/`: [Couch Sofa](https://sketchfab.com/3d-models/couch-sofa-4c21287f43c24e91a79f983dab90f771)
  by Pixion (CC-BY 4.0) as glTF from Sketchfab, which needs an account
- `coat/`: [Wool Coat](https://sketchfab.com/3d-models/wool-coat-216b5f7332b5475099c930c29acf9f37)
  by 3DECraft and `hat-scarf/`: [Hanger with hat and scarf](https://sketchfab.com/3d-models/hanger-with-hat-and-scarf-fed658f0bdca4f6c9aca90d42522fa11)
  by Farkhad (both CC-BY 4.0), as glTF from Sketchfab
- `art/stieglitz_flatiron.jpg` and `art/stieglitz_fifth_avenue.jpg`: the
  Art Institute of Chicago's (CC0) images of artworks 66315 and 66718, from
  `https://www.artic.edu/iiif/2/<image_id>/full/843,/0/default.jpg` with an
  `AIC-User-Agent` header (without one the site asks for a browser check)
- `art/kiara_1_dawn.jpg`: Poly Haven's tonemapped JPG of the kiara_1_dawn
  panorama, which the print is cut from
- `art/Empire_State_Building_at_night.jpg`: Carol M. Highsmith's photograph
  ([Commons](https://commons.wikimedia.org/wiki/File:Empire_State_Building_at_night.jpg),
  public domain), the city through the window

```bash
blender -b --factory-startup --python tools/cinema/make_den.py -- \
  --models "$PWD/target/cinema-models" \
  --out "$PWD/crates/fp-render/rooms/den" --export
```

The sofa, nearest the eyes, has a texture of its own, `near.jpg`, between
`props.jpg` and `detail.png`. `--preview` renders views from the sofa
instead, and `--check DIR` with
`--export` renders them again from the baked textures alone, as the
player draws the room. The furniture keeps each model's own unwrap in its
own square of `props.jpg`; the city lies along the top fifth of
`cinema-hall.jpg`.

`tools/cinema/make_park.py` builds the park in the same way, from more
Poly Haven models in `polyhaven/`, `ambientcg/Grass004/`,
`art/moonlit_golf.jpg`, the tonemapped JPG of Poly Haven's moonlit_golf
panorama, and `fonts/Limelight-Regular.ttf` and `fonts/AmaticSC-Bold.ttf`
from [Google Fonts](https://fonts.google.com/) (OFL), which the food van is
lettered in:

```bash
blender -b --factory-startup --python tools/cinema/make_park.py -- \
  --models "$PWD/target/cinema-models" \
  --out "$PWD/crates/fp-render/rooms/park" --export
```

Its grass is a picture of real blades seen from the blanket, laid back on
flat ground (`cinema-hall.jpg`): the player draws one sample a pixel, and
blades thinner than that would sparkle as the head moves. It is right from
your eyes only, so it moves with you. The food van's shelves, menu, wheels
and signs are painted onto a few flat sheets for the same reason.

### Environment variables

Steam can't pass environment variables to an app, so the launcher reads
`KEY=value` lines from `~/.config/frameplayerx/env` before starting.

| Variable | Default | What it does |
|---|---|---|
| `FRAMEPLAYERX_DEBUG_INPUT` | | `1` logs each controller's input when it changes |
| `FRAMEPLAYERX_V4L2` | | `0` turns off the native V4L2 decoder |
| `FRAMEPLAYERX_V4L2_DEVICE` | | The V4L2 device to decode with, instead of the one found |
| `FRAMEPLAYERX_ZERO_COPY` | | `0` copies hardware-decoded frames out of the decoder's buffers instead of reading them there, as before; for comparing the two |
| `FRAMEPLAYERX_TP10_EYES` | | `0` converts 10-bit frames read in place into P010 planes instead of sampling them in the eye passes, as before; for comparing the two |

### Steam Frame notes

What the code relies on about the platform:

- SteamVR runs **on the headset** and is the OpenXR runtime. FramePlayerX
  finds the active runtime's manifest and talks to it directly, so there's
  no Khronos loader to ship.
- Native ARM64 apps run **outside the Steam Linux Runtime** container, so
  the release carries FFmpeg, dav1d and libass in `lib/` and asks nothing newer
  than glibc 2.28 of the system.
- The Frame controllers have their own interaction profile,
  `/interaction_profiles/valve/frame_controller_valve`, from the
  `XR_VALVE_frame_controller_interaction` extension. Without it SteamVR
  presents them as Touch controllers.
- SteamVR runs each app at its per-app refresh rate:
  `XR_FB_display_refresh_rate` offers only the current rate and refuses
  requests. Setting the app's `preferredRefreshRate` with `vrcmd` changes
  the rate at once, which is how Settings › General › Display sets it. The
  eye picture size is the app's own: it makes its swapchains at the
  chosen resolution (SteamVR allows up to 8192 per eye); the per-app
  resolution only changes what SteamVR recommends.
- Turnip applies a fragment density map once per rendering bin, about 576
  pixels wide for one 8-bit target, so foveation uses a fragment shading
  rate attachment instead: 8×8-pixel texels, `R8_UINT` in optimal tiling
  only, padded to 64 texels (one 270 texels wide was misread near its
  right edge). The gaze comes from `XR_EXT_eye_gaze_interaction`.
- The hardware decoder is a V4L2 stateful decoder for 4:2:0 H.264 (8-bit),
  HEVC (8- and 10-bit), and AV1 (8- and 10-bit on SteamOS 0.5.10 and later,
  where the device lists `AV01`). One session takes at most 8192×4320. Every
  session open on the driver lowers that, idle ones and encoders too, so
  Steam's recording and browser can leave it busy. `/proc` shows who holds
  it. It writes 10-bit pictures correctly only as Q10C: asked for NV12, it
  clamps the samples to 8 bits. Since SteamOS 0.5.10 every buffer the
  driver allocates sits in one address space of about 2.9 GB, shared by all
  sessions, in a slot of its size rounded up to a power of two: an
  8192×4096 10-bit picture (64.8 MiB) takes 128 MiB, and at a DPB of 6 the
  HEVC motion-vector working buffer (256 MiB + 512 B) takes 512 MiB.
  `fp-media`'s V4L2 decoder declares a smaller size for the start of such a
  stream (including 8K AV1, whose `BUF_PARTIAL` working buffer is sized as
  Q10C), lowers an over-declared 10-bit HEVC level-6.1 DPB of 6 to 5, and
  adds 10-bit picture buffers after CAPTURE `STREAMON`.
- Turnip has no TP10 images, though the GPU reads TP10. A TP10 texture
  reads wrongly past 2^24 samples, so 10-bit planes are read in bands.
- SteamOS only mounts ext4 microSD cards itself, and no USB drives;
  FramePlayerX mounts exFAT, FAT32 and NTFS itself under
  `/run/media/steamos/<name>`.
- Apps installed in Developer Mode appear in the Steam library as non-Steam
  games; `frameplayerx-install` writes that entry to `shortcuts.vdf`.

### The platform probe

`frame-probe` answers what a Frame offers a native app in one run: the
OpenXR runtime and its extensions, refresh rates, render size, swapchain
formats, controller profiles, V4L2 decoders, Vulkan Video and DMA-BUF
import. `tools/frame-probe.sh --build` builds it, runs it on a paired
headset and copies the text and JSON reports into `probe-reports/`.

## Releasing

1. Once: run `fp-release keygen`, paste the printed public key into
   `crates/fp-updater/src/lib.rs` (`RELEASE_PUBLIC_KEY`), and store the
   whole `.key` file as the `FP_RELEASE_KEY` repository secret. Keep the key
   offline otherwise.
2. Once: register a FramePlayerX consumer key on OpenSubtitles with
   anonymous downloads allowed, and store it as the
   `FP_OPENSUBTITLES_API_KEY` repository secret (or a variable of that
   name, which the secret overrides). Packaging embeds it in the app;
   without it, **Find subtitles** says OpenSubtitles is unavailable.
3. Once: make a webhook for the Discord announcements channel (the
   channel's settings › Integrations › Webhooks) and store its URL as the
   `DISCORD_WEBHOOK_URL` repository secret. Each stable and beta release
   is then posted there with its notes once it's published; an alpha
   isn't. Without the secret, nothing is posted.
4. Stable: push (or merge) to `main`. Beta: run the `ci` workflow on the
   `beta` branch from the Actions tab (Run workflow). CI calculates the
   version, stamps it into `crates/frameplayerx/Cargo.toml`, builds,
   packages, signs `manifest.json` and publishes the GitHub release with
   the zip, `manifest.json(.sig)`, `frameplayerx.json`, `frameplayerx-install`
   for each PC, and the Desktop Mode installer and its install and uninstall launchers.

   - `main` gets the next stable `X.Y.Z` from the conventional commits
     since the last stable tag (`git cliff --bumped-version`): a breaking
     change (`feat!:`, `BREAKING CHANGE:`) bumps X, a `feat` bumps Y,
     anything else bumps Z. Beta tags don't count. With no stable tag yet
     it's `initial_tag` in `cliff.toml`.
   - A push to `main` only releases if something that ships changed since
     the last stable tag. Markdown, `docs/` and `site/` alone run nothing, on
     pull requests too. `.github/`, `cliff.toml` and git's own files also
     build, but don't release. A tag or a run from the Actions tab always
     goes all the way.
   - Other branches get that version as `X.Y.Z-beta.N` (N one above the
     highest existing beta of it, and always above the latest stable),
     published as a GitHub pre-release. FramePlayerX offers it on the Beta
     update channel only.
   - Alpha: tick **Alpha** when running the workflow (any branch, `main`
     too) to get `X.Y.Z-alpha.N`, N being the run number, left as a draft
     pre-release. Only people with push access see a draft, and the app
     and `frameplayerx-install` never offer one, so install its zip by hand
     to test it, then run the workflow again without Alpha to release a
     beta (or merge for a stable release). Delete the draft once done; a
     draft has no tag until it is published.
   - Pushing a `vX.Y.Z` or `vX.Y.Z-anything` tag releases exactly that
     version (a pre-release if it has a `-`).

   The release starts as a draft: it is published, and becomes the latest
   unless it's a beta, only once every file is in and downloads back
   identical to the one built (an alpha stays a draft). A run that fails
   leaves a draft nobody sees, which the next run of that version replaces.

   `frameplayerx-install` is built and tested on Linux, Windows and macOS
   only when something it's built from changes: its crate, `fp-updater`,
   `Cargo.lock`, `Cargo.toml`, `rust-toolchain.toml` or `ci.yml`. Otherwise
   CI takes all three from its cache, as it does the FFmpeg builds, so a
   release doesn't wait for one of GitHub's few macOS runners. Of pull
   requests only `beta`'s into `main` builds them, as it stays open a while
   before a release; for the others the workspace tests cover the installer
   on Linux, and the next push to `main` or release run builds it for every
   PC.

CI runs only GitHub's own Actions. Dependabot opens one pull request a
month with the crates' compatible updates (`Cargo.lock` only, within what
`Cargo.toml` allows), Rust (`rust-toolchain.toml`), the tools
(`tools/requirements.txt`) and the Actions. CI tests it like any pull
request; when a new Rust's clippy finds something, fix it on that branch.
Merging it releases, as any merge to `main` does. A breaking crate upgrade
(a new egui, say) needs code changes, so it's made by hand.

The app and `frameplayerx-install` find releases in GitHub's release list:
the highest version on the Stable channel without a `-` part, on Beta any
version (`releases/latest` never offers a pre-release). They read the
[website's](#project-website) copy of it first, `/updates/releases`, and
GitHub's own only when that fails: GitHub answers 60 requests an hour
without a token from one network, which a household or a shared address
can use up. When it refuses, Settings › Updates says when it takes
requests again; Stable still falls back to `releases/latest`. In-app updates
and `frameplayerx-install` without `--zip` only install releases whose
manifest is signed with the release key.

### What's New

The first start after an upgrade lists what changed since the version run
before, in plain words. Each `feat`, `fix` and `perf` commit adds a file to
`crates/frameplayerx/whats-new/`, named for the change:

```json
{
  "kind": "feat",
  "en": "Download videos from your media servers and network shares to the headset or its microSD card, and watch them without a connection. You'll find them under Downloads in Sources.",
  "de": "…", "es": "…", "fr": "…", "pl": "…", "ja": "…", "zh-CN": "…", "zh-TW": "…"
}
```

- `kind` is `feat`, `fix` or `perf`: Features, Fixes or Performance on
  the page.
- Write for someone who isn't technical: what they can do now, or what
  stopped going wrong, and where it is in the menus. No codecs, caches or
  other internals; the commit subject keeps the detail for the release
  notes.
- Every language is filled in, machine-translated in the same commit:
  these files aren't on Codeberg Translate.
  `cargo test -p frameplayerx whats_new` checks each one has them all.
- A later commit on the same branch that changes the feature edits its
  file. Rewording a file that has shipped doesn't show it again; only a
  new file does.

Packaging runs `tools/whats-new.sh`, which hands the build
(`FP_WHATS_NEW`) the version that first shipped each file: the earliest
release tag holding the commit that added it, else the version being
built. An upgrade then lists only what the version before it lacked,
betas included. It needs the whole history, which CI's package job fetches.
A build without it, as local builds are, shows no What's New;
`whats-new [FROM]` in a preview script shows every file.

### Install buttons

The README's install buttons are images in `assets/`, because GitHub strips
the inline styles and SVG of the HTML button Frame Control publishes. They
all point at the latest release, so they need no change per release:

| Button | Opens |
|---|---|
| Desktop Mode / Uninstall | The release's `Install-FramePlayerX.desktop` / `Uninstall-FramePlayerX.desktop` |
| Frame Control | [frameplayerx.org.uk/frame-control](https://frameplayerx.org.uk/frame-control), which opens `frame-control://install?manifest=` with the release's `frameplayerx.json`. GitHub doesn't keep links to app schemes like `frame-control://` in Markdown, so a web page has to. The website's own pages, the guide included, link to `frame-control://` directly |

### Project website

The same Cloudflare Worker serves `site/` at `https://frameplayerx.org.uk`,
handles `POST /report`, answers `GET /updates/releases` (update checks' copy
of GitHub's release list for `RELEASES_REPO`), and answers
`GET /updates/downloads-badge` (the total downloads of
`frameplayerx-<version>-aarch64.zip` across all releases, for the README's
badge). It keeps the release list for 5 minutes and refreshes the download
total in the background after 30 minutes (keeping the last total for up to a
week so the badge never waits on GitHub or shows an error) in each of
Cloudflare's data centres. Cloudflare's addresses are shared, so it asks with
`RELEASES_TOKEN`, falling back to `GITHUB_TOKEN` (any fine-grained GitHub
token can read public repositories at 5,000 requests an hour): to use a
separate token, make a fine-grained GitHub token with **Public
repositories (read-only)** access and no permissions, and from the
repository root run
`npx --yes wrangler@4.161.0 secret put RELEASES_TOKEN --config tools/crash-relay/wrangler.toml`.
Without it the copy works until GitHub's limit for those addresses is
spent; when GitHub refuses, it answers 502 and players ask GitHub
themselves. It also keeps the original `workers.dev` URL active for copies
of FramePlayerX that already use it.

The site's user guide (`/guide`) is made from `docs/USER-GUIDE.md` when
the site is built, one page per `## ` section, so edit the Markdown, not the
pages. Links to the guide's anchors keep working, and links to other files
in the repository go to GitHub.

From the repository root, with Node.js 24:

```sh
npm ci --prefix tools/crash-relay --ignore-scripts   # once: the Markdown renderer
node tools/crash-relay/build-site.mjs
npx --yes wrangler@4.161.0 dev --config tools/crash-relay/wrangler.toml
```

Run the build script again after editing `site/`, the user guide or the
logo. It copies the public files, the logo, the app's Inter font and
`tools/frame-desktop-install/install.sh` (`/install.sh`) into
`dist/website/`, renders the guide and writes `sitemap.xml` with every page
but `404.html` (what Cloudflare serves for an unknown address) and
`frame-control.html`. The pages in `site/` repeat the same header and footer,
so change them in every page; the guide's pages take theirs from
`site/index.html`. For production, sign in with
`npx --yes wrangler@4.161.0 login` and replace `dev` with `deploy` in the
command above. The custom domain must be an active Cloudflare zone in the
Worker's account.

`.github/workflows/cloudflare.yml` can deploy relevant changes on `main`.
Add the repository Actions variable `CLOUDFLARE_ACCOUNT_ID` and the
`CLOUDFLARE_API_TOKEN` Actions secret. The deploy token needs permission to
edit Workers in the account and read the zone and manage Worker routes for
`frameplayerx.org.uk`. The crash relay's `GITHUB_TOKEN` and
`RELEASES_TOKEN` stay in Cloudflare.

### Crash reports

The log records panics and fatal signals. When the previous run's log
(`frameplayerx.log.old`) ends in one, the next start shows a page saying
what a crash report contains and where it goes, with the report itself on
request; only **Send report** sends it. The report holds the app and
system versions, what happened, and that run's log (its first 8 KB and
last 40 KB) with every video title and location in the library, everything
in `sources.json` (libraries included), haptic devices, URLs, IP addresses,
email addresses, paths under home and media folders, and media file names
replaced by placeholders such as `<video 1>` (`crates/frameplayerx/src/crash.rs`).

**Send diagnostics** in Settings › About sends the same kind of report
about any problem, once the user has written what went wrong: what they
wrote, the versions, the About table, the open video's stream and decoder
counters, the source kinds, `settings.json`, this run's log (first 6 KB,
last 30 KB) and the last 10 KB of the run before, all through the same
placeholders. The relay answers with the issue's number, which the app
shows as the reference (`D-142`) for the user to give in their bug report.
The preview's `diagnostics [shown] WORDS` opens the page with WORDS
written; `shown` also saves the report as `diagnostics.txt`.

It goes to `tools/crash-relay/`, a Cloudflare Worker that files it as an
issue in a private repository, so the GitHub token never ships in the app.
A report says its `kind`, `crash` (also when it has none, as from copies
released before diagnostics) or `diagnostics`, which the issue's title
names. Without a relay (`REPORT_URL` is `None`), the app never asks and
About has no Send diagnostics. Deploy a changed relay before the app that
needs it ships. To set one up, once:

1. Create a private repository for the reports (`REPO` in
   `tools/crash-relay/wrangler.toml`, `frameplayerx-crashes` by default).
2. Create a fine-grained GitHub token with access to that repository only
   and the **Issues: Read and write** permission.
3. Deploy the [website Worker](#project-website). From the repository root,
   run `npx --yes wrangler@4.161.0 secret put GITHUB_TOKEN --config tools/crash-relay/wrangler.toml`
   and paste the GitHub token at the prompt. Leave the Worker's logs off: the
   relay only uses the sender's address to rate-limit them (5 a minute).
4. When setting up a different relay, point `REPORT_URL` in
   `crates/frameplayerx/src/crash.rs` to its deployed URL plus `/report`.

Check routing without filing an issue with `curl -X POST <url>/report -d '{}'`
(expected `400`). To check issue creation deliberately, use
`curl -X POST <url>/report -d '{"app":"frameplayerx","version":"test","summary":"test","text":"test"}'`:
`201`, a new issue and its number. The preview's `crash-report` command
shows the page with a report made from its own log.

## Artwork

`assets/logo.svg` is the logo. `python3 tools/make-artwork.py` renders the
Steam library artwork in `assets/steam/` from it (needs Pillow and
`rsvg-convert`); re-run it after changing the logo.
