# Changelog

All notable changes to EveryTracker are documented here. The format is loosely based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Milestones end in a `.0` release (0.1.0, 0.2.0 …); fixes inside a milestone are patch bumps.

## [Unreleased]

## [1.9.2] - 2026-11-29

### Fixed

- **A checkout could grow to hundreds of gigabytes.** Cargo never removes old build-script output
  directories, and this crate's `OUT_DIR` holds a copy of the compiled library, so every rebuild
  added one. `pnpm prune` now keeps the newest and deletes the rest (the README explains it);
  `pnpm clean` removes `target/` entirely. Running it on this checkout freed 202 GB.

## [1.9.1] - 2026-11-29

## [1.9.1] - 2026-11-29

### Fixed

- **A backup test had been failing since 1.4.0 without anyone noticing.** It still expected ten
  snapshots to be kept after that line dropped the limit to three, and the local gate had been
  piping `cargo test` into a summary that discarded the exit code. The test now derives its
  expectation from `MAX_BACKUPS`, and the gate checks exit codes.

## [1.9.0] - 2026-11-29

## [1.9.0] - 2026-11-29

### Changed

- **A 2,000-entry library now loads in ~5 ms instead of ~16 ms.** Reading a row looked every
  column up by name, which costs a string comparison per column per row; the columns are now
  selected explicitly and read by position. Measured, not guessed: a new `tests/performance.rs`
  seeds 2,000 entries with seasons and episodes and prints the timings.
- **Database tuning**: WAL with `synchronous = NORMAL`, a 32 MiB page cache, temporary tables in
  memory, and `PRAGMA optimize` after migrations.
- **New indexes** (migration 0002, append-only): `episodes(season_id, watched)` so a watched count is
  index-only, plus composite `entries(deleted_at, …)` indexes for each sort the library offers, and
  `seasons(entry_id, number)`.
- **Cached statements** for the library query and the header counts, so a refresh after an edit is
  not a recompile.

### Removed

- `db::settings` (only the Steam integration used it), the custom-field sort path end to end
  (`EntrySort::Custom`, `EntryFilter::custom_field`, the frontend state), the unused
  `LIST_COLUMNS`, `all_values`, `required_key`, `leading_number`, `restore_file`, an unreachable
  `is_date`, and the `info` colour token.
- The v_entries view keeps its correlated subqueries: a pre-aggregated join measured ~100× slower
  for the detail view, because it pays for every episode in the database even when returning ten
  rows.

## [1.8.0] - 2026-11-29

## [1.8.0] - 2026-11-29

### Removed

- **Steam integration, entirely.** Sign-in, the web session, the library import, the installed-games
  scan, the API key field and all their commands are gone: `steam_auth`, `steam_session` and
  `library_import` are deleted, Settings no longer has a Steam block, and the five `steam_*` commands
  are unregistered.

  Steam has no OAuth path to a library, so every route needed either a publisher key, a scraped
  session or a signed-in webview — and the last of those repeatedly took the process down outside
  Rust, where nothing can be caught. Removing it is the honest outcome.

### Notes

- **Kept**: the Steam _metadata_ provider (title, description, developer, genres, cover when you
  search for a game while adding it) and **SteamGridDB** cover art. Neither is account-linked. Say
  the word if those should go too.

## [1.7.12] - 2026-11-29

## [1.7.12] - 2026-11-29

### Fixed

- **The import held the database lock while it fetched.** All the network work ran inside the
  connection guard, so every other command blocked for minutes. Fetching now happens with no lock
  held, and only the writes take it.
- **A leftover sign-in window is closed when an import starts**, so a live webview and its poll
  thread are not running underneath hundreds of requests.

### Added

- **Progress in the log**: names are reported every 25 resolved and every 25 entries written, so a
  crash shows which phase died even when it leaves no panic file.

## [1.7.11] - 2026-11-29

## [1.7.11] - 2026-11-29

### Fixed

- **Steam kept refusing a session that was clearly signed in.** Steam issues two different
  `steamLoginSecure` cookies — one for `steampowered.com`, one for `steamcommunity.com` — and the app
  was building a single cookie header and sending it to both hosts, so whichever token did not belong
  to the host was rejected. The jar is now stored as `(name, value, domain)` and the header is built
  per host: the store gets the store's token, the community gets its own.
- An unreadable or empty stored session now counts as "not signed in", so the import falls through
  to the key or the local scan instead of failing at the first step.

## [1.7.10] - 2026-11-29

