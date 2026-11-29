import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import entryKeys from "../../contract/entry-keys.json";
import episodeKeys from "../../contract/episode-keys.json";
import seasonKeys from "../../contract/season-keys.json";
import commandNames from "../../contract/commands.json";
import type { Entry, Episode, Season } from "./types";

/**
 * These fixtures are asserted from both sides: `src-tauri/tests/contract.rs`
 * serializes the Rust models and checks the same files. Renaming a field in
 * `db/models.rs` fails here until the TypeScript type and fixture are updated.
 */

const sampleEntry: Entry = {
  id: 1,
  mediaType: "game",
  category: null,
  title: "Sample",
  sortTitle: "sample",
  originalTitle: null,
  releaseYear: 2020,
  description: null,
  coverPath: null,
  status: "not_played",
  rating: null,
  progress: null,
  progressUnit: null,
  totalUnits: null,
  runtimeMinutes: null,
  startedOn: null,
  finishedOn: null,
  notes: null,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
  deletedAt: null,
  grade: null,
  seasonCount: 0,
  episodeCount: 0,
  episodesWatched: 0,
  progressRatio: null,
};

const sampleSeason: Season = {
  id: 1,
  entryId: 1,
  number: 1,
  title: null,
  status: "not_watched",
  episodeCount: 0,
  watchedCount: 0,
};

const sampleEpisode: Episode = {
  id: 1,
  seasonId: 1,
  number: 1,
  title: null,
  airDate: null,
  watched: false,
};

describe("IPC contract", () => {
  it("Entry has exactly the fields the backend emits", () => {
    expect(Object.keys(sampleEntry).sort()).toEqual(entryKeys);
  });

  it("Season has exactly the fields the backend emits", () => {
    expect(Object.keys(sampleSeason).sort()).toEqual(seasonKeys);
  });

  it("Episode has exactly the fields the backend emits", () => {
    expect(Object.keys(sampleEpisode).sort()).toEqual(episodeKeys);
  });

  it("every command listed in the contract is invoked by name", () => {
    const source = readFileSync(resolve(process.cwd(), "src/lib/ipc.ts"), "utf8");
    const invoked = new Set(
      [...source.matchAll(/invoke<[^(]*>\(\s*"([a-z_]+)"/g)].map((match) => match[1]),
    );

    for (const name of commandNames) {
      expect(
        invoked.has(name),
        `contract/commands.json lists "${name}" but ipc.ts never calls it`,
      ).toBe(true);
    }
    expect(invoked.size).toBe(commandNames.length);
  });
});
