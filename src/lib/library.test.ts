import { describe, expect, it } from "vitest";
import {
  DEFAULT_LIBRARY_STATE,
  isDropped,
  isFinished,
  statusOptions,
  summarize,
  toFilter,
} from "./library";
import type { Entry } from "./types";

function entry(overrides: Partial<Entry>): Entry {
  return {
    id: 1,
    mediaType: "movie",
    category: null,
    title: "Sample",
    sortTitle: "sample",
    originalTitle: null,
    releaseYear: null,
    description: null,
    coverPath: null,
    status: "not_watched",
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
    ...overrides,
  };
}

describe("summarize", () => {
  it("counts finished, dropped and the grade spread", () => {
    const summary = summarize([
      entry({ id: 1, status: "watched", grade: "S" }),
      entry({ id: 2, status: "finished", grade: "B" }),
      entry({ id: 3, status: "dropped", grade: "F" }),
      entry({ id: 4, status: "not_watched", grade: null }),
    ]);

    expect(summary.total).toBe(4);
    expect(summary.finished).toBe(2);
    expect(summary.dropped).toBe(1);
    expect(summary.inProgress).toBe(1);
    expect(summary.byGrade).toEqual({ S: 1, A: 0, B: 1, C: 0, F: 1, none: 1 });
  });

  it("treats games as finished only when marked finished", () => {
    expect(isFinished(entry({ mediaType: "game", status: "played" }))).toBe(false);
    expect(isFinished(entry({ mediaType: "game", status: "finished" }))).toBe(true);
    expect(isDropped(entry({ mediaType: "game", status: "dropped" }))).toBe(true);
  });
});

describe("statusOptions", () => {
  it("offers only the statuses the media type allows", () => {
    const game = statusOptions("game").map((option) => option.value);
    expect(game).toContain("played");
    expect(game).not.toContain("watched");

    const movie = statusOptions("movie").map((option) => option.value);
    expect(movie).toEqual(["any", "not_watched", "watched", "dropped"]);
  });

  it("offers every status when no type is selected", () => {
    const all = statusOptions(null).map((option) => option.value);
    expect(all).toEqual(["any", "not_watched", "watched", "dropped"]);
  });
});

describe("toFilter", () => {
  it("turns the 'any' sentinels into nulls the backend understands", () => {
    const filter = toFilter(DEFAULT_LIBRARY_STATE);
    expect(filter.mediaType).toBeNull();
    expect(filter.category).toBeNull();
    expect(filter.status).toBeNull();
    expect(filter.grade).toBeNull();
    expect(filter.tag).toBeNull();
    expect(filter.search).toBeNull();
    expect(filter.sort).toBe("title");
    expect(filter.descending).toBe(false);
  });

  it("passes real selections through, including the unrated filter", () => {
    const filter = toFilter({
      ...DEFAULT_LIBRARY_STATE,
      mediaType: "show",
      category: "anime",
      status: "watched",
      grade: "none",
      tag: "favourites",
      search: "  frieren  ",
      sort: "rating",
      descending: true,
      customField: "none",
    });

    expect(filter).toEqual({
      mediaType: "show",
      category: "anime",
      status: "watched",
      grade: "none",
      tag: "favourites",
      search: "frieren",
      sort: "rating",
      descending: true,
      customField: null,
    });
  });

  it("treats a whitespace-only search as no search", () => {
    expect(toFilter({ ...DEFAULT_LIBRARY_STATE, search: "   " }).search).toBeNull();
  });
});