## [1.7.10] - 2026-11-29

### Fixed

- **Sign-in no longer waits five minutes in silence.** If Steam refuses the session four times in a
  row — which is not a timing problem — the sign-in stops and reports why, with the underlying
  reason in the message. The poll now logs at info/warn, so the default dev run shows it too.
- **The app's own HTTP requests honour `HTTPS_PROXY` / `ALL_PROXY`.** The webview follows the
  desktop's proxy settings while these requests did not, and a session can be refused when the login
  and the library call appear to come from different addresses.

## [1.7.9] - 2026-11-29

## [1.7.9] - 2026-11-29

### Fixed

- **"Access Denied" from Steam's edge on the sign-in page.** Steam's Akamai layer refuses
  WebKitGTK's default user agent, so the window now sends a plain desktop Chrome agent, and it opens
  the community login page — the one that sets cookies for both `steamcommunity.com` and
  `steampowered.com` — instead of the store's.

## [1.7.8] - 2026-11-29

## [1.7.8] - 2026-11-29

### Fixed

- **Crash after closing the Steam sign-in window.** The crash file named it exactly: polling a
  destroyed webview for its cookies panics inside Tauri's runtime (`RecvError` from an
  `unwrap`), and a panic aborts the process. The poll now stops the moment the window is closed
  (`CloseRequested` / `Destroyed`), so no cookie is ever asked of a window that is gone.

### Notes

- This was not the import itself: the import does not touch webviews. The abandoned sign-in poll was
  simply still running when the import was pressed.

## [1.7.7] - 2026-11-29

## [1.7.7] - 2026-11-29

### Fixed

- **The app died importing a large Steam library.** The import was a synchronous command, so the
  whole run — hundreds of HTTP requests and hundreds of inserts — happened on the main thread, which
  freezes the window and can take the process down. It now runs on a blocking thread, like every
  other long job.
- Name fetching is gentler: three workers instead of four, and a four minute ceiling so a slow
  network cannot hold the import open indefinitely.

## [1.7.6] - 2026-11-29

## [1.7.6] - 2026-11-29

### Fixed

- **`GetAppList` answers 404 now**, so the fallback that turned owned app ids into names failed
  outright. Steam also accepts only one app id per `appdetails` request. Names are therefore fetched
  from the store a few at a time (four workers, a short pause between calls) and cached in a small
  JSON file next to the database, so a second import needs no network for games it has seen.
  Verified against the live store: `570 → Dota 2`, `1145360 → Hades`.

## [1.7.5] - 2026-11-29

## [1.7.5] - 2026-11-29

### Fixed

- **Sign-in could hang with the Steam window sitting there signed in.** Three causes addressed:
  verification only tried the community XML (a private profile made that fail even though the store
  answered), both cookie scopes set `steamLoginSecure` so two were sent and the server could pick the
  stale one, and the cookie query was narrow enough that some webviews returned nothing. It now tries
  both library endpoints, sends one cookie per name, and merges the whole jar as a fallback.
- Debug logging names what the poll sees (`cookies=N`, and why a session was not accepted) so a stuck
  sign-in can be diagnosed with `RUST_LOG=everytracker_lib=debug`.

## [1.7.4] - 2026-11-29

## [1.7.4] - 2026-11-29

### Fixed

- **Sign-in no longer accepts a cookie Steam will not honour.** The window is polled until a library
  request actually succeeds with the session, so a stale or half-finished login cannot be stored as
  if it worked. Cookies from both steam domains are captured (the store's login cookie plus the
  community copy the XML export needs), and the requests now carry the headers the store's own
  front end sends.

### Notes

- If Steam still refuses, the remaining suspect is the network path: the webview follows the
  desktop's proxy settings, while the app's own requests do not. A proxy setting in the app would
  close that gap — say the word and I will add one.

## [1.7.3] - 2026-11-29

## [1.7.3] - 2026-11-29

### Fixed

- **The runtime-drop crash came back on the import path.** Building the blocking client safely was not
  enough: dropping it is what aborts the process inside an async context, and the Steam session
  requests built and dropped one on the caller's thread. Client, request and drop now all happen on
  one plain thread in both Steam modules, so no blocking client ever touches an async worker.

## [1.7.2] - 2026-11-29

## [1.7.2] - 2026-11-29

### Fixed

