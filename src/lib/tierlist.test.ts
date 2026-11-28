import { describe, expect, it } from "vitest";
import { buildTiers, sortForTiers, tierHeading } from "./tierlist";
import { makeEntry } from "../test/fixtures";

describe("buildTiers", () => {
  it("puts each entry in its grade row, highest first, Unrated last", () => {
    const rows = buildTiers(
      [
        makeEntry({ id: 1, grade: "B", rating: 8 }),
        makeEntry({ id: 2, grade: "S", rating: 10 }),
        makeEntry({ id: 3, grade: null, rating: null }),
        makeEntry({ id: 4, grade: "F", rating: 2 }),
      ],
      "grade",
    );

    expect(rows.map((row) => row.label)).toEqual(["S", "A", "B", "C", "F", "Unrated"]);
    expect(rows[0]?.entries.map((entry) => entry.id)).toEqual([2]);
    expect(rows[2]?.entries.map((entry) => entry.id)).toEqual([1]);
    expect(rows[5]?.entries.map((entry) => entry.id)).toEqual([3]);
    expect(rows[1]?.entries).toHaveLength(0);
  });

  it("builds one numeric row per score and labels the top row with the star", () => {
    const rows = buildTiers(
      [
        makeEntry({ id: 1, rating: 10, grade: "S" }),
        makeEntry({ id: 2, rating: 7, grade: "B" }),
        makeEntry({ id: 3, rating: null, grade: null }),
      ],
      "score",
    );

    expect(rows).toHaveLength(11);
    expect(rows[0]?.label).toBe("★");
    expect(rows[0]?.entries.map((entry) => entry.id)).toEqual([1]);
    // 7 is the third row after the star: 10, 9, 8, 7.
    expect(rows[3]?.label).toBe("7");
    expect(rows[3]?.entries.map((entry) => entry.id)).toEqual([2]);
    expect(rows[10]).toMatchObject({ key: "none", label: "Unrated" });
    expect(rows[10]?.entries.map((entry) => entry.id)).toEqual([3]);
  });

  it("keeps empty rows so the board keeps its shape", () => {
    const rows = buildTiers([], "grade");
    expect(rows).toHaveLength(6);
    expect(rows.every((row) => row.entries.length === 0)).toBe(true);
  });
});

describe("sortForTiers", () => {
  it("orders by rating then title, unrated last", () => {
    const sorted = sortForTiers([
      makeEntry({ id: 1, title: "Zeta", sortTitle: "zeta", rating: 8 }),
      makeEntry({ id: 2, title: "Alpha", sortTitle: "alpha", rating: 8 }),
      makeEntry({ id: 3, title: "Unrated", sortTitle: "unrated", rating: null }),
      makeEntry({ id: 4, title: "Perfect", sortTitle: "perfect", rating: 10 }),
    ]);

    expect(sorted.map((entry) => entry.id)).toEqual([4, 2, 1, 3]);
  });
});

describe("tierHeading", () => {
  it("names the board after the active filter", () => {
    expect(tierHeading("all", "all")).toBe("All media");
    expect(tierHeading("game", "all")).toBe("Games");
    expect(tierHeading("show", "anime")).toBe("Anime");
    expect(tierHeading("show", "tv")).toBe("TV");
    expect(tierHeading("show", "all")).toBe("Shows");
  });
});
