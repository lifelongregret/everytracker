import { describe, expect, it } from "vitest";
import { LAYOUT, buildTierListSvg, truncate } from "./export";
import { makeEntry } from "../../test/fixtures";

const rows = [
  {
    key: "S",
    label: "S",
    entries: [
      makeEntry({
        id: 1,
        title: "Frieren",
        releaseYear: 2023,
        rating: 10,
        grade: "S",
        coverPath: "abc.jpg",
      }),
    ],
  },
  { key: "A", label: "A", entries: [] },
  {
    key: "none",
    label: "–",
    entries: [makeEntry({ id: 2, title: "Something & <Odd>", rating: null, grade: null })],
  },
];

describe("buildTierListSvg", () => {
  it("draws every row and every card, with the wordmark in the footer", () => {
    const { svg, width, height } = buildTierListSvg({
      rows,
      mode: "grade",
      heading: "All media",
      covers: { "1": "data:image/jpeg;base64,AAAA" },
      generatedOn: "28 Nov 2026",
    });

    expect(width).toBe(LAYOUT.width);
    expect(height).toBeGreaterThan(LAYOUT.headerHeight + LAYOUT.footerHeight);

    expect(svg).toContain(">S<");
    expect(svg).toContain(">A<");
    expect(svg).toContain(">–<");
    expect(svg).toContain("Frieren (2023)");
    expect(svg).toContain("All media · tier list by grade");
    // The last wordmark in the document, bottom-right.
    expect(svg).toContain('text-anchor="end">EveryTracker</text>');
    expect(svg.trimEnd().endsWith("</svg>")).toBe(true);
  });

  it("embeds the cover it was given and never hotlinks an asset path", () => {
    const { svg } = buildTierListSvg({
      rows,
      mode: "grade",
      heading: "All media",
      covers: { "1": "data:image/jpeg;base64,AAAA" },
      generatedOn: "28 Nov 2026",
    });

    expect(svg).toContain('href="data:image/jpeg;base64,AAAA"');
    expect(svg).not.toContain("asset.localhost");
  });

  it("falls back to a monogram when there is no cover", () => {
    const { svg } = buildTierListSvg({
      rows,
      mode: "grade",
      heading: "All media",
      covers: {},
      generatedOn: "28 Nov 2026",
    });

    expect(svg).toContain(">S<"); // the row label
    expect(svg).toContain(">F<"); // the monogram for Frieren
  });

  it("escapes text that would otherwise break the XML", () => {
    const { svg } = buildTierListSvg({
      rows,
      mode: "grade",
      heading: "All media",
      covers: {},
      generatedOn: "28 Nov 2026",
    });

    expect(svg).toContain("Something &amp; &lt;Odd&gt;");
    expect(svg).not.toContain("<Odd>");
  });

  it("labels every score row with its number, ten included", () => {
    const scoreRows = Array.from({ length: 11 }, (_, index) => ({
      key: index === 10 ? "none" : `score-${10 - index}`,
      label: index === 10 ? "–" : String(10 - index),
      entries: [],
    }));

    const { svg } = buildTierListSvg({
      rows: scoreRows,
      mode: "score",
      heading: "Games",
      covers: {},
      generatedOn: "28 Nov 2026",
    });

    expect(svg).toContain(">10<");
    expect(svg).not.toContain("★");
    expect(svg).toContain("tier list by score");
  });

  it("grows a row when it holds more cards than fit on one line", () => {
    const many = Array.from({ length: 40 }, (_, index) =>
      makeEntry({ id: index + 10, title: `Entry ${index}`, rating: 9, grade: "A" }),
    );
    const crowded = [{ key: "A", label: "A", entries: many }];

    const { svg, height } = buildTierListSvg({
      rows: crowded,
      mode: "grade",
      heading: "All media",
      covers: {},
      generatedOn: "28 Nov 2026",
    });

    // Two lines of cards need more height than one.
    const oneLine =
      LAYOUT.headerHeight +
      LAYOUT.coverHeight +
      LAYOUT.titleHeight +
      LAYOUT.rowPadding * 2 +
      LAYOUT.footerHeight;
    expect(height).toBeGreaterThan(oneLine);
    expect(svg).toContain("Entry 39");
  });
});

describe("truncate", () => {
  it("keeps short text and shortens long text with an ellipsis", () => {
    expect(truncate("Dune", 20)).toBe("Dune");
    expect(truncate("A Very Long Title That Will Not Fit", 10)).toBe("A Very Lo…");
  });
});