- **"error following redirect" on a Steam import.** Steam answers a request it does not recognise
  with a redirect to its login page; the HTTP client followed it and surfaced reqwest's redirect
  error. Redirects are no longer followed for these calls, so a refusal reads as what it is: the
  session was not accepted.
- **The session is now proven during sign-in**, not at import time: the app makes one library
  request before saving the cookie, and refuses to store a session Steam will not answer. A failed
  sign-in says so immediately instead of appearing to work and failing later.
- **The SteamID is read out of the session cookie** (`steamLoginSecure` is `<id>|<token>`), so the
  account is known — and the richer community XML can be tried first — without a separate sign-in.

## [1.7.1] - 2026-11-29

## [1.7.1] - 2026-11-29

### Added

- **Sign out of Steam.** Settings → Steam now shows "signed in as <name>" with a Sign out button.
  It forgets the stored session cookie and account, and loads Steam's own logout page in a hidden
  window so the next sign-in starts from the login form — which is what makes switching between
  several Steam accounts work.
- **The account name is shown and stored** once an import has run, so two accounts are tellable
  apart without reading id numbers.

## [1.7.0] - 2026-11-29

## [1.7.0] - 2026-11-29

### Added

- **A keyless, complete Steam import.** "Sign in with Steam" now opens Steam's own login page in a
  window; once the sign-in finishes, the app keeps that session and "Import library" reads the
  whole owned library the same way the store itself does — names and hours included, no API key.
  If Steam answers with only app ids, the public app list fills the names in (cached for a week).
  Both routes are tried; the local install scan remains the fallback when not signed in.

### Changed

- **The grid button is four tiles**, drawn as an SVG, instead of the `▦` glyph that turned into
  noise at 14px. The list button is three bars for the same reason.
- **Text size is a stepped slider**: 12, 18, 24, 32 — discrete stops, with the scale printed
  underneath.

### Notes

- Steam has no API for this, so the session cookie is read from the app's own webview, the same
  cookie the store's front end uses. It lives in the OS keyring and is never written to the
  database or an export. SteamDB was not used: it has no API, and its terms forbid automated
  access.

## [1.6.0] - 2026-11-29

## [1.6.0] - 2026-11-29

### Changed

- **"Import library" replaces "Import installed games".** One button: with a Steam Web API key it
  imports the whole owned library, without one it imports the games installed on this machine and
  the report says so. The key field is back, inline and optional — the full list is simply not
  reachable from sign-in alone, because Steam's owned-games endpoint is key-only.
- **Text size is a slider**, 12–32px with a live readout, instead of four buttons.
- **Credits shows the version only**; the app description under the title is gone.
- **Adwaita styling throughout.** The palette, button shapes and heights, entry focus rings, dialog
  window and header bar, view switcher tabs, card corners and the slider handle now follow GNOME's
  Adwaita: `#242424` window, `#303030` view, `#3584e4` accent, 6px controls, 12px dialogs, sentence
  case labels.

### Notes

- Cover art during a Steam import is only fetched when a SteamGridDB key exists; otherwise there is
  nothing worth downloading, since Steam's own header image cannot fill a 2:3 card.

## [1.5.1] - 2026-11-29

## [1.5.1] - 2026-11-29

### Fixed

- **Crash on Steam sign-in.** `reqwest::blocking` starts its own runtime, and verification was
  built and dropped on an async worker thread — Rust aborts the process with "Cannot drop a runtime
  in a context where blocking is not allowed". Clients are now always constructed on a plain
  thread, and the verification step runs on a blocking thread, so neither construction nor drop
  happens inside a runtime.

  This is why the panic hook earned its keep: the crash file named the exact line.

## [1.5.0] - 2026-11-28

## [1.5.0] - 2026-11-28

### Added

- **Text size**, under Settings → Appearance: 12px, 18px, 24px or 32px. The whole interface is
  sized in `rem`, so this scales everything from one root value, and the choice is remembered.

### Changed

- **Backups moved to the bottom of Settings**, directly above Diagnostics.
- **TMDB and SteamGridDB now read "key needed" in warning yellow** when they have no key, and
  "key stored" when they do.
- **The SteamGridDB instruction is a link**: "Get a free SteamGridDB key" opens the page in the
  browser instead of printing the URL.

## [1.4.0] - 2026-11-28

## [1.4.0] - 2026-11-28

### Removed

- **GOG import, entirely.** It never had a public API to rely on, and reading a launcher's cache
  file was too much machinery for the return.
- **The Steam Web API key path.** Sign-in plus "Import installed games" covers a library without
  asking for a publisher key; the key field, its command and its code are gone.
