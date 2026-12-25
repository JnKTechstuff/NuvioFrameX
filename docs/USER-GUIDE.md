# FramePlayerX user guide

FramePlayerX plays flat, 180°, 360°, fisheye and YouTube-style (EAC) videos,
2D or 3D, on the Steam Frame, from the headset, a microSD card, a USB drive
or your network.

- [Install](#install), [updating](#updating) and [uninstall](#uninstall)
- [Sources](#sources): the headset, its cards and drives, shares and
  servers on your network, and media servers
- [Browsing and history](#browsing-and-history), and
  [Up next and playlists](#up-next-and-playlists)
- [Video formats](#video-formats), [fisheye lenses](#fisheye-lenses),
  [adjusting a video](#adjusting-a-video) and the [cinema](#cinema)
- [Subtitles](#subtitles)
- [Hardware decoding](#hardware-decoding) and
  [server transcoding](#server-transcoding)
- [Display](#display): refresh rate, resolution, foveated rendering and
  anti-shimmer
- [Controls](#controls), [moving the screen and panels](#moving-the-screen-and-panels),
  [keyboards and mice](#bluetooth-and-usb-devices), [typing](#typing) and
  [watching lying down](#watching-lying-down)
- [Passthrough videos](#passthrough-videos)
- [Haptics](#haptics)
- [Remote control](#remote-control)
- [Language](#language)
- [Troubleshooting](#troubleshooting)

## Install

**On the headset, in Desktop Mode (no PC).** Open this page in the
headset's browser and press the button to download the installer:

<a href="https://github.com/remotesojourner/frameplayerx/releases/latest/download/Install-FramePlayerX.desktop"><img src="../assets/install-button.svg" alt="Install in Desktop Mode" width="240" /></a>

Open `Install-FramePlayerX.desktop` from your Downloads folder and confirm
when Desktop Mode asks whether to trust it. A terminal window opens and:

- downloads the latest stable release and checks it against the checksum
  GitHub recorded for it;
- removes other copies of FramePlayerX and their library entries (your
  settings and watch history stay);
- installs it into `~/frameplayerx` and adds **FramePlayerX** to the Steam
  library with its artwork.

If Steam can't be updated while it's running, the installer asks to close
it; the app then appears when you return to Gaming Mode, which it offers to
do. Run the same file again to reinstall.

To do the same without downloading a file, open Konsole, paste this
(right-click › Paste) and press Enter:

```
curl -fsSL https://frameplayerx.org.uk/install.sh | bash
```

To install the newest release, betas included:

```
curl -fsSL https://frameplayerx.org.uk/install.sh | bash -s -- --beta
```

The other two ways need **Developer Mode** on, and the headset paired once
with your PC by `frameplayerx-install pair` (below), Frame Control or
Valve's SteamOS Devkit Client.

**With Frame Control, from a PC.** With Frame Control running on your PC
and the headset paired, press the button in your PC's browser:

<a href="https://frameplayerx.org.uk/frame-control"><img src="../assets/frame-control-button.svg" alt="Install with Frame Control" width="240" /></a>

If the Frame Control button doesn't open Frame Control, paste this link into
the browser's address bar instead:

```
frame-control://install?manifest=https%3A%2F%2Fgithub.com%2Fremotesojourner%2Fframeplayerx%2Freleases%2Flatest%2Fdownload%2Fframeplayerx.json
```

Frame Control reads the release's manifest (`frameplayerx.json`), downloads
the latest release and checks its SHA-256. It adds FramePlayerX to the Steam
library as a sideloaded title, in `~/devkit-game/FramePlayerX`, and lists it
under its **Sideloaded titles**.

**From a PC with the installer.** Download `frameplayerx-install` for your
PC from the release page and run it:

```
frameplayerx-install pair 192.168.0.68       # once: the headset's IP address
frameplayerx-install                         # latest release
frameplayerx-install --channel beta          # newest release, betas too
frameplayerx-install --zip frameplayerx-0.1.0-aarch64.zip
frameplayerx-install status | uninstall
```

To pair, open Steam Settings › Developer › Pair new host on the headset
and keep that screen showing while `pair` runs. It creates an RSA key
(`~/.ssh/id_rsa_frame_devkit`; the headset does not accept ed25519 keys),
registers it with the headset and adds a `Host frame` entry to
`~/.ssh/config`. If you skip this step, `frameplayerx-install` offers to
pair when it cannot log in.

It reuses the `frame` SSH alias created when pairing, installs into
`~/frameplayerx` (keeping the previous version as `~/frameplayerx.old`) and
adds **FramePlayerX** to the Steam library with artwork. Add
`--restart-steam` to make it show up right away.

**By hand.** Copy the zip to the headset, unzip it into your home folder
and add `~/frameplayerx/frameplayerx.sh` to Steam as a non-Steam game.

## Updating

FramePlayerX checks for a new version each time it starts, but doesn't
install it by itself. To update, open **Settings › Updates**: when a new
version is out it's listed there with what changed. Press **Download and
install**, then **Restart now**. **Check now** looks again without
restarting. The first start of the new version shows **What's new**: the
features, fixes and speed-ups since the version you used before, so on
Beta each test version shows only its own.

The **Stable** channel gets finished releases only; **Beta** also gets
test versions before they are released. Switch off **Check for updates at
start** to only check when you press **Check now**. Installing again with
any of the ways above also updates it.

**More than one copy.** Every copy on the headset, say one from Frame
Control and one from the website, uses the same sources, settings, watch
history and downloads. Starting an older one by mistake loses nothing. If
it can't open a library that a newer version saved, it says so and offers
the update. Only one copy runs at a time: start a second and the one already
open stays, with a message that says so. Close it first to use the other.
Versions before 0.25 don't do any of this.

## Uninstall

Uninstalling removes the app, its entry in the Steam library and its
library artwork. You choose whether your settings, source passwords, watch
history and thumbnails go too; kept, a later install picks up where you
left off. Your videos are never touched.

**On the headset, in Desktop Mode (no PC).** Open this page in the
headset's browser and press the button to download the uninstaller:

<a href="https://github.com/remotesojourner/frameplayerx/releases/latest/download/Uninstall-FramePlayerX.desktop"><img src="../assets/uninstall-button.svg" alt="Uninstall in Desktop Mode" width="240" /></a>

Open `Uninstall-FramePlayerX.desktop` from your Downloads folder and
confirm when Desktop Mode asks whether to trust it. A terminal window
opens, asks you to confirm, removes FramePlayerX, then asks whether to
delete your settings and watch history too. If it closes Steam, the entry
is gone when you return to Gaming Mode, which it offers to do.

Or paste this into Konsole. With `--remove --purge` it deletes your settings
and watch history without asking:

```
curl -fsSL https://frameplayerx.org.uk/install.sh | bash -s -- --remove
```

**From a PC.** With the headset still paired (Developer Mode on):

```
frameplayerx-install uninstall                  # keeps your settings and watch history
frameplayerx-install uninstall --purge          # deletes them too
```

Add `--restart-steam` so the library updates right away.

**Installed with Frame Control.** It lives in `~/devkit-game/FramePlayerX`,
which the ways above don't delete. Remove it in Frame Control, under
**Sideloaded titles**: that deletes its folder and its library entry.

**By hand.** Delete the `frameplayerx` and `frameplayerx.old` folders in
your home folder, and remove FramePlayerX from the Steam library.

**Deleting your settings and watch history later.** If you kept them, or
removed the app by hand, they stay behind. To delete them, run this in
Konsole on the headset:

```
rm -rf ~/.config/frameplayerx ~/.local/share/frameplayerx ~/.cache/frameplayerx
```

| Folder | What's in it |
|---|---|
| `~/.config/frameplayerx` | Settings, your sources and their passwords |
| `~/.local/share/frameplayerx` | The watch history, ratings, adjustments, the log, and the `Interactive` folder, including any haptic scripts you put there |
| `~/.cache/frameplayerx` | Thumbnails, and pictures from your servers |

If you paired a PC with `frameplayerx-install pair` and nothing else uses
that pairing, you can also delete `~/.ssh/id_rsa_frame_devkit` and
`~/.ssh/id_rsa_frame_devkit.pub` on the PC, and the `Host frame` entry in
`~/.ssh/config`.

## Sources

A source is where videos come from: a folder on the headset, a share or
server on your network, or a media server. Add one under **Sources › Add
source**, then open it from Home. Each kind below is described the same
way: how to add it, what browsing it offers, and where it keeps your watch
state (resume points, watched marks and favorites; ratings stay on the
headset, except on a [HereSphere API](#deovr-feeds-and-heresphere-apis) that
takes them).

| Source | Videos from | Watch state |
|---|---|---|
| [On this device](#on-this-device) | Any folder on the headset, a microSD card or a USB drive | On the headset |
| [Libraries](#libraries) | A folder on the headset, a card or a drive, with thumbnails, filters and sorting | On the headset |
| [SMB shares](#smb-shares) | Windows shares, Samba and most NAS | On the headset |
| [NFS shares](#nfs-shares) | NFS exports on Linux servers and NAS | On the headset |
| [SFTP servers](#sftp-servers) | Any computer you can sign in to with SSH | On the headset |
| [WebDAV servers](#webdav-servers) | Nextcloud, NAS and other WebDAV servers | On the headset |
| [Web folders](#web-folders) | A web server's folder listing | On the headset |
| [DLNA servers](#dlna-servers) | Serviio, and Plex, Jellyfin or Emby with DLNA on | On the headset |
| [Jellyfin and Emby](#jellyfin-and-emby) | Jellyfin and Emby media servers | On the server |
| [Plex](#plex) | Plex Media Server | On the server |
| [DeoVR feeds and HereSphere APIs](#deovr-feeds-and-heresphere-apis) | Any server with a DeoVR feed or HereSphere API | HereSphere: on the server; DeoVR: on the headset |

Any source you add can be renamed, given a new address, locked with a PIN
or removed: see [Editing and locking a source](#editing-and-locking-a-source).

### On this device

Your home folder on the headset and each inserted microSD card or USB
drive, as folders.

- **Add it:** nothing to add: **On this device** is the first source on
  Home.
- **Browsing:** folders and files: search the folder you are in, order by
  name, date or size, see on each video's picture how far it was watched (a
  check once it was), and **Queue all** (see
  [Up next and playlists](#up-next-and-playlists)).
- **Watch state:** on the headset.

FramePlayerX notices when a card or drive is inserted (a "Found drive"
message appears), and it shows up here. To have its videos with
thumbnails, filters and sorting, make a [library](#libraries) of it, or of
a folder on it.

**Copying videos from a Windows PC or Mac:** format the card as **exFAT**
on the computer (Windows: right-click the card › Format › exFAT), copy the
videos onto it and put it in the Frame. exFAT has no 4 GB file limit, so
8K files are fine; FAT32 cannot hold files over 4 GB.

- The Frame's SteamOS only mounts ext4 cards itself (the kind Steam
  formats for games) and no USB drives. FramePlayerX mounts exFAT, FAT32
  and NTFS cards, and USB drives, itself while it is running, under
  `/run/media/steamos/<name>`.
- Steam may say the card needs formatting. **Don't format it from Steam**:
  that erases the card and makes it ext4, which Windows and macOS can't
  read. FramePlayerX still finds the videos.
- An ext4 card formatted by Steam works too (shared with games: Steam game
  folders, `steamapps`, are skipped), but only the Frame can read it.
- Large high-bitrate 8K files play best from a fast card (A2/V30 or better).

### Libraries

A folder of videos, on the headset or on a microSD card or USB drive, with
a place of its own on Home.

- **Add it:** Sources › Add source › **Library**, picking the folder or one
  of the folders offered (your Videos, Downloads and Movies folders, and
  each inserted card). Make one for each kind of video, say Movies in
  `~/Videos/Movies` and Gaming clips on the card, and each keeps its own
  videos. Libraries can't overlap: a folder inside a library, or holding
  one, can't be another.
- **Browsing:** **Videos** has every video in its folder, with thumbnails,
  search, format filters and sorting (newest, title, length, rating,
  shuffle); **Folders** has its folder as folders.
- **Watch state:** on the headset.

FramePlayerX looks for new, moved and removed videos in a library when you add
it, when FramePlayerX starts, when its card is inserted, each time you open
it, and when you press **Scan now** on its page. Its thumbnails are made in
the background, on one core at low priority, from the video's keyframes,
and wait while a video plays. Editing a library (the pencil next to it
under **Sources**) renames it or moves it to another folder, and offers
**Rebuild thumbnails** and **Retry** (videos that couldn't be read).

A library on a card knows the card by its own ID, not by its name or where
it is mounted. Two cards with the same name and the same folders are two
different cards: each video keeps its own thumbnail, rating and resume
point, and a library made on one card shows **Not inserted** while the
other is in. When a card is taken out, its library's videos stay listed
with your ratings, resume points and adjustments, and play again once it
is back. Reformatting a card gives it a new ID: edit the library and pick
its folder again.

### SMB shares

Windows shares, Samba and most NAS.

- **Add it:** Sources › Add source › **SMB**. The address is a whole server
  (`smb://nas/`, which lists the shares your login, or a guest without
  one, may open) or one share or folder in it (`smb://nas/videos`). Fill in
  **User name** and **Password** if the share asks for them.
- **Browsing:** folders and files, as [on this device](#on-this-device).
- **Watch state:** on the headset.

### NFS shares

NFS exports on Linux servers and NAS, over NFSv3 and TCP.

- **Add it:** Sources › Add source › **NFS**. The address is a whole server
  (`nfs://nas`, which lists its exports), its export `/` (`nfs://nas/`,
  with the slash; a server without one is added as `nfs://nas` instead) or
  one export or folder in it (`nfs://nas/volume1/videos`, or
  `nas:/volume1/videos` as `mount` writes it). Files are read as the
  **User ID** and **Group ID** you set, or this device's when blank.
- **Browsing:** folders and files, as [on this device](#on-this-device).
  Symbolic links on the server show up as the file or folder they point
  to, as long as it is in the same export.
- **Watch state:** on the headset.

If adding it says access is refused: Linux servers only accept connections
from a privileged port unless the export has the `insecure` option. Add it,
for example `/srv/videos 192.168.1.0/24(ro,insecure)` in `/etc/exports`,
or turn on *Allow connections from non-privileged ports* on a Synology.

### SFTP servers

Any computer you can sign in to with SSH: Linux, macOS and many NAS.

- **Add it:** Sources › Add source › **SFTP**. The address says which
  folder to open, as in the table below; add the port after the name
  (`sftp://pc.local:2222/`) if the server doesn't use 22. A **User name**
  is always needed; one in the address (`sftp://me@pc.local/`) works as
  well. Sign in with a **Password**, a **Key file**, or both: the key is
  tried first.
- **Browsing:** folders and files, as [on this device](#on-this-device).
  Files and folders whose names start with a dot (hidden on Linux and
  macOS) aren't listed.
- **Watch state:** on the headset.

| Address | Opens |
|---|---|
| `sftp://pc.local/` | Your home folder on the server |
| `sftp://pc.local/~/Videos` | A folder in your home folder |
| `sftp://pc.local/srv/media` | Any other folder, from the top of the server's disk |

A key file is a private key on the headset, from OpenSSH (`id_ed25519`,
`id_rsa`) or PuTTY (`.ppk`). Copy it to `~/.ssh` or `~/Downloads` on the
headset and it's listed under the field: tap it to use it. If the key is
password-protected, a **Key passphrase** row appears: enter the passphrase
you set when you made the key, not your account password.

The first time it connects, FramePlayerX remembers the server's identity
key. If the server later answers with a different key, it doesn't sign in:
the source's page says so and shows the new key's fingerprint. If you
reinstalled the server or gave it new keys, press **Trust new key** there,
and the source works again with its videos' history as it was. If you did
neither, another machine may be answering in its place. To compare the
fingerprint, run this on the server; one of its lines should match:

```sh
for key in /etc/ssh/ssh_host_*_key.pub; do ssh-keygen -lf "$key"; done
```

### WebDAV servers

Nextcloud, NAS and other WebDAV servers.

- **Add it:** Sources › Add source › **WebDAV**, with the address of the
  folder to open (for example `https://nas.local/dav/videos/`), and a
  **User name** and **Password** if the server asks for them. **Accept
  self-signed certificates** lets in an HTTPS server on your own network
  whose certificate it made itself.
- **Browsing:** folders and files, as [on this device](#on-this-device).
- **Watch state:** on the headset.

### Web folders

The page a web server shows for a folder of files.

- **Add it:** Sources › Add source › **HTTP**, with the folder's address
  (for example `http://192.168.1.10:8080/videos/`).
- **Browsing:** folders and files, as [on this device](#on-this-device).
- **Watch state:** on the headset.

### DLNA servers

Media servers on your network that speak DLNA: Serviio, and Plex, Jellyfin
or Emby with DLNA turned on.

- **Add it:** Sources › Add source › **DLNA** › **Search the network**,
  then pick the server.
- **Browsing:** the server's folders and files, as
  [on this device](#on-this-device).
- **Watch state:** on the headset.

### Jellyfin and Emby

Jellyfin and Emby media servers, which can also
[transcode](#server-transcoding) a video while you watch.

- **Add it:** Sources › Add source › **Jellyfin/Emby**, with the server's
  address (for example `http://192.168.1.10:8096`). Sign in with your user
  name and password, or on Jellyfin with **Quick Connect**: press **Get
  pairing code** and enter the 6-digit code under Quick Connect in your
  Jellyfin app on another device.
- **Browsing:** the server's libraries, its search, and poster grids it
  sorts and filters (below).
- **Watch state:** on the server, kept in step with the headset (below).

Its page has your libraries, *Playlists* among them once the server has
any, *Continue watching*, *Next up* and the latest additions, and a search
of the whole server by title, as Jellyfin's own
search shows it: a row each of movies, shows, collections and other
videos, best matches first (episodes are found through their show), a
*People* row of the cast and crew whose names match (tap one to see what
they are in), and a *Tagged* row of what carries a tag with your words in
it.

*Playlists* holds the playlists made on the server, each opening to its
videos in the playlist's order; opening one plays the playlist on from it.
Music playlists show too, but not their songs: FramePlayerX plays videos.
It doesn't change the server's playlists.

To browse by folder, turn on **Browse by folder** where you edit the
source. Its page then has a **Folders** library too, with everything in the
other libraries as the folders on the server's disks, a folder at a time,
searched, sorted and played as any network folder is. They are folders as
the server sees them: one holding a single video may show as just that
video, and a show opens by season. Jellyfin has a *Folders* library of its
own, which shows here as well when its dashboard's *Display a folder view to
show plain media folders* is on.

Poster grids are searched, sorted (title, date added, release date, rating,
length, last watched, shuffle) and filtered by the server: unwatched, in
progress, favorites, and **Filters** for genres, decades, age rating,
resolution, video type, audio language, subtitle language, studios and tags.
Video type has 3D, on Emby also HDR, and on Jellyfin also DVD, Blu-ray
and ISO, where 3D narrows the others: 3D and Blu-ray together are the 3D
Blu-rays. Emby has the languages and HDR for films only, and an older server
may not have every filter. Series open by season and episode, with the
series' and the season's extras after the episodes, each episode opened on
its own followed in [Up next](#up-next-and-playlists) by the next, with
[Skip intro, Skip recap and Skip credits](#skipping-intros-recaps-and-credits)
where the server marks them. A video's details have the story, its *Extras*
(the trailers, featurettes, deleted scenes and the like the server keeps
with it, each played with a tap), cast, genres and tags (tap a tag to see
everything that has it), and a *Version* row when
the server keeps more than one version of a video (4K and 1080p, a director's
cut): *Automatic* plays the tallest (within the source's
[maximum height](#server-transcoding), if it has one); pick another and the
video plays from it wherever you open it (subtitles included) until the app
closes. Each version keeps its own format and adjustments, as a separate video
in your history.

The server hears when a video starts, pauses, resumes, jumps or changes
speed, where it is every 10 seconds, and where it stopped. It keeps the
resume point, counts the play and marks the video watched when you stop
near the end; its dashboard shows it playing on the headset. A video
starts at the server's resume point, also when opened from Watch history
or Home, so you can carry on where you left off on another device. ♡ and
✓ *Watched* on a video's page change the marks on the server at once.

### Plex

Plex Media Server, which can also [transcode](#server-transcoding) a video
while you watch.

- **Add it:** Sources › Add source › **Plex**. With **Link with code**, the
  default, press **Get pairing code**, then visit
  [plex.tv/link](https://plex.tv/link) on your phone or computer, sign in
  to Plex there if asked and enter the code shown in FramePlayerX. The
  headset waits for approval, then shows your servers: choose an owned or
  shared server, wait for its connection test, then **Save**. If the code
  expires, get another and try again; **Cancel** stops waiting.
- **Browsing:** movie, TV and personal-video libraries; a **Playlists**
  library of your video playlists on the server, each in its own order and
  played on from the video you open; with **Browse by
  folder** on, a **Folders** library too, with the folders exactly as they are
  on the server's disks; *Continue watching* and recent additions; a search of
  the server, with a *People* row of the actors whose names match (tap one to
  see what they are in); sorted and shuffled grids with unwatched and in-progress
  filters, and genre, studio, decade, age rating and resolution filters, with
  HDR, audio language and subtitle language for films. Shows open by
  season and episode, with the show's and the season's extras after the
  episodes, each episode opened on its own followed in
  [Up next](#up-next-and-playlists) by the next, with
  [Skip intro and Skip credits](#skipping-intros-recaps-and-credits) where
  Plex marks them; details include artwork, chapters, the versions
  available and the extras (trailers, featurettes, deleted scenes and the
  like). Plex's server favorites and tag browsing aren't offered;
  playlists, Up next, history and format adjustments work as with any other
  source.
- **Watch state:** on the server, for the Plex account you linked. It
  hears when a video plays, pauses and stops, with the position and
  length. Its resume point comes before the headset's, even a zero
  position after a reset on another device. ✓ *Watched* changes the
  server's played state; marking a video watched this way adds no entry to
  the server's playback history.

The **Access token** option instead takes a Plex Media Server address (for
example `http://192.168.1.10:32400`) and an access token you already have;
test the connection before saving. A token entered this way can't be
renewed automatically. If a source linked with an earlier version fails to
sign in, link it again. Linking again, or replacing a token, makes a
separate source, keeping the existing one and its history apart from the
new account.

**Connection** offers three modes:

- **Local only** (the default for new sources): Plex's LAN addresses for
  the server, without remote addresses or Relay.
- **Direct connections**: LAN addresses first, then direct remote
  addresses, without Relay. Remote addresses have to use HTTPS, because
  your token goes with every request. If Plex only lists plain HTTP for
  your server, set its **Secure connections** to Preferred or Required.
- **Direct + Relay**: direct connections first, then Plex Relay if needed.

Local playback is free. Remote video needs **Plex Pass** for you or the
server's owner, or **Remote Watch Pass** for you. Plex may count another
subnet or VLAN as remote even over a LAN address; Local only doesn't
change that. Editing a source keeps its mode, and changing the mode checks
the server again before saving. For Local only with an access token, use a
LAN IP address.

Relay has to be turned on at the server too. It can work without opening a
router port, but is limited to 2 Mbit/s and has the same subscription
requirements for remote playback. With Relay, Automatic asks for a lower
bitrate transcode when the original is over the limit; you can also pick a
quality yourself. Direct remote access needs a connection to the server that
can be reached; port forwarding, a VPN or a reverse proxy are ways to provide
one. See Plex's
[Relay documentation](https://support.plex.tv/articles/216766168-accessing-a-server-through-relay/)
and
[remote playback requirements](https://support.plex.tv/articles/requirements-for-remote-playback-of-personal-media/).

Plex's `*.plex.direct` names are ordinary HTTPS server addresses. Some routers
or DNS providers block them through DNS rebinding protection; see
[Plex's secure connection guide](https://support.plex.tv/articles/206225077-how-to-use-secure-server-connections/).
If looking one up fails, or the connection times out or can't be opened,
FramePlayerX tries the IP address and port Plex gave for that connection, when
there is one. It keeps the HTTPS name and certificate checks, and checks the
server's identity; the log notes the attempt. This doesn't apply to Relay.
Across VLANs, the headset still needs a route and firewall permission to the
server's port.

`app.plex.tv` is Plex's web app and account sign-in; FramePlayerX uses the
selected server's own connection, and entering `app.plex.tv` as the
address starts linking instead. Plex Home profile switching, live TV,
music, photos, the cloud Watchlist and casting aren't supported.

### DeoVR feeds and HereSphere APIs

Any server with a DeoVR feed or HereSphere API, which may also offer
heights it [transcodes](#server-transcoding) to.

- **Add it:** Sources › Add source › **DeoVR** or **HereSphere**, with the
  address of the server's feed (for example
  `http://192.168.1.10:9999/deovr`) or API (for example
  `http://192.168.1.10:9999/heresphere`), and your login if it asks for
  one. A HereSphere API that hands out sign-in tokens gets the login once,
  as HereSphere sends it, and the token from then on.
- **Browsing:** the server's scene groups, searched, sorted and filtered
  (below). When the server has a short clip of a scene, it plays on the
  scene's card, without sound, once you point at it for a moment.
- **How a video is shown:** a HereSphere API can say that a video's eyes are
  the other way round, that it has [its own mask](#videos-with-their-own-mask-_alpha),
  or that it was filmed against a green or blue screen, and the video starts
  that way. What you save for a video goes before it. It can also say how far
  apart the camera's lenses were, which [Comfort focus](#comfort-focus) uses
  to get distances and sizes right.
- **Watch state:** a HereSphere API that asks for playback events gets the
  ones HereSphere itself sends (open, play, pause and close, with the
  position), from which the server counts plays and keeps resume points;
  ♡ on a scene's page makes it a favourite on a server that takes
  favourites, and the stars you give it, there or in the watch history, are
  saved on one that takes ratings. A DeoVR feed takes none of this, so it
  stays on the headset.

The server's scene groups are chips over a grid of scenes. Search the
chosen group (or *All*) across titles, studios, performers and tags; order
by title, date, rating or length, either way, or shuffle; and filter with
*Favorites* (and *Scripted*, with haptics on) and **Filters** for studio,
people, tags, length, format and rating, each with how many scenes have it.
A DeoVR feed's studios, tags and performers come with each scene's
details, fetched while you search or filter and kept for next time. ⋯
opens a scene's details: description, performers and tags (tap one to see
all their scenes), chapters to start from, and a *Version* row when the
server keeps the scene as more than one file (8K, 6K and 4K): *Automatic*
plays the tallest (within the source's
[maximum height](#server-transcoding), if it has one); pick another and the
scene plays from it wherever you open it until the app closes, as a
Jellyfin version does. The page opens with the
scenes from last time while the server sends the current list
("updating…" under the title).

### Editing and locking a source

The pencil next to a source under **Sources** opens its details: rename it,
change its address, user name and password or its PIN, or remove it with
**Remove source** at the top, which turns red as *Remove it?* and removes the
source when pressed again within 4 seconds, forgetting all its videos, watched
or not. Its type stays; a Jellyfin server signed in with Quick Connect keeps
that sign-in unless you clear it.

If a server refuses a source's user name, password or key, FramePlayerX
says so and stops trying them, as servers lock an account after a few wrong
passwords. Correct them here, or open the source to try once more, such as
after unlocking the account on the server.

When a server's address, IP address or root folder changes, edit the
source rather than adding it again: history, resume points, playlists and
adjustments follow it, while removing the source forgets them all.
HTTP(S), WebDAV, SMB, SFTP and NFS sources keep paths relative to
their root, Jellyfin and Emby item and version IDs, DLNA object IDs, and
Plex its server and item IDs. A feed keeps scene, media and picture
addresses as published, unless a scene ID it gives allows looking it up
again, so changing a feed's address alone can't follow videos whose
addresses changed too. Older saved addresses are converted when their
identity is known, and browsing the source can identify more; unknown
outside or signed addresses, and unidentified old DLNA links, can't be
recovered from a new server address alone.

**Locking with a PIN:** to keep a source private when someone else uses the
headset, press the padlock next to it under **Sources** (or on its tile on
Home) and choose a PIN (4 to 8 digits). While it is locked it can't be
browsed, it is left off Home, and its videos are left out of the watch
history, search, Downloads and the phone remote; opening one asks for the PIN.
**Unlock** opens it until FramePlayerX restarts; one press of the padlock
locks it again. To change the PIN or remove it, edit the source; removing the
source removes its PIN too. This keeps guests out, it doesn't encrypt
anything: the files themselves stay as they are. A PIN locks that one source
only. Another source on the same server, or with the same folder, stays open:
lock it too, with the same PIN or its own, if it shows the same videos.

**Parallel downloads:** the form of every server and network share has this
switch, on to begin with. While a video plays, FramePlayerX then reads
several parts of it at once over separate connections, the way some
download managers do. Over the headset's Wi-Fi one connection gets only
part of the speed, and less of it while 8K plays, so very detailed videos
stop to load less often this way. Some servers, such as one on the
internet, can be slower with it: turn it off for a source whose videos play
worse. A source saved before version 0.24 keeps the setting it had; SMB and
NFS shares, SFTP servers and DLNA servers, which had none, start with it
on.

**Reports to servers** that keep watch state go out in the background and
in order. Quitting waits a few seconds for the last ones; one the server
doesn't take (it is offline, or the sign-in expired) is noted in
frameplayerx.log and not sent again, except for
[where you left a download](#downloading-a-video).

## Browsing and history

**Home** opens on what you were watching (a banner to resume, then *Continue
watching*, while the watch history is kept, and *Favorites*) and ends with a
row of your sources, or a grid of them with the watch history off: **On this
device** first, then your libraries and every other source you added, then
*Add a source*. Each opens at its top, under the Sources tab, in a browser
made for that kind of source (see [Sources](#sources)). Its title is the way
there: **Sources**, the source's name and each folder or page you opened,
ending with where you are; press any of them to go back to it, or Back for one
step (from a source's top, to the list of sources), where it is scrolled as
you left it; a folder or page you open starts at its top. A list with filters
(a library, a feed, a media server's library) opens again as you left it,
with its search, filters, order and place, until the app closes or you lock
its source. A long way shows "…" for the places in its middle. Sources locked
with a PIN stay off Home until unlocked; the padlock on a tile locks it (or,
without a PIN yet, asks for one).

Each tab stays where you left it while you use another, scrolled as you
left it: the source and folder you were in, the playlist open, a video's
details. Press the tab you're on to go to its top.

Point at a title that is cut short, here or on the control bar, to read it
whole. To read them all without pointing, the ☰ beside a page's count (on
Playlists, beside its title) shows its videos or playlists as a list: a
row each with a small picture, the title on up to two lines, and the format
and what the card says under it, with the same ⋯ and marks. The four squares
next to it bring the grid back. The choice holds for every library, server,
feed, Watch history and Playlists until you change it; Home's rows stay as
they are.

On a video's card the picture plays it and the title under it opens its
details: your rating and favorite, its format, *Play next*, *Add to queue*
and *Add to playlist*, and what its server says about it (Jellyfin's story,
a DeoVR or HereSphere scene's description, their tags), kept with the video
and brought up to date each time it opens; library search finds those
tags too. In a folder, the ⋯ on a video's row offers the same.

**Filters** opens a drawer on the right: what you pick there applies at
once, any of the choices in a section and all of the sections together. The
filters that are on are listed at its top; press one to take it off, or
*Clear all*. They take no room from the videos: the **Filters** button counts
them, and lists them when you point at it. A long section (people, tags,
studios, genres) has a box to find one and shows a few, with **Show all** for
the rest. **Shuffle** puts a list in a new random order each time you pick it
or press **Shuffle again**; opening a video's page and coming back keeps the
order. Grids load more as you scroll to their end.

### Watch history

**Watch history** lists everything you have played, from any source, with
the same search, format filters and orders (recently watched, title, most
watched, rating, length). Remove one video from its details with *Remove
from history*, or everything with *Clear history*; favorites and ratings
stay. **Pause history** beside it keeps what you play from then on out of
the history and Continue watching, and gives it no place to resume from,
until you press **Resume history** or close the app; what the history holds
stays and resumes as before, and a video played meanwhile keeps its
adjustments and format. A server still hears about it. Browsing a network source never adds anything here. Removing a source
forgets all its videos, those you watched, marked or put in a playlist too,
and deletes their downloads.

**Keep watch history**, in Settings › General, turns all of this off.
Turning it off deletes the history there is, after a warning, along with
where you left each video. From then on nothing you watch is kept on the
headset: this page goes, Home has no banner to resume or *Continue
watching*, and a video resumes only where its server keeps your place
(Jellyfin, Emby and Plex). Servers still hear how far you watched. Turn it
on again to start a new history.

**Server on Home**, shown below it while the history is off, opens Home with
one Jellyfin, Emby or Plex server instead: its *Continue watching*, then its
libraries, above your favorites and sources. *Continue watching* there holds
the videos you stopped part way and the next episode of each series you are
watching, the last watched first, with one card per series. A library, or a
video's details, opens under the Sources tab as the server's own page does.
Home asks the server again whenever you open it and after each video, and
doesn't save these lists on the headset; only their pictures go into the
image cache, as on the server's own page. While the server can't be reached
Home says so, with **Retry**; one locked with a PIN stays off Home until
unlocked.

A video starts where you left off; turn off **Resume where I left off** in
Settings › Playback to have every video start from the beginning. One you
stopped part way shows the frame where you stopped, made shortly after. Past
90 % it counts as watched: its card gets a ✓, it starts from the beginning
next time and shows its usual picture again.

A video keeps its history, resume point, rating, playlists, adjustments and
format when its file changes place:

- **Renamed or moved**, anywhere but on a DLNA server or a feed:
  FramePlayerX knows the file by its size and its first and last 64 KB. A
  library follows it when it next looks for videos, another source when you
  play the file where it is now, or play its old entry and the file is
  still in the same folder.
- **Replaced by a better copy** on Jellyfin, Emby or Plex: a film or an
  episode is known by its IMDb or TMDb ID on that server. Play the new copy
  or the old entry; both carry on where you were.

This needs the old file to be gone: copies and versions kept side by side
each have their own, and so does a video you downloaded.

### Deleting a file

**Delete file**, on a video's details and under the ⋯ on its row in a
folder, deletes the video's file for good. It asks first: pressed once it
turns red as *Delete for good?*, and pressed again within 4 seconds it
deletes. It's there for videos on the headset, a microSD card or a USB
drive, an SMB or NFS share and an SFTP or WebDAV server, and on Jellyfin,
Emby, Plex and HereSphere servers that let you delete. DeoVR feeds, DLNA
servers and web folders can't delete, and a folder is never deleted. A
server deletes the way its own apps do: Jellyfin takes a video's folder
with it when the video has one to itself. The video also leaves your
history, queue, playlists and downloads, and when it was playing, the next
video in Up next starts in its place.

### Downloading a video

**Download**, on a video's details and under the ⋯ on its row in a folder,
keeps the video's file on the headset, or on the microSD card or USB drive
chosen in **Settings › General › Download to**, so it plays with no
connection. It's there for videos on SMB and NFS shares, SFTP and WebDAV
servers, web folders, DLNA servers, DeoVR feeds, HereSphere APIs, Jellyfin,
Emby and Plex. A video a server only transcodes has no file to download,
and neither has a Plex video in several parts. Jellyfin, Emby and Plex
follow the server's setting for your user: with downloads turned off there,
the button doesn't show.

The video's subtitle files and haptic scripts come with it; subtitles you
found on OpenSubtitles are on the headset already. A download is still the
same video: wherever you open it, it plays from the download, and keeps its
history, resume point, adjustments and playlists. Watched while its server
is out of reach, it starts where you left off on the headset the next time,
and a server that keeps watch state is told where that is once it can be
reached: FramePlayerX tries every minute while it is open, and keeps what it
has to tell when you remove the download. Watched on another device since, the
server's place stays. With the watch history off or paused, the headset keeps
no place to tell.

Downloads come one at a time, in the order you asked for them, each over
several connections at once, while FramePlayerX is open. They wait while a
video plays from a network source, so it keeps the bandwidth, and carry on
while you watch a download or a video on the headset. A download that loses
its connection, or that FramePlayerX closed part way, carries on from where it
got to; one the server refuses stops, with *Retry*.

**Downloads**, in Sources and on Home, lists every network source with how
many of its videos are downloaded. A source locked with a PIN shows only
that it is locked, with *Unlock*, which opens its downloads. Open a
source for its downloads: how each is going, *Play*, and *Cancel download*
or *Remove download*, which ask first and delete the downloaded file. The
video stays on its server and in your history.

Downloads on the headset go in `~/.local/share/frameplayerx/downloads`; on
a card they go in a hidden `.frameplayerx-downloads` folder, so a library
on the card doesn't list them again. While a card is out, its downloads say
so and its videos play from their servers.

### Thumbnails

A video from Jellyfin, Emby, DLNA or a DeoVR or HereSphere server shows the
server's picture; any other gets a thumbnail made on the headset. Pictures
from servers are kept on the headset so they aren't downloaded each time.
**Settings › General › Thumbnails** holds these:

- **Make thumbnails**: off, no new thumbnails are made (the ones made stay).
- **Show where you left off**: off, videos show their usual picture, and the
  frames already made are deleted.
- **Image cache**: how much room server pictures take (500 MB unless you
  pick another size); the ones used longest ago make room for new ones.
  **Clear** deletes them all, so each is downloaded again.

Thumbnails of videos that leave the library, say when you remove a source,
are deleted too.

## Up next and playlists

**Up next** is the list of videos playing in turn; the button beside
Browse on the control bar shows it over the video. Opening a video plays it
alone, except from a folder with **Queue all** on, an episode of a
Jellyfin, Emby or Plex series (both below) or a video in one of their
playlists, which plays the playlist on from it. **Play all**, at
the top of a library's Videos, a Jellyfin, Emby or Plex grid, season or
search, a scene grid, a playlist or a folder that holds only folders, makes
that page's videos Up next and plays the first. On a server's grid
it's the first 300 in the grid's order, as Jellyfin's own Play does;
pointing at the button says so. **⏮** and **⏭** either side of the play
button (or X and Y) step through Up next; pointing at one names the video
it goes to, and it dims at either end of the list or when a video plays
alone. *Play next* (after the video playing) and *Add to queue* (at the
end) are on a video's details, a Jellyfin or scene page and a folder row's
⋯; with nothing playing, either plays it. On the Up next page, pick a
video to play it, move videos up or down, take them out, *Clear*
everything but the video playing, or *Save as playlist*.

In a folder, **Queue all** at the top, on at first, makes opening a video
put the folder's videos in Up next, in the folder's order and matching its
search, playing from the one opened: ⏭ goes on to the next file, ⏮ back to
the one before, and with Autoplay the next starts by itself. A row's ⋯ ›
Play does the same. Turn Queue all off to have a video play alone; it's
kept for each source.

With Queue all on, **Include subfolders** beside it takes in the videos in
every folder below too, at any depth. The video opened plays straight
away, and Up next fills in once the folders below have been looked
through. In a folder that holds only folders, **Play all** plays every
video below once it has looked. While it looks, a line under the search
says so, with **Cancel**, which leaves Up next as it was; leaving the
folder stops Play all's look too. To mix the order, use **Shuffle** on Up
next.

It takes at most 300 videos, the first it finds going down from the
folder. Edit a source you added to change that under **Limit videos from
subfolders**, or turn it off to take them all: it then says so once it
passes 300, and **Cancel** stops it. **On this device** always takes 300.
If a subfolder can't be read, Play all offers to play the videos it found,
and a video already playing gets them as Up next.

An episode of a Jellyfin, Emby or Plex series opened on its own is
followed in Up next by the series' next episode, or the next season's
first after a season's last, and that one by its own next once it plays,
so ⏭ and Autoplay carry on through the series.

**Shuffle** on the Up next page puts the current video first and every
other entry in a new random order, including entries that came before it.
The current video keeps playing; press **Shuffle** again for another order.
To keep this order as a playlist, press **Save as playlist** afterwards.

**Autoplay** (the play sign in a circular arrow, on the control bar) plays
Up next through: the next video starts when one ends. Off, a video stops
at its end, and ⏭ plays the next. **Loop** on the Up next page plays the
first video again after the last, and ⏮ and ⏭ step round the list past
either end. The repeat key beside Up next on the control bar loops the
video playing instead: it starts again from the beginning each time it
ends, before anything in Up next (to repeat only part of it, see
[Chapters and bookmarks](#chapters-and-bookmarks)). All three stay on, from video to video
and after a restart, until you turn them off.

**Playlists**, a tab beside Watch history, holds your playlists: make one
there or with *Add to playlist*, which offers your playlists and a name
for a new one. A playlist can hold videos from any source. Its page plays
them all from the top or from the one you pick, moves them up or down,
takes them out, and renames or deletes the playlist (*Delete* asks again).
Videos of a source locked with a PIN are left out until it is unlocked.

## Video formats

The format is picked automatically from, in order: your own choice for that
file, the file's spherical/stereo metadata, the file name, the picture
itself, and the picture's shape. File-name tags understood include `_180`,
`_360`, `_LR`/`_SBS`, `_TB`/`_OU`/`_HTAB`, `_RL`, `_FISHEYE190`, `_MKX200`,
`_MKX220`, `_VRCA220`, `_EAC`, `_2D`, `_3D`. VR180 videos are recognised
from their metadata (VR180 cameras, YouTube VR180 downloads) or from names
like `Trip_VR180.mp4`, `Beach_180_LR.mp4` or `clip_180x180_3dh.mp4`.

Movie shapes (16:9, 4:3, 1.85, scope) and portrait phone clips play on a
flat screen, and full side-by-side or over/under 3D movies (3840x1080,
1920x2160) as flat 3D. A video nothing identifies starts as 180° side by
side; Settings › Playback › **Default format** picks another.

When only its shape says what a video is, FramePlayerX also compares the two
halves of a few of its frames: both show the same scene in side-by-side and
top/bottom 3D. It does so just after the video starts, and switches if the
shape was misleading: to 3D for a half side-by-side film without a tag, to a
flat screen for a 2D film in 2:1, or to 180° for a YouTube VR180 download that
lost its metadata. The answer is kept, so the video opens right the next
time. Videos in your library get it along with their thumbnails.

Videos are shown as their file says: a phone clip stored sideways stands
upright, and anamorphic video (DVDs, anamorphic lenses) is widened to its real
shape. A full side-by-side file marked to show at one eye's shape in 2D
players (a 1:2 pixel aspect), and an MKV marked side by side or top and bottom
with the whole frame's display size, still show each eye at its own shape. A
portrait video's screen is as tall as **Screen width**. When a 3D file's
metadata says the right eye comes first, the eyes are swapped to match.

### Changing the format

If a video shows up wrong, open it, press **Adjust** (the sliders button)
on the control bar, then **Format**; the format on the control bar (for
example 180° 3D) opens the same tab. The format list has a row for each
kind of picture (flat screen, 180°, 360°, fisheye and YouTube 360°) and the
format playing is lit in it. Its buttons use the tags VR files carry in
their names: 2D, 3D SBS (side by side), 3D TB (top/bottom), 3D HSBS and
3D HTB (their half-size versions) and 3D FS (frame sequential); point at
one to see its full name. **Automatic** goes back to the detected format.
A choice is remembered for that video, and a video's details in your
library have the same list. Choosing frame sequential, or leaving it,
opens the video again where it was, since it decodes differently.

Under the list, a 3D format has two switches. **Show in 2D** gives both eyes
the same picture, to watch a 3D film or VR video without the depth (choosing
2D in the list shows both eyes' pictures at once instead). **Swap eyes** shows
each eye the other picture, for a file whose depth looks inside out.

### 3D Blu-rays and disc images

3D Blu-rays play as full 3D, each eye at full 1080p, on the Frame's
hardware decoder: disc images (`.iso`), MKV rips (MakeMKV), and from a
BDMV folder the film's `.ssif` file in `BDMV/STREAM/SSIF` (the `.m2ts` of
the same name holds the left eye alone). The few streams it can't take
that way (none of the discs tried) play their left eye in 2D; the decoder
line in the video's info says "3D Blu-ray as 2D".

A disc image, 2D or 3D, plays its main title (its longest playlist) with
its chapters (on the adjust panel's **Chapters** tab) and its audio and
subtitle languages. Menus, extras and other titles aren't offered.

### 3D films and spatial video (MV-HEVC)

MV-HEVC holds both eyes in one HEVC video: the 3D films of streaming services,
and spatial videos recorded on an iPhone, an Apple Vision Pro or a PICO
headset. They play as full 3D, each eye at its full size, on the Frame's
hardware decoder, with each eye shown as the file says. They are found from
the video itself, whatever the file is called. The few streams the hardware
decoder can't take that way play with software decoding, which can fall behind
at 4K per eye; the decoder pill on the control bar then says SW. Their Dolby
Vision colours are shown as [Codecs and HDR](#codecs-and-hdr) describes.

### Frame sequential 3D

Frame sequential 3D files, whose eyes take turns frame by frame at twice
the film's frame rate, play as full 3D at the film's own rate, each eye at
its full size. They are found by the label in the file, or by `FS3D` in
the file name when a file has none. If depth looks inside out, **Swap
eyes** under the format list corrects it. A file nothing labels can be set
to **3D FS** (frame sequential) in the format list, and a mislabelled one
to any other format.

### Interlaced video

Interlaced video (1080i TV recordings and camcorder clips, DVDs) stores
each frame as two fields, every other line each, taken a field's time
apart, so anything moving shows comb lines. It is deinterlaced as it
plays: each field becomes a whole picture, so 25 frames a second become
50 pictures. It is found from the video's header. For a video in your
library whose header doesn't say so, the **Interlaced** switch under the
format list turns it on, and turns it off for one wrongly marked; that
opens the video again where it was, and is remembered for that video.
Interlaced video plays with software decoding, as the Frame's hardware
decoder doesn't take interlaced H.264.

### Fisheye lenses

A fisheye format shows **Fisheye lens** under the format list. Its presets
set the field of view: 180°, 190° (the Canon RF 5.2 mm), and 200° and 220°
(the MKX200 and MKX220 that `_MKX200` and `_MKX220` files come from). A
preset is lit only while the field of view is its angle. When the slider
sits on an angle that isn't a preset, a **+** button with that angle adds it
to the presets, up to eight; Settings › Playback › **Fisheye presets**
removes them, and **Reset** there puts the four back. Under them,
**Fisheye starts at** picks the preset a video gets when you pick Fisheye
for it, and a Fisheye default format. It is 180° to begin with; if you
remove the preset it was, the one nearest 180° takes its place. Files
tagged just `_FISHEYE` stay 180°, as the tag means. If the picture still
looks wrong, for example if straight lines bend as you look around or the
eyes stop lining up towards the edges, use the sliders:

- **Field of view**: the lens's angle, 120° to 300°. The image circle fills
  the shorter side of each eye's image.
- **Edge stretch** and **Rim stretch**: for a lens that doesn't spread its
  view evenly. Edge stretch stretches or squeezes the outer part of the
  circle, Rim stretch mostly its very edge.
- **Lens centre**: where each image circle's centre is, if it isn't in the
  middle of its half of the frame. This is common in footage straight from
  a camera. In 3D, each image has its own.

**Save for this video** keeps the settings for that file.

### Codecs and HDR

| Kind | What plays |
|---|---|
| Files | MP4, M4V, MOV, MKV, WebM, AVI, Windows Media (`.wmv`), MPEG (`.mpg`, `.mpeg`), transport streams (`.ts`, `.m2ts`, `.mts`), Blu-ray `.ssif` files and `.iso` images, FLV and OGV |
| Video | H.264, HEVC (8- and 10-bit, HDR10, HLG and Dolby Vision, and MV-HEVC 3D), AV1, VP9, VP8, VC-1, WMV, MPEG-4, MPEG-2, MPEG-1 and ProRes |
| Audio | AAC, AC-3 and E-AC-3, Opus, Vorbis, FLAC, MP3, DTS, TrueHD, WMA, PCM (Blu-ray and DVD LPCM too), and spatial (ambisonic) audio that follows your head |
| Subtitles | SRT, ASS and SSA (with their styles), WebVTT, Blu-ray SUP, and text or picture subtitles inside the video |

Which of these the Frame decodes in hardware is under
[Hardware decoding](#hardware-decoding).

HDR videos (HDR10, HLG and Dolby Vision) are fitted to the headset's screen as
they play. Each scene's brightest parts are measured, so midtones keep the
brightness they were graded at and only the highlights are compressed, keeping
their detail. Colours richer than the screen can show are toned down smoothly
instead of being cut off, and the most vivid ones it can show lose a little
saturation to make room for them.

A Dolby Vision video with an HDR10 picture inside (profiles 7 and 8, most
films on Blu-ray or from streaming services) plays that picture. One
without (profile 5, and the 3D films of streaming services), which other
players can show green and purple, is turned into HDR10 as it plays by the
Dolby Vision data in each picture, thumbnails included. Either way it is
fitted to the screen as above, by FramePlayerX's own measurement of each
scene rather than Dolby's.

## Adjusting a video

**Adjust** (the sliders button on the control bar, or X on the left
controller) opens the adjust panel for the video playing. Its tabs are
Format, Position, VR (for a 180°, 360° or fisheye video playing in 3D),
Picture, Sound, Passthrough, Chapters and, with haptics on, Haptics. **Save
for this video** keeps the changes with that video; **Reset** puts them all
back to where Settings starts every video.

The **VR** tab has [Comfort focus](#comfort-focus), **Depth**, how far apart
the two eyes' pictures are (lower it if the picture is hard to fuse), and
**Vertical align** and **Rotation align**, for a video whose two pictures
don't line up.

**Keyframes** change adjustments along a video: at one moment set the sliders
and press **Keyframe** (the timer beside Reset), then do the same at another,
and the picture moves smoothly from one to the other between them. The button
beside it clears them.

Pull the trigger on a slider's knob and move the pointer to drag it;
pulled elsewhere on the slider, the knob jumps there first. To fine-tune a
slider, point at it and push the thumbstick left or right. Each push is
one step, and holding repeats.

Where videos start is set in Settings: **Video position** for the screen,
zoom, height and background, **Picture** for the picture and a 3D video's
depth and eye alignment, and Sound and subtitles for how far away, how
big and how high subtitles show, and their colour.

A flat screen's **Height**, **Distance**, **Width** and **Curvature** are on
the Position tab. Its Height raises or lowers the screen itself (the subtitles
go with it; the control bar and panels stay where they are), as the right grip
and thumbstick up / down do while the controls are hidden; **Forward**, which
moves you in a 180°, 360° or fisheye video, isn't shown, its Distance doing
that. Its size is its width, so zooming a flat screen with the controller
makes it wider or narrower, and **Zoom** shows only for 180°, 360° and fisheye
videos.

**Crop black bars**, under Flat videos in Settings › Video position, gives
a flat video with black bars above and below, or beside it, a screen of
the picture's own shape: a 2.39:1 film made 16:9 gets a wide screen with
no bars on it. It is off at first. The bars are cropped once they have
stayed the same for two seconds, so a fade to black or a dark scene
changes nothing, and the screen changes shape over about a third of a
second. When the picture reaches into the bars, as the taller scenes of an
IMAX film do, the screen opens out to fit it, and closes in again once the
bars have been back for two seconds. Subtitles placed in a bar keep the
room they need for the rest of the video. In a cinema, the cropped picture
fills as much of the screen as its shape allows.

Around a flat screen, and behind the menus, is an aurora: you stand on a tiled
platform at your real floor's height, which shows your eyes how far away the
screen is, floating in a starry night sky, with northern lights all round the
horizon going on down past the platform's edge, all of it dimming as a video
plays and brightening when you pause, as a cinema's house lights do (see
**Dimming** under [Cinema](#cinema)). The screen stays just above the floor:
one that would reach into it is lifted, and grows upwards from its bottom
edge. Recentering centres the platform where you are. Settings › Video
position › **Background** picks what videos start with: **Aurora**;
**Colour**, black, grey, navy, or any colour with the red/green/blue sliders;
or a [cinema](#cinema). The same at the bottom of the Position tab changes it
for the video that is playing, and **Save for this video** keeps it with the
rest of its adjustments. Your room replaces it while it shows. With the
aurora, the colour is still round 180° and 360° videos.

**Screen glow**, under the colour in Settings › Video position, lights the
background round a flat screen the way an LED strip behind a television
lights the wall: each part takes the colour of the picture's edge beside
it, mixing with its neighbours further out, and changes with the picture.
Black bars above and below a film, or beside it, are left out.
**Brightness** sets how bright it is beside the screen, up to as bright as
the picture's edge, and **Spread** how far out it reaches. The same under
the colour on the Position tab changes it for the video that is playing,
and the button beside its switch puts the video back on Settings. It shows
on a colour background or the aurora, not in a cinema, over your room or
with a chroma key.

### Picture

The adjust panel's **Picture** tab changes the colours of the video that is
playing, and Settings › **Picture** where every video starts:

- **Exposure** gives more or less light, as on a camera: each 1 up doubles
  it, each 1 down halves it. Black stays black and bright parts keep their
  detail, so it suits a video that is too dark or too bright as a whole. An
  HDR film with very dark scenes may need 4 or 5.
- **Brightness** lifts or lowers everything by the same amount, black too.
- **Contrast** spreads dark and bright further apart, and **Saturation**
  makes colours stronger or weaker, down to black and white at 0.
- **Warmth** makes the picture bluer to the left and more orange to the
  right, and **Tint** greener to the left and pinker to the right. They
  correct a video whose white isn't white, and leave it as bright as it
  was.
- **Gamma** makes the middle tones darker or lighter, and black and white
  stay where they are. **TV 2.4** beside it sets a TV's gamma (BT.1886),
  with darker shadows, and pressing it again goes back. It's on the adjust
  panel only, and not for HDR videos, which have a curve of their own.
- **Sharpen** makes edges stand out more.

### Sound

The adjust panel's **Sound** tab changes how the video that is playing
sounds, and Settings › **Sound and subtitles** where every video starts:

- **Clearer dialogue** makes voices stand out from the music and effects.
  Try **Low** first; **High** does more, and changes the mix more.
- **Softer loud scenes** turns loud scenes down while voices stay as loud,
  for listening at night.
- **Virtual surround** plays 5.1 and 7.1 sound from speakers around you that
  stay in place as you turn your head. Turned off, the sound is mixed down
  to stereo.
- **Cinema speakers** puts those speakers behind the screen and along the
  walls in a [cinema](#cinema), except the park, so each row sounds
  different: the front row hears the screen wide with the surround behind
  you, the back row hears the surround louder and all round. Turned off,
  they stand around you as they do outside a cinema, and every row sounds
  the same.
- **Bass** is how loud the bass channel of 5.1 and 7.1 sound plays.

The last three are greyed while the sound is stereo. A video without sound
has no Sound tab.

### Comfort focus

**Comfort focus**, on the VR tab for stereo 180° and fisheye videos,
is about the thing you're looking at. Without it, rolling your head
sideways or watching lying down makes close things double, because the two
pictures stay side by side while your eyes are now one above the other.
With it on, FramePlayerX measures how far away that thing is and adjusts
each eye's picture to your eyes' actual positions at that distance, so it
fuses at its real depth; things much nearer or farther than it may still
look a little doubled. When it is closer than about 85 cm, it also eases
the depth so your eyes don't have to cross as far, which makes it look
bigger. It measures where your eyes look when the headset
tracks them, otherwise the middle of your view. The easing holds still
while your eyes move over the same thing. When they jump to something
else, the picture is ready for it by about the time they have settled
there, a little later for something nearer you haven't just looked at;
where the headset doesn't track them, it follows gently, over about a
second for something nearer and half a second for something farther.
Something that passes in front of what you look at leaves the picture as
it is, unless it stays for about a second or your eyes go to it.
It takes the camera's lenses to have been 63 mm apart, the average eye
spacing, unless a [HereSphere API](#deovr-feeds-and-heresphere-apis) says how
far apart they really were.
Settings › Picture › **VR** turns it on for every video; turning it
on or off for one video keeps that video's choice, and the button beside
it goes back to the setting.

### Cinema

A flat video can play in a cinema instead of on a floating screen. Pick a room
under **Background**, in Settings › Video position for every video or on the
Position tab for the one playing: **Classic**, a stadium hall with red velvet
seats, **Luxe**, an open room with neon lights and leather recliners, **Den**,
a modern flat high over Manhattan at night, with a big screen on the wall and
the city through the window, or **Park**, an open-air cinema on a wide meadow
under the stars, watched from a picnic blanket. **Use global** there makes a
video follow Settings again. The picture fills as much of the room's screen as
its shape allows, with black beside or above it, and the house lights dim as
it plays and come up when you pause.

You sit in the middle of a row, facing the screen. **Row** and **Curvature**,
under the rooms, pick the row, 1 being the front row, and how much the screen
curves round you, from flat at 0 to its edges 0.8 m nearer at 1. They start at
row 2 and flat. In Den you sit on the sofa, and **Screen size** picks how big
the screen on the wall is instead: **Small**, **Medium** or **Large**, Medium
at first. In Park, **Distance** moves your blanket nearer the screen or
farther from it, from 16 to 45 metres, 26 at first, and the lanterns go out as
the film starts. A video follows Settings' until you change them on its
Position tab. In a cinema, zooming with the controller moves you a row forward
or back, in Park two metres, or in Den makes the screen a size larger or
smaller, and the Position tab leaves out the floating screen's Height,
Distance, Width and Curvature, which stay as they are for when the cinema
doesn't show. Recentering, **Put back** and dragging the picture with grip and
trigger turn the whole cinema with it, and recentering lying back tips it back
with you. **Screen follows you** stays off in a cinema.

Under **Dimming** in Settings › Video position, whatever background is
picked there, **Lights while playing** and **Dimming time** set how much of
the aurora's or the cinema's light stays on while a video plays, down to
0%, where even the stars and the exit signs go out and only the screen
shows, and how long the lights take to go down, from 0.5 to 10 seconds.
They apply to every video that plays with the aurora or in a cinema, and
the lights still come up quickly when you pause. If you dim your room (see
[Passthrough videos](#passthrough-videos)), it takes the same Dimming time.

The cinema doesn't show while your room does, or for a chroma-keyed video.

### Presets

A preset keeps everything a video saves, to use on any video: the
format, if you picked one, and the Position, VR, Picture, Sound and
Passthrough tabs. A flat screen's place, where you moved it, isn't saved
for a video, so a preset leaves it too. Presets sit at the top of the
adjust panel, above the tabs:

- **New preset** saves the playing video's as Preset 1, Preset 2 and so
  on, up to 8. Saved from a video left on **Automatic**, a preset keeps
  no format and leaves each video's to detection.
- Press a preset to give the video all of it at once. It's lit while the
  video has everything of it, and **Save for this video** keeps it with
  the video, as with any change.
- **Edit** lists the presets in place of the tab's page to rename or
  delete them; Delete asks again first. **Done** or any tab goes back.
- While you watch, hold the left grip and press D-pad left for the next
  preset; a message names it. Settings › Controller can move it to another
  button.

## Subtitles

Subtitles come from inside the video or from files beside it, named after it:
`Movie.srt`, `Movie.en.srt`, `Movie.de.forced.ass`, and Blu-ray pictures in
`Movie.en.sup`. Jellyfin and Emby servers offer the subtitle files they keep,
and DeoVR feeds and HereSphere APIs those they list. Any video can also get
subtitles from [OpenSubtitles](#find-subtitles-on-opensubtitles).

Settings › Sound and subtitles › **Subtitles** sets what a video starts with:

- **Automatic** (the default): subtitles in your language when the audio
  is in another one, forced subtitles for the parts in another language
  (signs, a few lines of foreign dialogue), and a subtitle file named
  exactly like the video.
- **Always**: subtitles in your language whenever the video has them.
- **Off**: none.

**Your language** starts on **Automatic**: the app's [language](#language), or
Steam's while the app is on Automatic too. Choose one to keep it whatever
theirs are; one saved by an earlier version stays until you do. While a video
plays, the pill beside its format on the control bar names the audio track
playing and the subtitles showing. Press it for their lists side by side, in
the same order: the audio tracks, then the subtitles, those in your language
first, each with what tells it apart: forced, SDH, its title or file name, and
its format. Pick one and it plays at once; a long list scrolls. Press the pill
again, or point off the lists and press, to close it. A video without sound
has no audio list.

When a file has more than one video track, such as other camera angles or a
black-and-white version, the pill names the one playing before the audio,
and a **Video** list comes before the audio tracks: each by its title, with
its codec and size, and 3D or HDR when it is. Pick one and the video opens
again on it, where you were, in that track's own format unless you picked
[one by hand](#changing-the-format). While a server transcodes the video,
it chooses the track, so there is no list.

A video starts with the audio track its file marks as the default. To hear
films with several in your own language, or anime in Japanese, set
**Audio language** in Settings › Sound and subtitles: a video with a track
in that language starts with it, passing over commentary and audio
description, and any other video starts as before. **Automatic** there is
the same language as for subtitles.

What you pick in the lists is kept with the video: it opens with the same
video track, audio track or subtitles next time, while they are still
there. Only what you picked is kept, so a video whose audio and subtitles
you never changed follows **Audio language** and **Subtitles**, even after
you change them.

When the sound or the subtitles are out of step with the picture, press
**Timing** over their list. In the list's place it shows how far the
playing track is moved, with **Reset** and two steps each way, **Earlier**
and **Later**: 0.05 and 0.5 seconds for audio, 0.1 and 1 second for
subtitles. Press **Timing** again for the list. A track moves up to 10
seconds either way, but subtitles inside the video move at most 3.5
seconds earlier, as only a few seconds of the video are read ahead. Each
track keeps its own timing with the video, as the picked tracks are kept,
and **Timing** names how far the playing one is moved. It is greyed while
no subtitles show, and while a Plex server draws its subtitles into the
picture.

To bring voices forward, soften loud scenes, or change surround sound and
bass, see [Sound](#sound).

To change how the subtitles look while you watch, press **Style** over
their list. In the list's place it shows **Subtitle size**, **Subtitle
height** and **Subtitle depth**, and the **Colour** of text subtitles:
white, yellow, green or cyan with one press, or any colour with the red,
green and blue sliders (to soften the yellow, say). Styled and picture
subtitles keep their own colours. These change the video playing, and
**Save for this video** on the adjust panel keeps them with it, as it does
its other adjustments; each one's reset puts back the value from Settings ›
Sound and subtitles, which sets what every video starts with. Press
**Style** again for the list.

Subtitles show in any script, with the fonts on the headset: Arabic and
Hebrew read right to left, and Chinese, Japanese or Korean need a font
that covers them. If subtitles in a language show nothing or boxes, copy a
font for it (the Noto fonts cover every language) into
`~/.local/share/fonts` and restart FramePlayerX; frameplayerx.log names
the characters it had no font for. Subtitle files don't have to be in UTF-8:
older encodings such as Windows-1250, Big5 and Shift JIS are recognised from
the text, and from the language in the file's name when it has one
(`Movie.hu.srt`), which helps with files of only a few lines.

ASS and SSA subtitles, common on anime, keep their own fonts, colours,
outlines and effects on a flat video and in the cinema: they are drawn
onto the picture where their file puts them, signs over the text they
translate. They use the fonts the video carries, those their styles name
when the headset has them, and Noto Sans CJK for the rest. **Subtitle
size** scales them, and **Subtitle height** above its usual setting lifts
the lines at the bottom up the picture; **Subtitle depth** doesn't apply,
as they lie on the screen. On 180° and 360° videos they show as plain
text, like other subtitles.

### Find subtitles on OpenSubtitles

1. Open the audio and subtitles panel and choose **Find subtitles**. The
   first search looks for the video by its server's IDs, or else its file
   name, in your subtitle language. Subtitles made for the same file come
   first, then the most downloaded.
2. Edit the title or language and press **Search** to try again. **Refine
   search** has year and episode fields and filters for forced subtitles,
   SDH and machine translations. When a search by what the video is finds
   nothing, **Search by title** tries its title alone.
3. Pick a result, then press **Download & use**, or **Use** for one you
   downloaded before. **File match** means OpenSubtitles recognizes the
   video file itself. If a result has several files, pick the part you
   want.

Downloads stay on your headset with the video and can be reused offline,
each with its own [timing](#subtitles). While one is selected, **Remove
download** under **Find subtitles** deletes it from the headset. Clearing
watch history keeps downloaded subtitles.

Downloads work without an account. To use your account's download
allowance, press **Sign in** at the top of **Find subtitles**, or go to
Settings › Sound and subtitles › **OpenSubtitles**. Sign-in is kept on
this device until you sign out, and subtitles you downloaded stay after
that. FramePlayerX contacts OpenSubtitles only when you use **Find
subtitles** or sign in.

## Hardware decoding

The Frame's hardware decoder plays 4:2:0 HEVC (H.265, 8- and 10-bit, MV-HEVC
3D included), AV1 (8- and 10-bit on SteamOS 0.5.10 and later), and H.264
(8-bit) smoothly up to 8K. There is no hardware decoder for 4:2:2 or 4:4:4
colour, 10-bit H.264, or AV1 on earlier SteamOS versions, so those decode on
the CPU, which can fall behind at VR sizes; a warning pill on the control bar
shows when a video plays this way, and pointing at it says why ("No hardware
decoding for AV1", "… for 4:2:2 HEVC"). Converted once to 4:2:0 HEVC on a PC,
they play as smoothly as the rest.

VP9 is intentionally decoded on the CPU rather than in hardware: VP9 sessions
on the Frame's video driver can hit firmware errors that leave playback stuck
or hang the headset (reported to Valve as
[ValveSoftware/SteamOS#2865](https://github.com/ValveSoftware/SteamOS/issues/2865)),
and hardware VP9 also flickered on hidden reference frames and froze when
restarting after the end of a video. Software VP9 keeps up at 4K and lower
resolutions; at 8K, convert it to 4:2:0 HEVC as well.

"Too big for hardware" means the file can't fit even with nothing else
open: the decoder takes at most 8192×4320 pixels a frame. 8192×4320 and
5760×5760 fit; 6144×6144, 7200×7200, 8192×8192 and larger always decode on
the CPU, so convert them to a smaller size.

"Decoder busy" means the file fits, but other video sessions leave it too
little room. Every session counts, idle or not, recording as well as
playing:

| Other sessions open | Tallest video 8192 wide |
|---|---|
| None | 4320 |
| 1 | 4064 |
| 2 | 2720 |
| 3 | 2016 |

Beside one other session, 8K UHD (7680×4320), 5760×5760 and 8-bit 8192×4096
HEVC still play in hardware; 10-bit 8192×4096 HEVC, 8192×4096 H.264 and
8192×4320 need nothing else open. The warning pill's tip names who holds the
decoder, and the decoder pill's tip also says how much room was left.

Recording in the background in Steam holds a session while an app is
running. When turning it off would make room, the warning pill's tip says so:
choose **Recording Off** in Steam Settings › Game Recording and open the video
again, which works at once.

Steam's browser holds a session after Steam starts, or while a video sits
paused or hidden in Steam's menus. When ending that browser helper makes room
for the video, **Free decoder** shows on the control bar: select it to restart
the helper and reopen the video in hardware from where it was (Steam redraws
its window). **Free decoder automatically** in Settings › General does this
without a press, at most once in six minutes, as Steam's browser stops
using the GPU when its helper ends too often; in between, the button shows.
If something else still keeps the decoder busy, restart the headset and
open the video again.

"Decoder refused it" means the decoder tried and refused the file;
frameplayerx.log says why. A video whose pictures the hardware decoder
reads as broken, picture after picture, plays in software instead.

"Decoder didn't start" means the hardware decoder failed to start the video
though nothing else was using it, as can happen for a while after its
firmware crashes (videos playing in Steam's store have crashed it).
FramePlayerX tries it once more two seconds later before playing in
software; select the warning pill to open the video again from where it is
and try again.

10-bit video takes more memory in hardware than 8-bit. Before SteamOS
0.5.10, the decoder kept the pictures it predicted from in the buffers it
shared with the GPU, as many as the video said it needed, so an 8K 10-bit
video typically held about 0.9 GB of them while it played, where 8K 8-bit
held 0.4 GB. Since SteamOS 0.5.10 the decoder keeps those pictures in
memory of its own, and an 8192×4096 10-bit video shares as many buffers
with the GPU as fit beside them, about 0.7 GB. The line starting
`V4L2 capture` in frameplayerx.log says how many buffers a video got and
why. If the decoder can't get as many as the video's pictures need, the
video plays in software straight away, which can't keep up at 8K 10-bit:
the warning pill says "Decoder busy", and the log says how many buffers
the decoder got and how many it needed. If the hardware decoder gives no
picture for 5 seconds, the video carries on in software too; the log's
`V4L2 decoder stalled` line then says where the decoder's buffers were,
which is worth including in a bug report.

A damaged stretch of a file, such as a part a download hasn't filled in
yet, doesn't send the video to software. Playback carries on in hardware
from the next keyframe that can be read, without reading the damaged
part; when getting there holds the picture for more than a second,
"Skipping damaged video…" shows over it meanwhile. What lay in between
isn't shown. A *Damaged video* pill on the control bar then stays for the
rest of the video; point at it to see how many stretches were skipped and
how much video in all.

The pill next to the format on the control bar says which decoder plays
the video: HW, or SW in amber, with the codec and bit depth. Point at it
to see the decoder, the format and the resolution, and why a video isn't
decoded in hardware. Leave **Hardware video decoding** in Settings › General
on: it's there only to rule the decoder out when a video plays wrong.

To check a file: `ffprobe -v error -select_streams v:0 -show_entries
stream=codec_name,profile,pix_fmt video.mp4` (`yuv422p` or `yuv422p10le`
is 4:2:2, `yuv420p10le` is 10-bit), or MediaInfo's *Format*, *Bit depth*
and *Chroma subsampling*. Windows' file properties don't tell these
reliably.

With an NVIDIA graphics card (fast):

```
ffmpeg -hwaccel cuda -i video.mp4 -map 0:v:0 -map 0:a? -c:v hevc_nvenc -preset p5 -profile:v main -pix_fmt yuv420p -rc vbr -cq 20 -b:v 0 -tag:v hvc1 -c:a copy -movflags +faststart video_8bit.mp4
```

Any PC (slower; `-crf` lower is better quality and bigger):

```
ffmpeg -i video.mp4 -map 0:v:0 -map 0:a? -c:v libx265 -preset fast -crf 20 -profile:v main -pix_fmt yuv420p -tag:v hvc1 -c:a copy -movflags +faststart video_8bit.mp4
```

These make 8-bit HEVC, which always plays in hardware. To keep a 10-bit or
HDR video at 10 bits, use `-profile:v main10` with `-pix_fmt p010le`
(NVIDIA) or `-pix_fmt yuv420p10le` (any PC); it plays in hardware too, but
at 8192×4096 only while nothing else is using the decoder.

Or in HandBrake: the **H.265** encoder for your graphics card (NVEnc, AMD
VCE or Intel QSV; the 10-bit one for a 10-bit or HDR video), Constant
Quality about 20, framerate Same as source, audio Passthru, and
**Dimensions › Cropping: None** (automatic cropping cuts into side-by-side
VR pictures).

Keep the format tags in the name (`_180_LR` and so on); conversions drop
the VR metadata, so a file without tags may need its format set once
on the adjust panel's [Format](#changing-the-format) tab.

From a server, the server can instead transcode such a video as it plays,
without converting anything: see [Server transcoding](#server-transcoding).

## Server transcoding

Jellyfin, Emby and Plex can transcode a video live, while it plays, and DeoVR
feeds and HereSphere APIs may offer heights their server transcodes to on
request. Nothing is made ahead of time: the server starts encoding from
the file when FramePlayerX asks, and stops when it stops asking. For those
videos the pill on the control bar starts with the **Quality** playing;
press it for the Quality list beside the audio tracks and subtitles:

- **Automatic** (the default): the file as it is. When the file can't play
  here (a format FramePlayerX has no decoder for, or a picture the hardware
  decoder has no room for), it asks the server to transcode it to the
  tallest height offered, at a data rate that suits it, and says so on the
  control bar. It never changes the quality while a video plays.
- **Original**: the file as it is, whatever happens.
- A height (**2160p**, **1440p**, …): the server transcodes the file to at
  most that height, the width in proportion, from where you were. Jellyfin,
  Emby and Plex have most heights at several data rates, such as **1080p** at
  *20 Mbit/s* or at *8 Mbit/s*, as the lists in their own apps do: a higher
  one looks better, a lower one suits a slower network. Only rates below the
  file's own are listed. The heights those lists lack, such as 2880p for a VR
  video, are there at one data rate.

The file always comes first: the server only transcodes when you pick a
height, or under Automatic when the file can't play.

A source can also have a maximum height, which caps the heights offered
and the version a server's Automatic picks. The app has no field for it:
with FramePlayerX closed, add `"max_height": 2160` (or another height) to
the source's entry in `~/.config/frameplayerx/sources.json`. Jellyfin,
Emby, Plex, DeoVR feeds and HereSphere APIs take it.

Skipping while the server transcodes asks it to start again from there, which
takes a few seconds. A feed's height marked "can't skip" is transcoded only
from the start. Feeds choose the audio track themselves and send none of the
file's own subtitles; subtitle files still show.

While Jellyfin or Emby transcodes, the lists still have all of the file's
audio tracks and subtitles, and start with the same ones as when the file
plays. The server sends one of each, so picking another asks it to start
again from there. The subtitles come as they are in the file, so their style,
place and timing can be changed as usual.

Surround sound stays surround while Jellyfin, Emby or Plex transcodes. A 7.1
track comes as 7.1 from Plex and from Jellyfin 10.10 or later; Emby sends 5.1,
as older Jellyfin servers may. Only Plex's lowest rate, 480p at 1.5 Mbit/s,
comes as stereo.

While Plex transcodes, the audio and subtitle lists select the original server
tracks and restart from the current position, keeping the pause state.
Selected Plex subtitles are burned into the picture. Plex keeps the tracks you
pick for the video, so its other apps start with them too. Downloaded
subtitles also work while Plex transcodes. Selecting one turns off any Plex
subtitle and plays the downloaded file locally. Multipart originals require a
server transcode. The server must permit transcoding, and HLS-only delivery is
not supported.

The server does the work, so how far it can go depends on it: a server
without a graphics card may not keep up with an 8K file, whatever the
size asked. Jellyfin and Emby send H.264, or HEVC when their admin allowed
it (Dashboard › Playback › Transcoding). Plex sends HEVC when its server can
encode it, which takes Plex Media Server 1.41.3 or later, a Plex Pass, a
graphics chip that encodes HEVC, and HEVC turned on in the server's
Transcoder settings; else H.264, which is also asked for when a transcode to
HEVC doesn't start. HEVC looks better at the same data rate, and keeps HDR.
The servers have limits of their own: Emby needs 36 Mbit/s for anything above
1080p, or the picture comes smaller, so it is asked for that much even when
the file has less; Plex sends at most 20 Mbit/s whatever the size.

## Display

**Settings › General › Display** sets how the headset draws the picture.
Changes apply at once, also while a video plays.

| Setting | Choices | To begin with |
|---|---|---|
| Refresh rate | 72, 90, 120 Hz | 120 Hz |
| Render resolution | 2160, 3072, 3744 pixels across each eye | 3744 |
| Foveated rendering | Off, Low, High | Low |
| Anti-shimmer | Off, On | Off |

- **Refresh rate**: at 120 Hz, 24, 30 and 60 fps videos get even frame
  timing. A lower rate gives each frame more time and saves battery.
- **Render resolution**: the size of the picture drawn for each eye. Above
  the Frame's 2160-pixel panels, 8K video looks sharper and fine detail
  shimmers less. The menus and the control bar look the same at any
  resolution. The resolution in Steam's own video settings for the app, often
  1728, is only what SteamVR suggests, and FramePlayerX doesn't use it: this
  setting is the one that counts.
- **Foveated rendering**: the picture keeps full detail within 30° of where
  you look (Low) or 18° (High) and less beyond, where your eyes don't see
  detail anyway. It follows your eyes; without eye tracking, or while eye
  tracking keeps putting your gaze far to the side of where your head
  faces, as it can when it goes wrong, it stays in the middle of each lens.
  Menus and the pointer always keep full detail.
- **Anti-shimmer**: fine detail and small text on a flat screen, such as a
  4K film's credits, sparkle less as you move your head, most of all from a
  cinema's back rows. The picture gets a little softer, and **Sharpen** does
  less where the screen shows the video smaller than its own size, as
  extra-sharp fine detail would sparkle again. The GPU works harder. It
  does nothing for 180° and 360° videos.

A picture that hasn't changed isn't drawn again: between a film's own
frames, or while a video is paused, and while your head and eyes are
still, the headset shows the last one again, turned to follow your head.
The headset runs cooler and uses less battery, most of all while paused;
as soon as you move, every frame is drawn as usual. With comfort focus
on, every frame is drawn.

As they start, these settings play the most demanding videos (8K 10-bit,
and passthrough videos with a mask) at full frame rate. With foveation off,
8K 10-bit video needs a lower resolution or refresh rate to play smoothly.

**Interface size**, near the top of Settings › General, makes the text and
buttons on every panel smaller or bigger, from 0.8 to 1.5 times their size.

## Controls

Each button does one thing: the right hand runs playback, the left hand the
picture. Play/pause and seeking are under either thumb.

| Control | Right hand | Left hand |
|---|---|---|
| Thumbstick left / right | Seek back / forward 10 s (adjustable); held, moves [along the seek bar](#the-control-bar). Pointing at a list: previous / next page. Pointing at a slider: one fine step | The same |
| Thumbstick up / down | Volume (or scroll a menu you point at) | Tilt the picture (or scroll a menu you point at) |
| Thumbstick press | Mute | Reset the picture |
| A / D-pad down | Play / pause | Play / pause |
| B / D-pad right | Back: closes the open panel, then shows the browse panel over the video, then returns to the video | Your room on / off: around flat videos and the panels, or through a side-by-side passthrough video's mask |
| X / D-pad left | Previous video in the list you opened it from | [Adjust panel](#adjusting-a-video) |
| Y / D-pad up | Next video | Show or hide the controls |
| Menu / View | Browse | Recenter |
| Bumper | Forward 1 minute | Back 1 minute |
| Grip + thumbstick | Left / right goes one [frame](#one-frame-at-a-time) back or forward (hold to repeat), up / down raises or lowers you, or a flat screen | Left / right turns the picture, down zooms in, up zooms out |
| Grip + X / Y | Previous / next [chapter or bookmark](#chapters-and-bookmarks) (back within 3 s of one's start goes to the one before) | Grip + D-pad left: the next [preset](#presets); D-pad up as without the grip |
| Grip + A | Bookmark where you are | As without the grip |
| Grip + thumbstick press | Subtitles off, or back on: the ones you had, else those in your language | As without the grip |
| Trigger | Click; on empty space, show or hide the controls | The same |
| Grip held, hand moved | [Moves the panel or flat screen you point at](#moving-the-screen-and-panels) | The same |
| Grip and trigger held, hand moved | Swings it round you, tilted to face you; a 180° or 360° picture turns | The same |
| Both grips together | [Recenter](#recentering) | |

### The control bar

From left to right:

| Button | What it does |
|---|---|
| Browse (four squares) | Shows the library over the video |
| Up next | Shows [what plays in turn](#up-next-and-playlists) |
| Loop this video | Starts it again each time it ends |
| Autoplay | Goes on to the next video in Up next when one ends |
| Speed (**1×**) | Plays faster with each press, up to 2×, then from 0.5× again |
| Speaker | Mutes; point at it for the volume slider above it, up to 150% |
| ⏮ and ⏭ | Previous and next video in Up next |
| Back and forward, either side of Play | Skip 10 seconds, or what **Thumbstick seek** says |
| Adjust (sliders) | Opens the [adjust panel](#adjusting-a-video) |
| Bookmark | [Marks where you are](#chapters-and-bookmarks) |
| Screen follows you (bed) | [Keeps a flat video in front of you](#watching-lying-down) |
| Room (armchair) | Shows [your room](#passthrough-videos) around a flat video, or through a passthrough video's mask |
| Hide (crossed-out eye) | Hides the controls |
| Close (×) | Closes the video |

While a video plays the controls hide by themselves 4 seconds after you last
moved the pointer, unless a panel is open. **Hide controls after** in Settings
› Playback makes that 2 to 15 seconds, and **Thumbstick seek** there sets how
far the thumbstick and the skip buttons go, 5 to 60 seconds. The volume stays
as you set it from video to video; it's in Settings › Sound and subtitles too.
**Audio device** there lists what the headset can play sound through, such as
its speakers and any headphones connected; two of the same model are numbered.
**Automatic** plays through the one SteamOS is using. Any other you pick is
used whenever it's connected, and the sound moves to it at once, even in the
middle of a video. If Bluetooth headphones lag behind the picture, **Audio
timing** under it moves every video's sound up to half a second earlier or
later; you hear the change as you drag it. A track's own
[timing](#subtitles) comes on top.

Take the headset off and the video pauses about a second later, and a server
it plays from hears so. It stays paused when you put the headset back on, with
the controls showing. A video that starts while the headset is off, such as the
next in Up next, waits paused too. Your phone can still
[play it](#remote-control).

Pointing along the seek bar shows the time there and a picture of that moment:
the server's own where it has made them (Jellyfin's trickplay images, Emby's
and Plex's video preview thumbnails, or a DeoVR feed's timeline preview), else
one FramePlayerX takes from the video itself, the keyframe just before that
moment. Over a network it reads the video for them only while playback is well
ahead, so they never make it stutter, and on a slow connection a picture can
take a moment; a video the server transcodes has none. **Settings › Playback ›
Seek bar previews** turns the pictures off. Press the video's length after the
seek bar to show how much is left instead, and again for the length;
FramePlayerX keeps your choice.

Holding the thumbstick left or right moves along the seek bar without
pointing at it, with the same time and picture: faster the further you push
it, and back again if you push it the other way. The video plays on
meanwhile, and jumps there when you let go. If the controls were hidden, they
show only until then.

Above the bar's left end are the time of day, when the video ends at the speed
playing (unless it loops) and how full the headset's battery is: amber once it
is nearly empty, with a bolt while it charges. They hide while the audio and
subtitles panel is open. The library's top bar shows the time and the battery
too; point at the battery there for its percentage. The time is in the
headset's time zone and on a 12-hour clock, or a 24-hour one with **24-hour
clock** on in Settings › General.

What a controller shortcut changes, such as the volume or a minute's skip,
shows for a moment in a small message above where the control bar sits.

### Moving the screen and panels

Point at a panel or a flat screen, hold the grip, move your hand, and let go
where you want it. Either hand works.

| To do this | Do this |
|---|---|
| Move it sideways, up or down | Hold the grip and move your hand |
| Swing it round you, tilted to face you | Hold the grip and the trigger, and move your hand |
| Push it away or bring it closer | While you hold it, push that hand's thumbstick forward or back |
| Make a flat screen bigger or smaller | Point at one of its corners until a bracket shows there, hold the grip and move your hand |
| Put everything back where it started | Press **Put back** on the adjust panel's **Position** tab, or in Settings › Video position |

To move or resize a flat screen, show the controls first: pull the trigger on
empty space. You can then hold the screen anywhere that isn't a panel. With
the controls hidden, only the grip and trigger together move it.

Some things move together:

| What you hold | What moves |
|---|---|
| A flat screen | The screen. The control bar and adjust panel follow it sideways and when it tilts, but stay where they are when it goes straight up or down |
| A 180° or 360° video | The picture turns round you, with the grip and trigger only. The panels stay where they are |
| A [cinema](#cinema) | The whole cinema turns round you, with the grip and trigger only |
| The control bar | The bar and the adjust panel |
| The adjust panel, the browse panel or the performance overlay | Only that panel |
| The keyboard | The panel you are typing in, and the keyboard with it |

Hand tracking can't move things: use a controller, or a
[mouse](#bluetooth-and-usb-devices).

### Recentering

Recentering brings the video and the panels to where you are looking. Do any
of these:

- Hold the Steam button, as in any game.
- Squeeze both grips together.
- Press Menu / View on the left controller.

A flat screen and the browse panel come back straight in front of you, even
if you had moved them. The control bar and adjust panel keep the place you
gave them beside the screen, and a 180° or 360° picture keeps its turn.

If you are looking well up or down, as when lying back, the picture comes to
where you look. A small glance up or down doesn't count, so when you sit up
the screen comes back level.

### What stays where you put it

| What you moved | How long it stays |
|---|---|
| A panel | For every video, until you move it again or press **Put back**. Recentering also brings back the browse panel |
| A flat screen's size, height and distance | Until the video closes, or each time you play it if you press **Save for this video** on the adjust panel |
| A 180° or 360° picture's turn, tilt and zoom | The same |
| Which way a flat screen is turned or tilted | Until you recenter or the video closes |

Videos you haven't saved a place for start as set in Settings › Video
position. To undo what you did to the picture and leave the panels alone,
press the left thumbstick.

### Watching lying down

Lie back, look where you want the picture, and hold the Steam button to
recenter: it comes up to where you look. Or turn on **Screen follows you**
(the bed button on the control bar, or Settings › General): a flat video
and the menus then follow your head and stay in front of you as you turn,
lie back or roll onto your side. 180° and 360° videos don't follow, since
you look around those. For stereo 180° and fisheye videos,
[Comfort focus](#comfort-focus) keeps close things from doubling when you
watch lying down.

### Chapters and bookmarks

The adjust panel's **Chapters** tab lists the video's chapters and your
bookmarks (**Bookmark** on the control bar, or grip + A on the right
controller, adds one where you are), each with a button to go there;
grip + X and grip + Y step through them. Your bookmarks also have a button
to remove them. Pressing Bookmark within a second of one you already have
adds no other: it says "Already bookmarked here".

To repeat part of a video, open the **Chapters** tab and press **Start
here** and **End here**, under **Loop a part**, as those moments play: the
video goes back to the start each time it reaches the end, and a line under
the seek bar shows the part. With only one of them marked, the part begins
at the video's beginning or lasts to its end. Press either again to move
it. Seek past the part to watch on from there, back into it to repeat it
again, and press ✕ to stop. The part is forgotten when the video closes.

### One frame at a time

To stop on an exact moment, hold the right grip and push the thumbstick
left or right: the video pauses and goes one frame back or forward, and
keeps stepping while you hold it. **Frame by frame** on the adjust panel's
**Chapters** tab has a button for each direction, and a keyboard has
`Ctrl + ←` and `Ctrl + →`.

### Skipping intros, recaps and credits

Where Jellyfin, Emby or Plex marks a video's intro, recap or credits,
**Skip intro**, **Skip recap** or **Skip credits** shows above the right
end of the control bar while they play, with the controls hidden too;
pressing it jumps to their end. The server finds them: Jellyfin (10.10 or
later) with a plugin such as Intro Skipper, Plex with Plex Pass. Only
Jellyfin marks recaps.

**Skip intros automatically** in Settings › Playback skips an intro as soon
as the video gets to it, with nothing to press. Go back into it and it
plays, with **Skip intro** there again. Recaps and credits keep their
buttons.

In the last credits of an episode followed in
[Up next](#up-next-and-playlists) by the series' next episode, a card shows
that episode and the server's picture of it instead, with **Play now** and
**Hide**. With Autoplay on it counts down and plays it once the credits have
run 10 seconds. **Hide** keeps you in the credits; Autoplay then plays it when
the video ends.

### Changing the controls

Every button and thumbstick direction above can be changed in Settings ›
Controller: point at a button, pull the trigger and pick an action.
**Grip + press** above the controllers shows what each does with that
controller's grip held, and changes it there; one left at **Same as press**
does what it does without the grip. **Reset to defaults** puts this layout
back. For example, to zoom with the right thumbstick, set the right
controller's thumbstick **↑↓ Up / down** (or **Grip + ↑↓**) to Zoom, or to
click with a bumper, set it to **Click**: it then does all the trigger
does, dragging included, and the trigger still works. The trigger, a grip on
a panel or flat screen, grip + trigger, the thumbstick while you hold
something, both grips, menu paging and slider steps are fixed.

Two of the actions have no button to begin with. **Next audio track** plays
the video's audio tracks in turn and names each. **Add a star** gives the
video one star more with each press, and none after five.

### Bluetooth and USB devices

Pair a Bluetooth keyboard, mouse, trackpad or media remote in **Steam
Settings › Bluetooth** (USB keyboards and wireless dongles work too).
FramePlayerX picks it up right away, even if it connects or wakes from
sleep while a video is playing.

**Settings › Bluetooth and USB** shows what is connected, sets
the mouse's **Pointer speed**, **Scroll wheel over video** (**Volume** to
begin with, or **Zoom**, **Seek** or **Nothing**; pointing at a menu always
scrolls that menu) and **Natural scrolling**, and lets you change any
shortcut: press **Add key** beside an action, then press a key (with Shift,
Ctrl or Alt if you like) or a mouse button; press a chip's **×** to remove
it, or **Reset to defaults** to put them all back.

To begin with:

| Shortcut | What it does |
|---|---|
| `Space`, `K` or Media Play | Play / pause |
| `←` / `→`, or `J` / `L` | Seek back / forward (uses Thumbstick seek; hold to repeat) |
| `Ctrl + ←` / `Ctrl + →` | One frame back / forward (hold to repeat) |
| `Shift + ←` / `Shift + →`, or `,` / `.` | Back / forward 1 minute |
| `<` / `>` (`Shift + ,` / `Shift + .`) | Slower / faster playback (`0.5×` to `2×`) |
| `P` / `N`, or Media Previous / Next | Previous / next video |
| `[` / `]`, or `PgUp` / `PgDn` | Previous / next chapter or bookmark |
| `B` | Bookmark where you are |
| `G` | Add a star |
| `↑` / `↓` | Volume up / down |
| `M` | Mute |
| `C` | Subtitles on / off |
| `Shift + C` | Next audio track |
| `T` | Audio and subtitles panel |
| `Esc`, `Backspace`, Right click or Mouse back | Back |
| `Tab` or `Home` | Browse |
| `H` or Middle click | Show or hide the controls |
| `E` | Adjust panel |
| `X` | Show your room |
| `F` | Screen follows you |
| `R` | Recenter |
| `Z` or `0` | Reset the picture |
| `Q` | Next preset |
| `W` / `S` and `A` / `D` | Tilt and turn the picture |
| `=` / `-` | Zoom in / out |
| `Shift + ↑` / `Shift + ↓` | Raise or lower yourself, or a flat screen |
| Mouse left click | Click; on empty space, show or hide the controls; drag on empty space to move a flat screen round you and up or down, or turn a 180° or 360° picture |
| `Alt + left drag` | Drag a panel to move it; on empty space, swing a flat screen round you |

Moving or clicking a VR controller switches back to that controller's ray at
once; nudging the mouse brings the mouse dot back.

### Typing

Text fields bring up a keyboard below the panel you type in, and a click in
the text puts the cursor there. The eye in a password field shows what you
typed; a password saved earlier is never shown, only replaced. **#+=**
switches it to symbols (`! # $ % ( ) [ ] { }` and the rest) and **abc**
back.

The keyboard is in the app's language: **Settings › General › Keyboard**
picks another. Hold a letter for its accents, then let go over the one you
want, or press it. In German, French, Chinese and Japanese, **EN** switches
to the English keyboard, and the key in its place switches back.

- **Simplified Chinese** types in Pinyin and **Traditional Chinese** in
  Zhuyin. The characters your typing may stand for show over the keys: press
  one, or the space bar for the lit one.
- **Japanese** types in Latin letters. The space bar (**変換**) turns the
  kana into words to choose from, and Enter types what shows.
- In fields for an address, a user name or a password, all three start on
  the English keyboard.

**Paste** types what you copied last, in FramePlayerX or in another app on
the headset such as Steam's browser: an address, a password or an API key.
Keep the other app open until you have pasted, as closing it can take the
copied text with it.

The Chinese and Japanese keyboards use the input methods SteamOS has for
Steam's own keyboard; on a system without them, the keyboard is in English.
The Japanese one remembers the words you choose, on the headset (`~/.anthy`).

While a Bluetooth or USB keyboard is connected, the floating keyboard
stays hidden behind a **Show keyboard** button, which brings it up for that
field, and typing goes straight into the field, without setting off
single-key playback shortcuts. It types in the layout chosen in Desktop
Mode, dead keys included (´ then e types é), and `Esc` leaves the field.
`Ctrl + C`, `Ctrl + X` and `Ctrl + V` copy, cut and paste, and `Ctrl + A`
selects everything in the field. A password can be pasted but not copied.

With the Chinese or Japanese keyboard set, a connected one types those too,
with the suggestions beside **Show keyboard**. The space bar and the number
keys pick one (in Zhuyin, press `↓` first, as its letters are on the number
keys), `PgUp` and `PgDn` turn the page, `Esc` clears what you were typing,
and `Ctrl + Space` switches to English and back.

You can also type on your phone through the [web remote](#remote-control).

### Hands-free navigation

To use FramePlayerX without a controller, press the hands-free key (a person
in a frame) in the library's top bar, beside **Room**, and put the controllers
down; press it again, or rest the dot on it, to turn it off. A dot then shows
where your head points: rest it on a button, a card or a spot on a slider
until the ring round it fills, and that is pressed, as the trigger would press
it. The ring fills only while your head is still, so the dot passing over
things presses nothing. **Hold time** in Settings › Controller sets how long
that takes (0.75 s to start with). Once something is pressed, nothing else is
until you look away from it, so what opens in its place isn't pressed too; to
press the same button again, look off it and back.

What doesn't fit scrolls with keys just outside a panel's right edge: up and
down beside a page, and back and on level with each row of pictures, each
moving it by most of what shows. While a video plays the control bar hides as
usual: look down to where it was and **Show controls** appears there, with the
dot; rest the dot on it to bring the bar back. Both stay out of sight while you
watch.

The screen and the menus stay where they are, since you couldn't point at
them if they followed your head: **Screen follows you** is off, and on the
control bar **Recenter** takes the bed button's place. FramePlayerX also
starts facing where you look, so lying down the menus come up where you
can reach them. Move or press a controller and it works at once; the dot
comes back once both controllers have been left still for 3 seconds.

## Passthrough videos

The adjust panel's **Passthrough** tab (the sliders button on the control
bar, then the glasses tab) makes part of a video see-through so your room
shows behind it. The **Room** button (the armchair) on the bar shows your
room around a flat video's screen; on a side-by-side 180° or fisheye
video it turns the video's own mask on and off.

If your room is too bright for dark scenes, **Dim your room** makes it darker
round a flat video while it plays, down to black at 100%, and it comes back
when you pause. It's in Settings › **Passthrough**, and at the top of the
adjust panel's Passthrough tab while your room shows, and holds for every
video. Your room isn't dimmed behind a video whose background is taken out, by
its own mask or a chroma key.

### Videos with their own mask (`_alpha`)

Many passthrough videos carry a see-through mask inside the
picture, and their names end in `_alpha` (for example
`Scene_4096p_FISHEYE190_alpha.mp4`). FramePlayerX reads the mask by itself:
only the people stay and the room shows around them, with nothing to set.
A HereSphere API can say it of a file whose name doesn't. For any other
(renamed, or named by a server), press **Room** on the control bar, or turn on
**Use the video's mask** in the Passthrough tab; either is remembered for that
file. Only side-by-side videos can carry a mask.

A few newer videos have a mask in two layers, a part of the body kept apart
in the second so that it can be hidden. Both show; turn off **Show the
mask's second layer** in the Passthrough tab to hide that part, which is
remembered for the video. On other videos the switch changes nothing.

If a thin line of the old background stays round the people, **Edge trim**
in the Passthrough tab pulls the edge of what is kept inwards, by up to 10 of
the video's pixels. Use as little as takes the line off: more thins fingers
and hair.

### Green and blue screens (chroma key)

Videos filmed against a green or blue screen can show your room instead of
the screen: turn on **Remove the background**.

For a video without its own mask and with no Passthrough settings of its own
yet, the colour to remove is found in the video itself, usually a second or
two after it starts playing. It comes from a frame in the middle of the video,
so a studio's intro doesn't decide it, and is used at full strength like the
one-tap colours. The Colour row then says "Found in this video". Until then,
or if no screen colour is found in that frame, the colour from **Settings ›
Passthrough** is used.

To use another colour, pick green screen, blue screen or magenta, or set one
with the red/green/blue sliders; that replaces the found one.
**Similarity** sets how close a colour must be to disappear, **Edge softness**
feathers the cut, **Spill removal** takes the screen's tint off hair and
edges, and **Edge trim** pulls the cut inwards, to take off a thin green line
that is left. A keyed video turns passthrough on by itself, whatever its
format. A video a HereSphere API says was filmed for it starts keyed, with the
server's colour when it gives one.

**Settings › Passthrough** sets this for every video. To change one video,
open the adjust panel's **Passthrough** tab while it plays: changing anything
there gives that video its own settings (save them like any other
adjustment), and turning **Own settings for this video** off makes it follow
Settings again.

## Haptics

Haptics are off until you turn on **Settings › General › Haptic devices**.
Until then FramePlayerX shows nothing about them and loads no scripts.

Scripts (`.funscript`, including multi-axis `video.surge.funscript` etc.) are
found next to the video, in `~/.local/share/frameplayerx/Interactive`
(Settings › Haptics shows it), or supplied by the server. Add a device in
**Settings › Haptics**: Intiface Central, TCode devices (OSR2/SR6 over USB
serial, TCP or UDP), or The Handy (connection key). The seek bar shows the
script's intensity.

**Timing offset** moves the strokes up to half a second earlier or later,
**Speed limit** keeps them from going faster than you want, and **Strokes as
vibration** is for devices that only vibrate. The adjust panel's **Haptics**
tab has the timing too, with how far the strokes go at either end and a switch
that turns them round. All of these hold for every video.

## Remote control

With **Settings › Remote control › Phone and browser remote** on, your phone
controls the video playing in the headset: play and pause, skipping, seeking
(the bar splits at chapters and bookmarks), previous and next in Up next,
volume and mute, audio and subtitles, speed, Recenter and closing the video.
**Up next** lists what plays in turn (tap one to play it), with its **Loop**;
**Loop video** and **Autoplay** are the switches beside it, the same ones as
on the headset. The field at the bottom types into the headset, into whichever
field is open there. To pair a phone, open the address that tab shows (such as
`192.168.1.20:8790`) in the phone's browser and enter the 6-digit code under
it; the phone stays paired. A code pairs one phone, and stops working ten
minutes after the tab last showed it. After five wrong codes pairing stops
until you press **New pairing code**. **Unpair all phones** makes every paired
phone pair again.

The **DeoVR remote API** (port 23554) works with apps that speak DeoVR's
protocol, without pairing. Both only answer devices on your local network.
The phone's page is in the headset's language, and changes with it.

## Language

FramePlayerX comes in English, German, Spanish, French, Polish, Japanese,
and Simplified and Traditional Chinese. **Settings › General › Language**
starts on **Automatic**, which follows the language Steam is set to
(English when Steam's isn't one of these); choose one to keep it whatever
Steam's is. The on-screen keyboard follows it ([Typing](#typing)), and so
can [subtitles](#subtitles) and audio.
Server names, titles and other text from your servers show as they come.

The translations started as machine drafts, so some wording is likely to be
wrong or awkward. To correct it, open
[Codeberg Translate](https://translate.codeberg.org/projects/frameplayerx/),
sign in with a Codeberg account, pick a language and edit its messages; no Git
is needed. A note beside each message says where it shows, and "Short" marks a
button, chip or tab, which should stay about as long as the English. To report
a mistake without correcting it, open a
[Translation problem](https://github.com/remotesojourner/frameplayerx/issues/new?template=translation.yml)
issue with the language, where it shows and the wording you'd expect.

## Troubleshooting

- When a video stutters, turn on Settings › General › **Performance
  overlay**. It starts to your left. Squeeze a grip on it to move it, and it
  stays where you leave it, next time too. Amber marks trouble.
  - **Display**: frames drawn against the display's rate, and how long the
    app's work on each one typically takes. Low means the headset can't draw
    fast enough.
  - **Video**: frames shown against the film's own rate, and frames dropped
    and stalls since it opened.
  - **Decoder**: hardware or software, and the format.
  - **Buffer**: seconds of video read ahead, against how many it's aiming for.
    Falling means the source isn't keeping up.
  - **Network**: how fast data is arriving, and how many requests have failed.
    With a full buffer it only reads what the film uses, or nothing, so that
    isn't your connection's limit.
  - **Last skip**: how long the last skip took to show a picture, and how long
    its first read of the file took. It says **Opened** until you skip.
  - **CPU** and **GPU**: how busy and how hot they are, amber when the headset
    is slowing them for heat, and the GPU's clock.
  - **Memory**: how much is in use.

  Without a video open, it shows only Display, CPU, GPU and Memory.
- After a crash, the next start asks whether to send a crash report to
  FramePlayerX's developers, as a private issue on GitHub. It contains the
  versions of FramePlayerX and the headset's system, what went wrong, and
  the log of that session with the names of your videos, files and folders,
  your servers' addresses and any password replaced by placeholders such as
  `<video 1>`. **Show the report** shows exactly what would be sent;
  nothing is sent unless you choose **Send report**.
- For help, or to report a problem yourself, **Settings › About** starts
  with links to FramePlayerX's website, this guide, its Discord server, its
  GitHub page, its issue form and its GitHub Sponsors page. A link opens in
  Steam's browser; the address on it works on a phone or a computer too.
- To report a problem, press **Send diagnostics** in **Settings › About**
  first and write what went wrong. It goes the same way as a crash report,
  with the same names replaced, and holds what you wrote, the versions,
  what the open video's decoder was doing, your settings, the kinds of
  sources you have, and the log of this session and the end of the one
  before. Send it before restarting FramePlayerX if it froze. It gives you
  a reference such as D-142: give it in the issue form (choose Bug report)
  or on Discord, so the developers can find your diagnostics.
- Log: `~/.local/share/frameplayerx/frameplayerx.log`; the run before is kept
  as `frameplayerx.log.old` (the one to send after a freeze or crash, once
  FramePlayerX has been started again)
- Settings: `~/.config/frameplayerx/settings.json` (delete to reset)
- Network source passwords: `~/.config/frameplayerx/sources.json`
  (readable only by you)
- "Is SteamVR running?": FramePlayerX needs the headset's OpenXR runtime;
  start it from the Steam library, not a desktop terminal.
- "… has signed this headset out": a Jellyfin server ends a Quick
  Connect sign-in when the account's password changes or the device is
  signed out on the server. Pair again: the pencil next to the source under
  **Sources**, *Clear* next to Quick Connect, then *Get pairing code*.
