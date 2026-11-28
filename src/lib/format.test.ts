import { describe, expect, it } from "vitest";
import vector from "../../contract/grade-vector.json";
import sampleEntries from "../../contract/entry-keys.json";
import { formatDate, formatGrade, formatScore, formatTitleWithYear, gradeForRating } from "./format";
import type { Entry } from "./types";

describe("grade vector", () => {
  it("maps every rating to the agreed grade", () => {
    for (const { rating, grade } of vector) {
      expect(gradeForRating(rating)).toBe(grade);
    }
  });

  it("covers 1-10 and the unrated case exactly once", () => {
    const ratings = vector.map((v) => v.rating).sort((a, b) => (a ?? 0) - (b ?? 0));
    expect(ratings).toEqual([null, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
  });
});

describe("formatScore", () => {
  it("renders 1-9 as n/10 and 10 as a bare star", () => {
    expect(formatScore(1)).toBe("1/10");
    expect(formatScore(8)).toBe("8/10");
    expect(formatScore(9)).toBe("9/10");
    expect(formatScore(10)).toBe("★");
  });

  it("renders an em dash when unrated", () => {
    expect(formatScore(null)).toBe("—");
    expect(formatScore(undefined)).toBe("—");
  });
});

describe("formatGrade", () => {
  it("renders the letter, or a dash when ungraded", () => {
    expect(formatGrade("S")).toBe("S");
    expect(formatGrade(null)).toBe("—");
  });
});

describe("formatDate", () => {
  it("renders local dates as 12 Mar 2026", () => {
    expect(formatDate("2026-03-12")).toBe("12 Mar 2026");
    expect(formatDate("2026-01-01")).toBe("1 Jan 2026");
    expect(formatDate("2026-12-31")).toBe("31 Dec 2026");
  });

  it("renders an em dash when the date is missing", () => {
    expect(formatDate(null)).toBe("—");
    expect(formatDate("")).toBe("—");
  });

  it("passes through values that are not plain dates", () => {
    expect(formatDate("2026-03-12T10:11:12Z")).toBe("12 Mar 2026");
  });
});

describe("formatTitleWithYear", () => {
  it("appends the year so remakes are distinguishable", () => {
    expect(formatTitleWithYear("Dune", 2021)).toBe("Dune (2021)");
    expect(formatTitleWithYear("Dune", null)).toBe("Dune");
  });
});

describe("entry contract", () => {
  it("the TypeScript Entry type has exactly the keys the backend emits", () => {
    const sample: Entry = {
      id: 1,
      mediaType: "game",
      category: null,
      title: "Sample",
      sortTitle: "Sample",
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

    expect(Object.keys(sample).sort()).toEqual(sampleEntries);
  });
});
