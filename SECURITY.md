# Security policy

## Reporting a vulnerability

Please **do not** open a public issue for security problems.

Use GitHub's private reporting form:
<https://github.com/lifelongregret/everytracker/security/advisories/new>

If that is unavailable, open a minimal public issue asking for a private channel, without details.

You can expect an acknowledgement within a few days. This is a spare-time project, so please be
patient; fixes are prioritised by severity.

## Scope

EveryTracker runs entirely on the local machine and stores a single SQLite database plus a folder
of cover images. It has no server, no account system and no telemetry.

Things worth reporting:

- Any way to make the app read or write files outside its data directory.
- Any way for imported data (file, provider response, cover image) to execute code or escape the
  webview.
- API keys leaking into logs, exports, crash reports or the diagnostics bundle.
- SQL injection through search, filters or import.
- Weaknesses in the CSP or in the Tauri capability list.

## What the app never does

- It never transmits your library anywhere.
- It never stores API keys in plain text: they live in the operating system keyring.
- It never requests network access unless you trigger a metadata lookup or an update check.

## Supported versions

Only the latest release receives security fixes while the project is pre-1.0.
