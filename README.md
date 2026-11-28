# EveryTracker

> [!CAUTION]
> **Pull requests are not accepted and nobody but the author can push to this repository.**
> Changes are welcome as a **fork**, and bugs or ideas as an **issue** — not as a pull request.

![The library, as a cover grid](docs/library.png)

## What it is

EveryTracker is a local-first desktop app for tracking the **games, books, movies and shows** you
own — what you have, how far you got, and how good it was. No account, no sync, no telemetry: your
library is a single SQLite file on your own disk.

## Features

- **Four media types.** Games, books, movies and shows, with anime and TV sharing the show type and
  told apart by a category.
- **Statuses that match the medium.** Games: not played / played / finished / dropped. Books: not
  read / read / finished / dropped. Movies and seasons: not watched / watched / dropped.
- **Shows as seasons and episodes.** A per-season status and a per-episode checklist; ticking the
  last episode marks the season, and the show's status follows its seasons.
- **Ratings and grades.** Whole numbers 1–10, colour-scaled from red at 1 to gold at 10. The grade
  (S, A, B, C, F) is derived, never stored, so nothing can disagree with it.
- **A tier board.** Grade or score rows, filtered by media type, and a **Save as image** button that
  renders the whole board — every row, not just the visible part — with the wordmark in the corner.
- **Covers.** Pick any image; it is scaled to 900px, re-encoded, and stored once even if several
  entries use it.
- **Tags, credits and your own fields.** Text, number, date, yes/no, list and link fields, scoped to
  one media type or all of them, and sortable.
- **Two views.** A cover grid, and a dense list with inline status and rating editing and bulk
  actions.
- **Metadata from the web, optional.** Open Library (books), AniList (anime), Steam (games) and
  TMDB (movies and shows, needs a free key). Search, preview a field-by-field diff, then take only
  what you want.
- **Your data stays yours.** JSON or `.backlog` export (with covers), import that merges instead of
  overwriting, ten rolling backups, and a trash you can restore from.
- **Importers** for Goodreads, Letterboxd, MyAnimeList and AniList exports.

## Install

Every download is on the [releases page](https://github.com/lifelongregret/everytracker/releases).
Builds are **unsigned**; each file has its own `.sha256sum` next to it:

```bash
sha256sum -c EveryTracker_1.0.1_amd64.AppImage.sha256sum
```

### Linux

All Linux builds need WebKitGTK 4.1 on the system:

```bash
# Arch
sudo pacman -S webkit2gtk-4.1

# Debian / Ubuntu
sudo apt install libwebkit2gtk-4.1-0
```

**AppImage** — no installation:

```bash
chmod +x EveryTracker_1.0.1_amd64.AppImage
./EveryTracker_1.0.1_amd64.AppImage
```

**Debian / Ubuntu** — `.deb`:

```bash
sudo apt install ./EveryTracker_1.0.1_amd64.deb
```

**Fedora / openSUSE** — `.rpm`:

```bash
sudo dnf install ./EveryTracker-1.0.1-1.x86_64.rpm
```

**Flatpak** — build and install from the manifest in [`flatpak/`](flatpak):

```bash
flatpak install --user flathub org.gnome.Platform//48 org.gnome.Sdk//48 \
  org.freedesktop.Sdk.Extension.rust-stable//48 org.freedesktop.Sdk.Extension.node22//48

flatpak-builder --user --install --force-clean --share=network \
  --state-dir=.flatpak-builder build-dir \
  flatpak/io.github.lifelongregret.everytracker.yml

flatpak run io.github.lifelongregret.everytracker
```

`--share=network` is needed because the sandbox has no network during a build and both package
managers fetch their dependencies.

### Windows

Run `EveryTracker_1.0.1_x64-setup.exe`. Because the build is unsigned, SmartScreen will warn:
**More info → Run anyway**.

macOS is not supported.

## Build from source

Requirements: Rust (stable, 1.90+), Node 20+ with pnpm, and the Tauri system dependencies.

```bash
# Arch
sudo pacman -S base-devel webkit2gtk-4.1 librsvg libappindicator

# Debian / Ubuntu
sudo apt install build-essential curl wget file libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Then:

```bash
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # build the bundle for this platform
```

Checks, which CI runs on every push:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
pnpm typecheck && pnpm lint && pnpm test
```

## Keyboard shortcuts

| Keys | Action |
|---|---|
| `Mod/⌘+K` | Search the library |
| `Mod/⌘+N` | Add an entry |
| `Mod/⌘+1` | TierList |
| `Mod/⌘+2` | Library |
| `Mod/⌘+3` | Credits |
| `Esc` | Close the open dialog |

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Third-party data providers are credited inside the app's Credits tab, and only when they are
enabled. The app ships with no API keys; a key you add is stored in your operating system's keyring.
