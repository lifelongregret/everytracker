#!/usr/bin/env node
// Cargo keeps every build-script output directory it has ever produced for a
// crate, keyed by a hash, and never removes the old ones. For this app that
// directory holds a copy of the compiled library, so a long-lived checkout
// grows by a gigabyte or two per rebuild.
//
// This keeps the newest directory per crate and deletes the rest. It only
// touches `build/<crate>/<hash>/` output, never the compiled dependencies, so
// the next build stays fast.

import { readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";

const TARGETS = ["debug", "release"].map((profile) =>
  join("src-tauri", "target", profile, "build"),
);

/** The only crate whose stale outputs are known to be safe to drop wholesale. */
const CRATES = ["everytracker"];

function sizeOf(path) {
  let total = 0;
  const stack = [path];
  while (stack.length > 0) {
    const current = stack.pop();
    let entries;
    try {
      entries = readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
        continue;
      }
      try {
        total += statSync(full).size;
      } catch {
        // A file that vanished mid-walk is not worth failing over.
      }
    }
  }
  return total;
}

const megabytes = (bytes) => `${(bytes / 1024 / 1024).toFixed(0)} MB`;

let freed = 0;
let removed = 0;

for (const buildDir of TARGETS) {
  for (const crate of CRATES) {
    const crateDir = join(buildDir, crate);
    let hashes;
    try {
      hashes = readdirSync(crateDir, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => {
          const full = join(crateDir, entry.name);
          return { full, mtime: statSync(full).mtimeMs };
        })
        .sort((a, b) => b.mtime - a.mtime);
    } catch {
      continue;
    }

    // Newest first: keep [0], drop the rest.
    for (const stale of hashes.slice(1)) {
      const bytes = sizeOf(stale.full);
      rmSync(stale.full, { recursive: true, force: true });
      freed += bytes;
      removed += 1;
    }
  }
}

if (removed === 0) {
  console.log("Nothing to prune: one build output per crate.");
} else {
  console.log(`Removed ${removed} stale build output(s), freeing ${megabytes(freed)}.`);
}
