# EveryTracker

A local-first desktop app for tracking the **games, books, movies and shows** you own, how far
you got, and how good they were.

No account, no sync, no telemetry. Your library is a single SQLite file on your own disk.

> [!CAUTION]
> **Pull requests are not accepted and nobody but the author can push to this repository.**
> Changes are welcome as a **fork**, and bugs or ideas as an **issue** — not as a pull request.

> **Status: v1.0.0.** Library, entry editor, shows with seasons and episodes, covers, tags, credits,
> custom fields, a tier board you can export as an image, JSON/`.backlog` export and import,
> rolling backups, a trash, metadata from Open Library, AniList, Steam and TMDB, and importers for
> Goodreads, Letterboxd, MyAnimeList and AniList. Builds are unsigned; verify them with the
> published checksums. See [CHANGELOG.md](CHANGELOG.md).

## What it will do

| Area | Behaviour |
|---|---|
| Media types | `game`, `book`, `movie`, `show` (anime and TV are both shows, told apart by a category) |
| Statuses | Per type. Games: not played / played / finished / dropped. Books: not read / read / finished / dropped. Movies and seasons: not watched / watched / dropped |
| Shows | Seasons with a status, plus a per-episode checklist |
| Ratings | Integer 1–10. 1–9 render as `8/10`, 10 renders as `★` |
| Grades | Derived, never stored: **S** = 10, **A** = 9, **B** = 8–7, **C** = 6–4, **F** = 3–1 |
| Views | Library (grid and list), Tier List (by grade or by score), Credits |
| Export | Versioned JSON and a self-contained `.backlog` archive including covers |
| Metadata | Steam, Open Library, AniList, iTunes, TMDB — all optional |

There is deliberately **no activity log, timeline or heatmap**. State lives on the entry itself:
status, rating, progress and optional start/finish dates.

## Building

Requirements:

- Rust (stable) and Node.js 20+ with pnpm
- Linux only: `webkit2gtk-4.1`, plus the usual Tauri build dependencies
  - Arch: `sudo pacman -S webkit2gtk-4.1 base-devel`
  - Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
- macOS: Xcode command line tools
- Windows: MSVC build tools and the Rust MSVC toolchain

```bash
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build a bundle for the current OS
```

Checks:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
pnpm typecheck && pnpm lint && pnpm test
```

## Where the data lives

| OS | Location |
|---|---|
| Linux | `~/.local/share/io.github.lifelongregret.everytracker/` |
| macOS | `~/Library/Application Support/io.github.lifelongregret.everytracker/` |
| Windows | `%APPDATA%\io.github.lifelongregret.everytracker\` |

Inside: `everytracker.db`, `covers/`, `backups/`, `logs/`.

## Architecture

```
src/                  React 19 + TypeScript UI, one `invoke` wrapper in src/lib/ipc.ts
src-tauri/migrations/ append-only SQL migration chain
src-tauri/src/db/     pure Rust + SQLite: no Tauri imports, fully unit tested
src-tauri/src/commands.rs   thin IPC layer
src-tauri/src/paths.rs      the only place that builds filesystem paths
src-tauri/src/error.rs      the only error type crossing IPC
contract/             JSON fixtures that pin the Rust <-> TypeScript contract
```

All provider fetching will happen in Rust, never in the webview: it keeps API keys out of the
JavaScript bundle and sidesteps CORS.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| `Mod/⌘+K` | Search the library |
| `Mod/⌘+N` | Add an entry |
| `Mod/⌘+1` | Tier list |
| `Mod/⌘+2` | Library |
| `Mod/⌘+3` | Credits |
| `Esc` | Close the open dialog |

## Releases

Pushing a tag builds the bundles on Linux, macOS and Windows, writes `SHA256SUMS.txt` and publishes
a release. The builds are **unsigned**, so:

- **Windows** will warn with SmartScreen: *More info → Run anyway*.
- **macOS** will refuse the app: right-click → *Open*, or `xattr -dr com.apple.quarantine /Applications/EveryTracker.app`.

Verify a download before running it:

```bash
sha256sum -c SHA256SUMS.txt      # or: shasum -a 256 -c SHA256SUMS.txt
```

If `SHA256SUMS.txt.asc` is published, the checksum file itself is signed:
`gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Third-party data providers are credited inside the app's Credits tab. The app itself ships with no
API keys; if you add one it is stored in your operating system's keyring.
