# Contributing

Thanks for looking. This is a personal project that happens to be open source; the notes below are
what keep it maintainable.

## How this repository accepts changes

**Pull requests are disabled at the repository level.** There is no "New pull request" button, and
this is deliberate: `main` is the author's own history and nobody else writes to it.

- **Want to change something?** Fork the repository and work in your fork. You may keep it private
  or publish it under the same licence (GPL-3.0-or-later).
- **Found a bug, or want a feature?** [Open an issue](https://github.com/lifelongregret/everytracker/issues).
  Reproducible reports are genuinely useful.
- **Found a security problem?** Follow [SECURITY.md](SECURITY.md) and never open a public issue.

Forks are welcome, and so are issues. Merges are not.

## Getting set up

```bash
pnpm install
pnpm tauri dev
```

Linux needs `webkit2gtk-4.1`. See the README for per-distro package names.

## Before pushing to `main`

`main` is protected against deletion and force-pushes, but not against the author pushing to it, so
the checks are run locally first:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
pnpm typecheck && pnpm lint && pnpm test
```

CI re-runs exactly these on every push, plus a release build on Linux, macOS and Windows. A red run
on `main` is treated as a bug in the last push and fixed immediately.

## Architecture rules

These are not stylistic preferences; breaking them has caused real bugs.

1. **`db/`, `export/` and `metadata/` contain no Tauri imports.** They are plain Rust and are
   tested without the framework.
2. **Commands are thin.** No business rules, no validation logic; they take the lock, call the
   repository, and map errors.
3. **The frontend never builds SQL and never calls `fetch`.** Every backend call goes through
   `src/lib/ipc.ts`.
4. **Paths come from `paths.rs`.** Never construct a path with string concatenation, and never
   store an absolute path in the database.
5. **Dates:** local calendar dates (`YYYY-MM-DD`) describe the world; UTC timestamps describe a
   row. Do not mix them.
6. **No `unwrap` or `expect` outside tests.** Clippy enforces this.
7. **Grades are derived in SQL, never stored.** If you need the mapping elsewhere, use the shared
   vector in `contract/grade-vector.json`.
8. **Migrations are append-only.** Once a migration has shipped, add a new one.
9. **Keep `@tauri-apps/*` npm packages on the same minor as the Rust crates.** Pairing
   `@tauri-apps/api` 2.12 with the `tauri` 2.11 crate triggers a version-mismatch warning and can
   drift in behaviour. Bump both together; if Cargo refuses to resolve the matching crate, look at
   `rust-version` in `src-tauri/Cargo.toml` — it caps which dependency versions Cargo will pick.

## Database changes

Add `migrations/000N_name.sql`, register it in `src-tauri/src/db/migrations.rs`, bump
`LATEST_SCHEMA_VERSION`, and add a test. Never edit a migration that has been released — anyone's
existing library would break.

## Tests

- Repository and migration behaviour: `src-tauri/tests/repository.rs`, `:memory:` only.
- IPC contract: `src-tauri/tests/contract.rs` and `src/lib/format.test.ts`.
- No test may touch the network. Provider adapters are tested against recorded fixtures.

## Commits

Conventional commits, imperative mood, one logical change each:

```
feat(library): add grade filter
fix(db): keep unrated entries last when sorting by rating
docs: explain the date conventions
```

## Licensing

The project is GPL-3.0-or-later. A fork is a derived work, so keep it under the same licence and
keep the copyright notices intact.