- **Tags and credits in the entry editor.** Provider data and imports still carry them, but the
  editor no longer has those two sections.
- **Custom-field sorting** from the library toolbar; the four sort keys are title, rating, added and
  completed.
- **The licence paragraph, the provider footnote and the "your data" section** from Credits. The
  copyright and source link moved to the bottom of that page.
- **The providers list in Settings** now only shows what needs a key, so Open Library, AniList and
  Steam are no longer listed there.

### Changed

- **Three rolling backups, not ten.** The oldest beyond three is pruned on every start.
- **Every import lives in one place.** Steam sits inside "Import from another service" with the file
  importers, instead of a separate "Store libraries" section with its own paragraphs.

## [1.3.3] - 2026-11-28

## [1.3.3] - 2026-11-28

### Fixed

- **Import did nothing.** `import_library` was the one command still opening its dialog
  synchronously on the main thread, where the dialog plugin deadlocks against the event loop — the
  click simply hung. It now goes through the same off-thread picker as everything else. Exports
  working while import did nothing was the clue: only that command had been missed.
- **Steam sign-in is testable and fails faster.** The listener is now covered by a test that stands
  in for the browser and drives the callback end to end, and the wait is 120 seconds instead of
  five minutes, so a blocked loopback says so instead of appearing to hang.

## [1.3.2] - 2026-11-28

## [1.3.2] - 2026-11-28

### Fixed

- **Dialogs are now driven directly instead of through the plugin's blocking helpers.** Those
  helpers `unwrap` an internal rendezvous channel, so any unexpected close aborts the process; this
  waits on its own channel with a five minute timeout and treats a dropped one as "cancelled". It
  covers Import, Export, Save as image, Choose file and the GOG file picker.

### Added

- **A panic hook.** A crash now writes `crash-<timestamp>.txt` with the message and a backtrace into
  the app data folder, and logs it. Release builds abort on panic, so without this a crash left no
  trace at all — this is what makes the next report diagnosable.

## [1.3.1] - 2026-11-28

## [1.3.1] - 2026-11-28

### Fixed

- **Steam sign-in failed verification.** The `check_authentication` request carried
  `openid.mode` twice — once as the answer being asked about, once as the request mode — and Steam
  read the wrong one. It is now sent exactly once, so a real sign-in validates.
- A cancelled sign-in is reported as cancelled instead of "Steam did not confirm", and a timeout
  says that some proxies block loopback addresses.

### Added

- **SteamGridDB cover art.** Games added by hand or imported from Steam now get portrait cover art
  automatically when a SteamGridDB key is configured in Settings → Store libraries. Steam's own
  header images are 460×215, which looks wrong on a 2:3 card, so they are only the fallback.

## [1.3.0] - 2026-11-28

## [1.3.0] - 2026-11-28

### Changed

- **Steam sign-in replaces the SteamID field.** "Sign in with Steam" opens Steam's OpenID page in
  the browser and comes back with the account's SteamID64, verified server-to-server. Nothing is
  typed and no id is stored by hand.
- **The API key is no longer the main path.** "Import installed games" reads the Steam installation
  on this machine — `appmanifest_*.acf` across every library folder, plus play time from
  `localconfig.vdf` — with no key and no network. Runtimes such as Proton and the Steam Linux
  Runtimes are excluded. The full owned-games list still needs Steam's publisher key (OpenID grants
  no API access), so it now lives in a collapsed "Full library" section instead of the main flow.

### Added

- OpenID 2.0 sign-in with a loopback listener on a random port, a 5 minute timeout, and
  `check_authentication` against Steam before the identity is trusted.

### Notes

- Verified against this machine's installation: 3 games and their play time were read correctly.

## [1.2.0] - 2026-11-28

## [1.2.0] - 2026-11-28

### Added

- **Import a whole Steam library.** Settings → Store libraries asks for a free Steam Web API key
  (`steamcommunity.com/dev/apikey`) and the account's SteamID64, then adds every owned game: played
  time becomes progress in hours, games already linked or already in the library are skipped, and
  cover art can be downloaded on request. The profile's game details must be public, and the app
  says so when Steam returns nothing.
- **Import a GOG library.** GOG publishes no library API, so this reads the cache Heroic keeps at
  `~/.config/heroic/store_cache/gog_library.json` — auto-detected, or chosen by hand if absent.
  There is no pretending otherwise in the UI: it says which file it reads.
