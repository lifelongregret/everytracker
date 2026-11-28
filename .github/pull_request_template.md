## What changed

<!-- One or two sentences. Link the issue if there is one. -->

## Why

<!-- The problem this solves, not a restatement of the diff. -->

## Checklist

- [ ] `cargo fmt --check`, `clippy -D warnings`, `cargo test` all pass
- [ ] `pnpm typecheck`, `pnpm lint`, `pnpm test` all pass
- [ ] Tests added, or a reason why not
- [ ] `CHANGELOG.md` updated if this is user-visible
- [ ] No `unwrap`/`expect` outside tests
- [ ] No new absolute paths, no new network calls from the frontend
- [ ] If the database schema changed: a **new** migration was added and `LATEST_SCHEMA_VERSION` bumped
- [ ] If a backend field changed: `contract/` fixtures and `src/lib/types.ts` were updated together

## Screenshots

<!-- For UI changes, before and after. -->
