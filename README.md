# EveryTracker

> [!CAUTION]
> **Pull requests are not accepted, if you want to change anything, fork**

## What it is

EveryTracker is a vibecoded app for tracking the media.

## Features

- Track your games, books, movies and shows.
- Rate them 1–10, or with a S-F grade.
- Covers.
- Tier list tab with all your media ranked.
- Your data is kept locally, no need for an account.

## Install

Every download is on the [releases page](https://github.com/lifelongregret/everytracker/releases).
Builds are **unsigned**; each file has its own `.sha256sum` next to it:

```bash
sha256sum -c EveryTracker_1.0.1_amd64.AppImage.sha256sum
```

### Requirements

All Linux builds need WebKitGTK 4.1 on the system:

```bash
# Arch
sudo pacman -S webkit2gtk-4.1

# Debian / Ubuntu
sudo apt install libwebkit2gtk-4.1-0
```
### Windows

Run `EveryTracker_1.0.1_x64-setup.exe`. Because the build is unsigned, SmartScreen will warn:
**More info → Run anyway**.

## Build from source

Requirements: Rust (stable, 1.90+), Node 20+ with pnpm, and the Tauri system dependencies.

```bash
# Arch
sudo pacman -S base-devel webkit2gtk-4.1 librsvg libappindicator

# Debian / Ubuntu
sudo apt install build-essential curl wget file libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

```bash
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # build the bundle for this platform
```
## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Third-party data providers are credited inside the app's Credits tab, and only when they are
enabled. The app ships with no API keys; a key you add is stored in your operating system's keyring.
