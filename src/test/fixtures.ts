import type { AppStatus, Entry } from "../lib/types";

/** A complete, valid entry. Tests override only the fields they assert on. */
export function makeEntry(overrides: Partial<Entry> = {}): Entry {
  return {
    id: 1,
    mediaType: "movie",
    category: null,
    title: "Dune",
    sortTitle: "dune",
    originalTitle: null,
    releaseYear: 2021,
    description: null,
    coverPath: null,
    status: "watched",
    rating: 8,
    progress: null,
    progressUnit: null,
    totalUnits: null,
    runtimeMinutes: 155,
    startedOn: null,
    finishedOn: null,
    notes: null,
    createdAt: "2026-03-12T10:00:00Z",
    updatedAt: "2026-03-12T10:00:00Z",
    deletedAt: null,
    grade: "B",
    seasonCount: 0,
    episodeCount: 0,
    episodesWatched: 0,
    progressRatio: null,
    ...overrides,
  };
}

export const appStatus: AppStatus = {
  appVersion: "0.1.0",
  dbPath: "/home/example/.local/share/everytracker/everytracker.db",
  coversDir: "/home/example/.local/share/everytracker/covers",
  schemaVersion: 1,
  supportedSchemaVersion: 1,
  entryCount: 2,
  integrity: "ok",
};