- **A settings key/value store** (`settings`, already in the schema) is now used to remember the
  SteamID, so the second import is one click.

### Fixed

- **Selecting an entry no longer pushes the list down.** "N selected", Set status, Move to trash and
  Clear moved into the library toolbar, replacing the view controls while a selection is active, so
  the toolbar keeps its height.

## [1.1.0] - 2026-11-28

## [1.1.0] - 2026-11-28

### Added

- **Type-ahead in the add box.** Typing a title asks every provider that can answer for that media
  type — Steam for games, Open Library for books, AniList and TMDB for shows, TMDB for movies — and
  shows the matches in a dropdown under the field. Arrow keys and Enter work, and there are up to a
  dozen suggestions, scrolled.
- **Picking a suggestion fills the entry in.** One step creates the entry and pulls the details from
  the provider that suggested it: description, release year, category, credits, seasons and episodes
  and the cover. If that fetch fails the entry still exists, and the app says so.

### Fixed

- **The suggestion list was clipped by the dialog.** It is now drawn in a portal at fixed
  coordinates, so it floats over the dialog and its footer, flips upwards when the window ends
  below the field, and stays glued to the field on scroll and resize. Escape closes the list, not
  the dialog.

### Changed

- **The add dialog is type first, then title.** The type decides who is asked, so it comes before the
  name, and the release year field is gone: it arrives with the metadata instead of being typed.

## [1.0.2] - 2026-11-28

## [1.0.2] - 2026-11-28

### Changed

- **Keyboard shortcuts removed**, from the app and from the README. Every action has a visible
  control. Dialogs still close with `Esc`, and forms still submit with `Enter`.
- **New grade and score colours** on a green-to-red ramp — F green, C yellow, B amber, A orange,
  S vivid red — applied as filled blocks with dark text, on cover badges, tier rows and the exported
  image. S and a score of 10 glow.
- **Ten is written `10/10` again** in the grid, the list, the editor, the tier row and the export.

### Removed

- The Flatpak manifest: it needed a sandboxed build and a ~1 GB SDK download per run for a package
  the AppImage already covers.

## [1.0.1] - 2026-11-28

Fixes for the first release.

### Fixed

- **Crash on Export, Import, Save as image and Choose file.** The native dialogs were opened from
  the main thread, where the dialog plugin deadlocks against the event loop; with `panic = "abort"`
  in release builds that ended the process. Those commands are now `async` and the dialog runs on
  the blocking pool.
- **White dropdowns.** WebKitGTK draws native selects light regardless of `background-color`; the
  controls now declare `color-scheme` and are drawn by the app instead.
- **The "Unrated" tier label overflowed its column** — it is now a dash.
- **Steam lookups failed for age-gated or region-restricted apps** (GTA V Enhanced, for instance).
  The store API is retried with other storefront regions, and if it still refuses, the public store
  page's metadata supplies the title, description and header art.

### Changed

- **macOS support dropped.** No macOS builds, no macOS job in CI.
- **Windows ships the NSIS installer only**; the MSI is gone.
- **One checksum file per artifact** (`File.AppImage.sha256sum`) instead of a single list.
- The tab is called **TierList**.
- The README is now: caution, screenshot, overview, install per package, build from source.

## [1.0.0] - 2026-11-28

First release.

### Added

- **Light and dark themes**, with a system option. Only the colour tokens change, so the whole
  interface follows; covers and grade badges keep fixed colours so they stay legible over artwork.
  The choice is remembered per machine.
- **Keyboard shortcuts**: `Mod/⌘+K` search, `Mod/⌘+N` add an entry, `Mod/⌘+1` tier list,
  `Mod/⌘+2` library, `Mod/⌘+3` credits, `Esc` closes any dialog.
- **A real icon and wordmark** — three shelf rows, the same geometry as the tier board — replacing
  the Tauri placeholder in the window, the bundles and the Credits tab.
- **A tag-triggered release**: pushing `v*` builds AppImage/deb/rpm, `.dmg`, `.msi` and NSIS `.exe`,
  writes `SHA256SUMS.txt`, signs it with GPG when `GPG_PRIVATE_KEY`/`GPG_KEY_ID` secrets exist, and
  publishes a release whose notes come from this file.

### Notes

- Builds are **unsigned**. That is a deliberate choice for a project with no budget for code-signing
  certificates: expect SmartScreen and Gatekeeper warnings, and verify downloads with
  `sha256sum -c SHA256SUMS.txt`.
