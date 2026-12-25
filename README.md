<div align="center">

<img src="assets/logo.svg" alt="FramePlayerX Logo" width="160" />

# FramePlayerX

[![Stars](https://img.shields.io/github/stars/remotesojourner/frameplayerx?style=for-the-badge&label=stars&color=D6A102)](https://github.com/remotesojourner/frameplayerx/stargazers)
[![Downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fframeplayerx.org.uk%2Fupdates%2Fdownloads-badge&style=for-the-badge&cacheSeconds=1800)](https://github.com/remotesojourner/frameplayerx/releases)
[![Latest Release](https://img.shields.io/github/v/release/remotesojourner/frameplayerx?sort=semver&style=for-the-badge&label=release&color=5DA3A6)](https://github.com/remotesojourner/frameplayerx/releases/latest)
[![Latest Beta](https://img.shields.io/github/v/release/remotesojourner/frameplayerx?include_prereleases&sort=date&style=for-the-badge&label=beta&color=8B6BB7)](https://github.com/remotesojourner/frameplayerx/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/remotesojourner/frameplayerx/ci.yml?branch=main&event=push&style=for-the-badge&label=build)](https://github.com/remotesojourner/frameplayerx/actions/workflows/ci.yml)

[![GitHub Sponsors](https://img.shields.io/badge/sponsor-30363D?style=for-the-badge&logo=GitHub-Sponsors&logoColor=EA4AAA)](https://github.com/sponsors/remotesojourner)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-F16061?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/remotesojourner)

A VR video player for the Valve Steam Frame. It plays flat, 180°, 360° and fisheye videos, in 2D or 3D, from the headset, a microSD card, a USB drive or a media server. It runs natively on the headset and plays 8K video smoothly with the display at 120 Hz.

<a href="https://frameplayerx.org.uk/"><img src="assets/website-button.svg" alt="Website: frameplayerx.org.uk" width="220" /></a>&nbsp;&nbsp;
<a href="https://discord.gg/tDZRuZDY7d"><img src="assets/discord-button.svg" alt="Discord: join the server" width="220" /></a>

</div>

---

## Features

- **Video formats**: flat, 180°, 360° and fisheye videos in 2D or 3D, 3D Blu-rays, MV-HEVC 3D films and spatial video, and interlaced video, in MP4, MKV, Windows Media and most other files, detected automatically
- **Hardware decoding**: HEVC and H.264 up to 8K, and AV1 on SteamOS 0.5.10 and later, on the Frame's own video decoder
- **Performance**: foveated rendering that follows your eyes keeps 8K 10-bit video at full frame rate, a picture that hasn't changed isn't drawn again, and the CPU stays almost idle
- **HDR**: HDR10, HLG and Dolby Vision videos fitted to the Frame's screen
- **Cinema**: a full-size cinema for flat videos, with house lights that dim as the film starts, a cosy den high over Manhattan at night or a picnic blanket at an open-air screening under the stars
- **Your videos**: on the headset, a microSD card or a USB drive, network shares, Jellyfin, Emby, Plex and any server with a DeoVR feed or HereSphere API, browsed as pictures, lists or folders, with a film's trailers and extras beside it and downloads to watch offline
- **Watch history, Up next and playlists**: carry on where you left off, even after a file is renamed or moved or your server gets a better copy, skip intros, recaps and credits and go on to a series' next episode from Jellyfin, Emby or Plex, queue videos, keep playlists from any source and play the ones on Jellyfin, Emby or Plex
- **Audio and subtitles**: every audio, subtitle and video track a file has, side by side in the player, starting in the audio language you choose, with 5.1 and 7.1 sound from speakers that stay in place around you, voices brought forward and loud scenes softened if you like; subtitles from a file (Blu-ray SUP pictures too) or found on OpenSubtitles, ASS subtitles in their own fonts, colours and places on the picture, and sound or subtitles moved earlier or later to match the picture
- **Adjustments**: position, depth, exposure and colours, and comfort focus for each video, 3D videos shown in 2D if you prefer, and a screen that follows you lying down
- **Passthrough**: your room around a flat screen, dimmed as much as you like, around the people in passthrough videos, and behind green or blue screens
- **Controls**: use the controllers, a Bluetooth or USB keyboard, mouse or media remote, your phone, or go hands-free, and choose what each button and key does
- **Languages**: the interface, the on-screen keyboard and the phone remote in eight languages, with suggestions as you type in Chinese and Japanese
- **No FramePlayerX account or tracking**: it connects only to the servers and services you set up or use, and to check for updates

Every feature, in more detail, is on the website's [Features page](https://frameplayerx.org.uk/features).

---

## Requirements

| Requirement | Notes |
|---|---|
| Valve Steam Frame | Developer Mode only to install with Frame Control or a PC |
| A PC (Windows, macOS or Linux) | Optional: only to install from a PC |
| Media server | Optional: Jellyfin, Emby or Plex, a DeoVR feed or HereSphere API, a NAS share, an SFTP server, WebDAV or DLNA |

---

## Quick Start

<p align="center">
  <a href="https://github.com/remotesojourner/frameplayerx/releases/latest/download/Install-FramePlayerX.desktop"><img src="assets/install-button.svg" alt="Install in Desktop Mode" width="240" /></a>
  <a href="https://frameplayerx.org.uk/frame-control"><img src="assets/frame-control-button.svg" alt="Install with Frame Control" width="240" /></a>
</p>

1. **Install FramePlayerX** with one of the buttons above, or from a terminal:

   - **Desktop Mode, on the headset**: open this page in the headset's browser and press **Desktop Mode** to download the installer. Open `Install-FramePlayerX.desktop` from your Downloads folder and confirm when Desktop Mode asks whether to trust it. A terminal window opens, installs the latest release and adds FramePlayerX to your Steam library. It may ask to close Steam for a moment; the app then shows up in Gaming Mode. To skip the download, open Konsole and paste this instead:

     ```bash
     curl -fsSL https://frameplayerx.org.uk/install.sh | bash
     ```

   - **Frame Control from a PC**: turn on Developer Mode (Steam Settings › System › Developer Mode) and pair the headset once with [Frame Control](https://github.com/saphid/frame-control). Then press its button in your PC's browser and it installs the latest release on the headset.

   - **`frameplayerx-install`, from a PC's terminal**: turn on Developer Mode, download `frameplayerx-install` for your PC from the [release page](https://github.com/remotesojourner/frameplayerx/releases/latest), then:

     ```bash
     frameplayerx-install pair 192.168.0.68    # once, with the headset's IP address
     frameplayerx-install                      # installs the latest release
     ```

     For `pair`, open Steam Settings › Developer › Pair new host on the headset and keep it showing.

2. **Start it** from the Steam library on the headset. Browse the headset and its cards under **On this device**, and add a library of a folder, or a media server, under **Sources › Add source**.

To update later, open **Settings › Updates** and press **Download and install** when a new version is listed, then **Restart now**. To remove it again, see [Uninstall](docs/USER-GUIDE.md#uninstall) in the user guide.

---

## Documentation

| Guide | What's in it |
|---|---|
| [User guide](docs/USER-GUIDE.md), also [on the website](https://frameplayerx.org.uk/guide) | Installing, updating and uninstalling, sources, browsing and playlists, video formats and adjustments, subtitles, hardware decoding, display settings, controls, passthrough, haptics, remote control and troubleshooting |
| [Development](docs/DEVELOPMENT.md) | Building and testing, how the code is organised, running without a headset (Monado and the preview harness), and releasing |
| [Contributing](CONTRIBUTING.md) | What to do before opening a pull request, what it has to say and how to test it |

---

## Help translate

FramePlayerX comes in English, German, Spanish, French, Polish, Japanese, and Simplified and Traditional Chinese. All but English started as machine drafts, so some wording is likely to be wrong or awkward, and corrections are welcome.

- **Correct or translate** on [Codeberg Translate](https://translate.codeberg.org/projects/frameplayerx/), Codeberg's Weblate. No Git needed: sign in with a Codeberg account, pick a language and edit its messages. A note beside each message says where it shows; "Short" marks a button, chip or tab, which should stay about as long as the English. Changes come back to this repository as pull requests.
- **Report a mistake** without translating: open a [Translation problem](https://github.com/remotesojourner/frameplayerx/issues/new?template=translation.yml) issue with the language, where it shows and the wording you'd expect.
- **Add a language**: start it on Codeberg Translate, or ask in an issue. Right-to-left languages (Arabic, Hebrew) and scripts that need shaping (Thai, Hindi and other Indic scripts) can't be shown in the interface yet.

---

## Technology Stack

| Component | Technology |
|---|---|
| Language | Rust |
| VR | OpenXR, talking to the runtime directly (no Khronos loader) |
| Graphics | Vulkan through [ash](https://github.com/ash-rs/ash); the projections are drawn per pixel in a shader, straight from the decoder's buffers, foveated through variable-rate shading guided by eye tracking, and not drawn again while nothing in them changes |
| Interface | [egui](https://github.com/emilk/egui) panels in VR, with the [Inter](https://rsms.me/inter/) font and [Phosphor](https://phosphoricons.com/) icons; subtitle text set by [cosmic-text](https://github.com/pop-os/cosmic-text), ASS subtitles drawn by [libass](https://github.com/libass/libass), and Chinese and Japanese typed through the input methods SteamOS comes with (IBus) |
| Video | [FFmpeg](https://ffmpeg.org/) 7.1 for demuxing and software decoding, the Frame's V4L2 hardware decoder (H.264, 8- and 10-bit HEVC, and 8- and 10-bit AV1 on SteamOS 0.5.10+), [dav1d](https://code.videolan.org/videolan/dav1d) for software AV1 fallback |
| Audio | ALSA, or PulseAudio's client library for an output you pick, both into PipeWire |
| Storage | SQLite (videos, watch history, adjustments), JSON settings |
| Builds | `cargo zigbuild` for Linux ARM64 against glibc 2.28 |

---

## License

FramePlayerX is licensed under the [Apache License, Version 2.0](LICENSE). It's a modified version of FramePlayer by yellkell; see [NOTICE](NOTICE). Bundled third-party libraries and fonts keep their own licences, and the controller pictures are renders of Valve's Steam Frame controller models; see [packaging/licenses](packaging/licenses/THIRD-PARTY.txt).

FramePlayerX is an independent project, not affiliated with or endorsed by Valve. Steam and Steam Frame are trademarks of Valve Corporation.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in FramePlayerX by you shall be licensed under the Apache License, Version 2.0, without any additional terms or conditions.

---

## Credits

FramePlayerX began as a fork of [FramePlayer](https://github.com/yellkell/frameplayer) by [yellkell](https://github.com/yellkell), who created the original player and released it as open source. Thank you, yellkell, for the work this project is built on.

### Acknowledgements

- Reading hardware-decoded frames straight from the decoder's buffers, without copying them, follows [VideoFrameVR](https://github.com/seaweeduk/VideoFrameVR)'s approach ([#122](https://github.com/remotesojourner/frameplayerx/pull/122)), and it documented how passthrough masks with two layers are stored
- How virtual surround reaches each ear comes from the [SADIE II database](https://www.york.ac.uk/sadie-project/database.html) (University of York, Apache 2.0)
- HDR tone mapping is modelled on [mpv](https://mpv.io)'s: the BT.2390 curve, fitted to each scene's measured peak
- [Frame Control](https://github.com/saphid/frame-control) by saphid installs FramePlayerX from a PC, and FramePlayerX's install links follow its format
- The DeoVR remote API, the DeoVR feed and the HereSphere API come from those players; FramePlayerX implements them so the servers and phone apps made for them work with it
- [FFmpeg](https://ffmpeg.org) and [dav1d](https://code.videolan.org/videolan/dav1d) decode the video, and the libraries and fonts in [Technology Stack](#technology-stack) do much of the rest. FramePlayerX uses code of FFmpeg licensed under the LGPL 2.1 or later; where to download its source, and every bundled component with its licence, is in [packaging/licenses](packaging/licenses/THIRD-PARTY.txt)
- The den's sofa is [Couch Sofa](https://sketchfab.com/3d-models/couch-sofa-4c21287f43c24e91a79f983dab90f771) by [Pixion](https://sketchfab.com/pixion), its coat is [Wool Coat](https://sketchfab.com/3d-models/wool-coat-216b5f7332b5475099c930c29acf9f37) by [3DECraft](https://sketchfab.com/3DECraft) and its hat and scarf are from [Hanger with hat and scarf](https://sketchfab.com/3d-models/hanger-with-hat-and-scarf-fed658f0bdca4f6c9aca90d42522fa11) by [Farkhad](https://sketchfab.com/farik2311), all licensed under [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/); the city through its window is [Carol M. Highsmith](https://www.loc.gov/pictures/item/2011636102/)'s photograph of Midtown Manhattan at night (Library of Congress, public domain); the photographs on its wall are Alfred Stieglitz's *The Flatiron* and *The Street, Fifth Avenue* ([Art Institute of Chicago](https://www.artic.edu/), CC0); and the rest of its furniture, its plants and the dawn in its print are from [Poly Haven](https://polyhaven.com/) and its floor, walls, rug and marble from [ambientCG](https://ambientcg.com/), all CC0
- The park's picnic things and the photograph its far trees are cut out of are from [Poly Haven](https://polyhaven.com/) and its grass from [ambientCG](https://ambientcg.com/), all CC0; its food van is lettered in [Limelight](https://fonts.google.com/specimen/Limelight) and [Amatic SC](https://fonts.google.com/specimen/Amatic+SC) (OFL)
- The Luxe cinema's recliners are [Recliner Brown_Leather](https://sketchfab.com/3d-models/recliner-brown-leather-4e3e06cf74fe48c8b7472a3549f6b5d2) by [Puneet Sharma](https://sketchfab.com/Eshi_Nito), licensed under [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/)
- The videos in the screenshots are [a ride through the Alps](https://www.youtube.com/watch?v=57bicze2rFU) by ImRidingNow ([CC BY](https://creativecommons.org/licenses/by/3.0/), cut and turned); [Sintel](https://durian.blender.org/), [Big Buck Bunny](https://peach.blender.org/) and [Tears of Steel](https://mango.blender.org/) (CC BY 3.0), [Spring](https://studio.blender.org/films/spring/) and [Cosmos Laundromat](https://studio.blender.org/films/cosmos-laundromat/) (CC BY 4.0), © Blender Foundation; and panoramas from [Poly Haven](https://polyhaven.com/) (CC0)

### Players that inspired FramePlayerX

Thanks to the developers of these players for showing what the Steam Frame can do. FramePlayerX is written independently, but their work spurred us on, and they're well worth a try:

- [MatineeVR](https://embedding-shapes.itch.io/matineevr) by embedding-shapes
- [VideoFrameVR](https://github.com/seaweeduk/VideoFrameVR) by seaweeduk

---

## FAQ

### Does it run on other headsets?

No. FramePlayerX is built only for the Steam Frame, so it can use the Frame's decoder, controllers and runtime directly instead of carrying everything a cross-platform player needs.

---

### Which videos play best?

HEVC (H.265, MV-HEVC 3D included), H.264, and AV1 (on SteamOS 0.5.10 and later): the Frame's hardware decoder plays them smoothly up to 8K. The Frame has no hardware decoder for 4:2:2 video (or AV1 on earlier SteamOS versions), so those play on the CPU, which can fall behind at VR sizes; a pill on the control bar shows when a video plays this way. Converted once to HEVC on a PC, they play as smoothly as the rest; the [user guide](docs/USER-GUIDE.md#hardware-decoding) has the commands.

---

### Does it work with my media server or NAS?

Yes, if it offers one of these: Jellyfin (sign in with Quick Connect or a password), Emby (a password), Plex (sign in with a linking code or an access token), a DeoVR feed or HereSphere API, SMB, SFTP, NFS, WebDAV or DLNA. Add it under Sources › Add source.

---

### Will it be released on Steam?

Not for now. I develop FramePlayerX for myself in my free time, and I don't see the point in paying Steam's $100 fee to publish it. If donations through [GitHub Sponsors](https://github.com/sponsors/remotesojourner) ever reach that amount, I'll spend them on releasing it on Steam. I don't expect any, though: it's an app built with the help of AI to solve an immediate need of my own. Meanwhile, the installers in [Quick Start](#quick-start) add it to your Steam library like a game.

---

### Why a fork instead of contributing to FramePlayer?

FramePlayer reached Jellyfin, where most of the films I wanted to watch are, only through DLNA, and I wanted to use it directly. It also didn't support half side-by-side videos. I also had a different idea for browsing sources than its library screen, and while FramePlayer focuses on adult videos, I wanted a player for every kind of media. Together that made a different app rather than a few changes to the original.

---

### Do you plan to add new features?

If I come across a new idea or receive a suggestion that fits a VR video player for the Frame, I will consider adding it, but there are no promises: this project exists to solve my own needs first.

---

## Screenshots

| Home | Player |
| :---: | :---: |
| ![Home screen](assets/screenshots/home-watched.png) | ![The control bar over a 360° video](assets/screenshots/player.jpg) |
| **Cinema: the Luxe** | **Cinema: the Classic** |
| ![Leather recliners under neon lights](assets/screenshots/cinema-luxe.jpg) | ![Red velvet seats and wall lamps](assets/screenshots/cinema-classic.jpg) |
| **Cinema: the Den** | **Cinema: the Park** |
| ![A living room high over Manhattan at night](assets/screenshots/cinema-den.jpg) | ![A picnic blanket before an open-air screen under the stars](assets/screenshots/cinema-park.jpg) |
| **Video library** | **Jellyfin server** |
| ![Video library](assets/screenshots/library.png) | ![Jellyfin server](assets/screenshots/jellyfin.png) |
| **Up next queue** | **Controller settings** |
| ![Up next queue](assets/screenshots/up-next.png) | ![Controller settings](assets/screenshots/settings-controller.png) |

---

## A Note on AI

This project was built with extensive help from [Claude Code](https://claude.com/claude-code).
