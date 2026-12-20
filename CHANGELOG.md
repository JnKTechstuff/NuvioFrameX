# Changelog

Release highlights are listed by version.

## [1.0.4](https://github.com/JnKTechstuff/NuvioFrameX/releases/tag/v1.0.4)

- Paste system clipboard text without requiring it to match a TMDb key first.
- Read KDE's clipboard directly and retry X11 when Wayland clipboard access fails.

## [1.0.3](https://github.com/JnKTechstuff/NuvioFrameX/releases/tag/v1.0.3)

- Read the device's Wayland desktop clipboard when the VR session cannot access the copied TMDb key.

## [1.0.2](https://github.com/JnKTechstuff/NuvioFrameX/releases/tag/v1.0.2)

- Add a TMDb key file import for sessions without clipboard access.
- Record clipboard failure categories without logging clipboard contents.

## [1.0.1](https://github.com/JnKTechstuff/NuvioFrameX/releases/tag/v1.0.1)

- Restore API key paste using the desktop clipboard when available on SteamOS.
- Keep clipboard reads off the VR interface thread and show paste errors.

## [1.0.0](https://github.com/JnKTechstuff/NuvioFrameX/releases/tag/v1.0.0)

The first stable release adds Nuvio browsing and playback to FramePlayerX.
See the [release notes](docs/releases/v1.0.0.md) for features and installation.