- Everything on the roadmap for v1 is in: library, shows, tier board with image export, covers,
  tags, credits, custom fields, metadata from four providers, four importers, export/import,
  rolling backups and a trash.

## [0.6.0] - 2026-11-28

## [0.6.0] - 2026-11-28

Your library is no longer trapped in this app.

### Added

- **Importers for four services**, each tested against a real-shaped export:
  - **Goodreads CSV** — exclusive shelf becomes status, `My Rating` (0–5) is doubled to 1–10,
    bookshelves become tags (the shelf itself is not a tag), authors become credits, ISBN links the
    book, `YYYY/MM/DD` dates are normalised, page count becomes the progress total.
  - **Letterboxd CSV** — half stars double to 1–10 (3.5 → 7), watched date becomes the completion
    date, tags and the Letterboxd URI are kept.
  - **MyAnimeList XML** — numeric status codes (1 watching, 2 completed, 3 on hold, 4 dropped,
    6 plan to watch), `my_score` already 1–10, and `0000-00-00` recognised as "unset". Export data
    is per-show only, so it becomes one season with the watched episodes ticked.
  - **AniList JSON**, gzipped or plain — 100-point scores are divided by ten, `CURRENT`/`COMPLETED`/
    `DROPPED` map to our statuses, and progress ticks the right episodes.
- **Preview before writing**: choose a service, pick the file, and see "412 rows · 380 new ·
  32 already here" before committing. Nothing is written until you press Import.
- Importing merges, so running the same file twice adds nothing the second time.

### Notes

- These services export in four different formats, and three of them are not CSV: MAL is XML and
  AniList is JSON (often gzipped). Each importer is its own adapter rather than one "import" button
  that guesses.
- No service is scraped; every importer reads a file the user exported themselves.

### Changed

- 121 Rust tests and 50 frontend tests.

## [0.5.0] - 2026-11-28

## [0.5.0] - 2026-11-28

Entries can now be filled in from the web instead of typed by hand.

### Added

- **Four providers**, each behind one trait, so adding another is a file rather than a refactor:
  - **Open Library** — books, keyless (search, description, authors, cover).
  - **AniList** — anime, keyless (romaji/English titles, studio, episode count, cover).
  - **Steam** — games, keyless (store search, description, developer, publisher, genres, header art).
  - **TMDB** — movies and shows, needs a free key (cast, director, runtime, and for shows every
    season with episode titles and air dates).
- **Find online…** in the entry editor: search, pick a result, then a field-by-field diff between
  what the entry has and what the provider offers. Nothing is written until **Apply selected**, and
  only the ticked fields, credits, seasons and cover are taken.
- **Keys live in the OS keyring**, set in Settings → Providers. The field is write-only; a stored key
  is never shown again and never enters an export.
- **Credits tab lists only enabled providers**, each with the attribution its terms require — TMDB's
  exact notice included.
- **Caching with a per-provider TTL** (TMDB 90 days to respect their terms, a week for catalogue
  data, three days for Steam), plus a per-provider rate limiter.
- **Artwork is proxied through Rust**: thumbnails arrive as data URLs, so the webview never loads a
  remote image and the CSP stays closed.

### Deliberately not included

- iTunes was dropped from the plan: TMDB covers the same ground with better data, and a fifth
  adapter would add surface without adding capability.

### Notes

- Provider parsing is tested against recorded payloads, so the suite still never touches the
  network. No provider can be exercised in CI; the keyless three were verified against their live
  endpoints during development.

### Changed

- 105 Rust tests and 50 frontend tests.

## [0.4.0] - 2026-11-28

## [0.4.0] - 2026-11-28

Your library, your fields.

### Added

- **Custom fields**: define a field once — label, kind, and which media types it applies to — and
  it appears on every entry in scope.
  - Kinds: text, number, date, yes/no, list (with options), and link (validated as http/https).
  - Scope: all types, or one (`Lent to` can be books-only).
  - Fields are ordered, and the order is what the entry form uses.
  - Renaming a field keeps its key, because exports and stored values are addressed by key.
  - Deleting a field deletes its values: they have no meaning without the definition.
- **Entry editor** gains a "Your fields" section with the right control per kind.
- **Sort by a custom field** from the Library toolbar; the field picker only appears when sorting by
  one, and entries without a value sort last in both directions. Numbers, dates and yes/no sort by
  their typed column rather than as text.
- **Export/import carry definitions and values**, by key. Export schema version is now 2; files
  written by 0.3 (version 1) still import, and a value whose field does not exist locally recreates
  the definition first.

### Changed

- 95 Rust tests and 50 frontend tests. The round-trip test now covers custom fields too.

## [0.3.0] - 2026-11-28

## [0.3.0] - 2026-11-28

Your library can now leave the machine and come back.

### Added

- **Export** from Settings: a readable JSON file, or a `.backlog` archive that also carries the
  covers, so a restore on another machine does not end up with blank cards. Both are written
  through a native save dialog; the file is created in Rust, so no arbitrary path crosses IPC.
- **Import** with the same envelope, which is what makes the format a contract rather than a dump:
  - duplicates are recognised by provider id first, then by media type + title + year, so importing
    your own export twice changes nothing;
  - importing **merges** and never overwrites an existing entry, because restoring a backup by
    accident must not quietly revert edits made since;
  - a report lists how many entries were added, skipped or failed, with the first errors inline;
  - covers inside an archive are written into the local covers directory, which is
    content-addressed, so identical pictures are stored once;
  - a file from a newer schema is refused with a clear message instead of being half-applied.
- **Rolling backups**: a snapshot is taken on every start through `VACUUM INTO`, and the newest ten
  are kept. There is also a manual "Back up now".
- **Trash screen** in Settings: restore, delete permanently, or empty the trash. Emptying also
  removes cover files that nothing references any more.
- A round-trip test asserts the strongest property the format has: export → import → export
  produces byte-identical data, including tags, credits, provider links, seasons, episodes, trashed
  entries and covers.

### Changed

- 83 Rust tests and 46 frontend tests.

## [0.2.0] - 2026-11-28

## [0.2.0] - 2026-11-28

The tier board, and a way to share it.

### Added

- **Tier List tab** with two modes over the same data: **Grade** (S, A, B, C, F, Unrated) and
  **Score** (★ for ten, then 9 down to 1, then Unrated). Every row stays visible so the board keeps
  its shape, and empty rows show a muted dash.
- Media-type and show-category dropdowns filter the board; the heading follows them ("Anime",
  "Games", "All media").
- Cards carry the cover, score and grade, and open the entry editor when clicked.
- **Save as image…** renders the whole board — every row, not just what fits on screen — to a PNG:
  - the image is drawn as an SVG from the data at a fixed width, then rasterised at 2x in the
    webview, so it is complete and crisp regardless of window size;
  - covers are embedded as data URLs handed over by the backend, so the canvas is never tainted and
    encoding cannot fail on some platforms;
  - a native save dialog picks the destination (the write happens in Rust, so no path crosses IPC);
  - the wordmark sits in the bottom-right corner;
  - the export matches the current filter and mode.
- **Inline editing in the list view**: status and rating are editable per row without opening the
  entry, and shows show their derived status instead of an editable one.
- **Bulk actions**: select rows (or all) and set a status or move them to the trash. A bulk status
  is offered only when the selection shares one media type, because statuses are per type.

### Changed

- 74 Rust tests and 45 frontend tests.

## [0.1.0] - 2026-11-28

## [0.1.0] - 2026-11-28

The app is usable: a real Library, a full entry editor, shows with seasons, covers, tags and
credits. This release folds in the whole 0.1 line (browsing, editing, shows, grades and summary).

### Added

- **Three-tab shell** — Tier List · Library · Credits, with Library as the default, plus a settings
  dialog. Tier List is a placeholder until v0.2.0.
- **Library** with grid and list views. Grid cards show score top-left (`8/10`, a bare ★ for 10, a
  muted dash when unrated), grade top-right, a media-type icon bottom-right (anime and TV get
  different marks) and `Title (Year)` underneath so remakes stay distinguishable.
- **List view** with Name · Type · Added · Completed · Score columns and sortable headers; dates
  render as `12 Mar 2026`.
- **Compact toolbar** of dropdowns: media type, show category (only for shows), status, grade, tag,
  sort field, sort direction, and the grid/list toggle. Nothing clutters until it is needed.
- **Summary strip** that follows the current filters: totals, finished, unfinished, dropped and the
  S/A/B/C/F spread.
- **Entry editor** with per-type status, a 1–10 rating control (click the active value to clear it),
  progress with unit and total, optional started/finished dates, notes, tags, and credits.
- **Shows**: add a season with placeholder episodes, append episodes, tick individual episodes or a
  whole season, rename nothing yet but set season status, and remove a season. The show's status
  rolls up automatically (any season dropped → dropped, all watched → watched).
- **Covers**: pick any image file; it is decoded, scaled to a 900px longest edge, re-encoded as
  JPEG, named by the SHA-1 of its bytes (so duplicates share one file) and served through the asset
  protocol. Replacing or removing deletes the old file only when nothing else uses it.
- **Credits tab** with the GPL-3.0 notice, copyright, source link and a provider policy section that
  lists only enabled providers — currently none.
- **Settings**: database path (copyable), schema version, entry count, integrity result, version,
  and a trash list with restore.
- Empty states, toasts for errors and confirmations, Escape closes dialogs.

### Changed

- Deleting an entry moves it to the trash and it can be restored from Settings, so nothing is lost
  before the full export and backup work lands in v0.3.0.
- Backend errors surface with their code (`a title is required (validation)`) instead of a bare
  message.
- 74 Rust tests and 31 frontend tests.

## [0.0.3] - 2026-11-28

The backend is now complete and reachable from the frontend: every repository has a typed command.
The UI still does not use most of it — that is v0.1.0's job.

### Added

- 19 new IPC commands covering tags, credits, provider links, seasons and episodes, plus
  `purge_entry` for permanent removal.
- TypeScript types and `api` wrappers for everything the backend exposes, including `SeasonStatus`.
- `contract/commands.json`, asserted from both sides: every command listed must exist in
  `commands.rs`, every command defined must be listed, and `ipc.ts` must invoke exactly those names.
  A typo in an `invoke` call is otherwise a runtime error that only shows up on the screen that
  uses it.
- **Backend self-check** on the scaffolding screen: one button drives create → season → episodes →
  rollup → tags → credits → provider link → counts → purge, and reports each step. It is the only
  way to exercise the whole IPC surface before the real screens exist.

### Changed

- 66 Rust tests and 14 frontend tests.

## [0.0.2] - 2026-11-28

Every table in the schema now has a repository, so v0.0.3 only has to expose them over IPC.
No UI yet: the scaffolding screen is unchanged.

### Added

- **Tags.** Attach and detach by name, case-insensitive so "Sci-Fi" and "sci-fi" are one tag;
  replace the whole set in one transaction; list tags with live-entry counts for the filter
  dropdown. Removing the last use keeps the tag, and deleting an entry keeps its tags for restore.
- **Credits.** Role plus name, order preserved by position; the whole list is replaced in one
  transaction, and an invalid entry aborts the whole write instead of half-applying it.
- **Provider links.** `(source, external_id)` is unique across the library. `link` is idempotent for
  the same entry, returns `conflict` when another entry owns it, and `find_entry` is the
  deduplication primitive imports will use.
- **Seasons and episodes.** Adding a season creates its placeholder episodes; episodes can be
  appended; a bare watched flag per episode; ticking the last one flips the season to watched and
  unticking reopens it. `dropped` on a season is the manual override the counts cannot undo.
  The show's own status is rolled up in the same transaction: any season dropped → dropped, every
  season watched → watched, otherwise not watched.
- Season and episode contracts pinned from both Rust and TypeScript (`contract/season-keys.json`,
  `contract/episode-keys.json`).
- Editing a show's status directly is now rejected: it follows its seasons.

### Changed

- 65 Rust tests and 13 frontend tests.

## [0.0.1] - 2026-11-28

First commit. Nothing is usable as a tracker yet; this milestone proves the foundations.

### Added

- Tauri v2 shell with React 19, TypeScript, Vite and Tailwind CSS.
- SQLite schema (migration 0001): entries, seasons, episodes, tags, entry tags, credits, external
  ids, metadata cache, custom fields, custom values, settings, and the `v_entries` view that derives
  the score → grade mapping.
- Repository layer for entries: create, read, update (partial patches), soft delete, restore, hard
  delete, filtering, sorting and counts. No Tauri dependency, tested against in-memory SQLite.
- Guard that refuses to open a database created by a newer schema version.
- Single-instance lock so two launches cannot write the same database.
- Typed IPC commands and a single `invoke` wrapper on the frontend.
- Shared Rust/TypeScript contract fixtures (`contract/`) checking field names, enum values and the
  score → grade vector from both sides.
- Scaffolding screen showing database path, schema version, integrity result and live CRUD.

### Notes

- The scaffolding screen is temporary and is replaced by the Library in v0.1.0.
- File logging, backups, the trash UI and export arrive in later milestones.
