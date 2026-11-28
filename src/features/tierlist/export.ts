import type { Entry } from "../../lib/types";
import type { TierMode, TierRow } from "../../lib/tierlist";

/**
 * Draws the whole tier board as an SVG document.
 *
 * Why an SVG rather than a screenshot: a tier list scrolls, and nothing can
 * capture content that is outside the viewport. This lays the board out from
 * the data at a fixed width, so the image is complete regardless of the window
 * size, and rasterising it in the webview produces a crisp 2x PNG.
 *
 * Covers arrive as data URLs (see `cover_data_urls`) so the canvas is never
 * tainted and `toBlob` cannot throw.
 */
export const LAYOUT = {
  width: 1600,
  padding: 32,
  labelWidth: 64,
  cardWidth: 128,
  coverHeight: 192,
  titleHeight: 24,
  gap: 12,
  rowPadding: 14,
  headerHeight: 104,
  footerHeight: 64,
} as const;

const COLORS = {
  background: "#0b0d11",
  surface: "#181c24",
  border: "#222833",
  ink: "#eef1f6",
  muted: "#6c7689",
  gold: "#f5c451",
  emerald: "#6ee7b7",
  sky: "#7dd3fc",
  amber: "#fcd34d",
  red: "#fca5a5",
} as const;

const GRADE_COLORS: Record<string, string> = {
  S: COLORS.gold,
  A: COLORS.emerald,
  B: COLORS.sky,
  C: COLORS.amber,
  F: COLORS.red,
};

export interface ExportInput {
  rows: TierRow[];
  mode: TierMode;
  heading: string;
  /** entry id -> data URL */
  covers: Record<string, string>;
  generatedOn: string;
}

export interface BuiltImage {
  svg: string;
  width: number;
  height: number;
}

function escapeXml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

/** SVG has no text-overflow, so truncate to a character budget. */
export function truncate(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text;
  return `${text.slice(0, Math.max(0, maxChars - 1))}…`;
}

function labelFor(entry: Entry): string {
  return entry.releaseYear ? `${entry.title} (${entry.releaseYear})` : entry.title;
}

function scoreText(entry: Entry): string {
  if (entry.rating === null) return "—";
  return entry.rating === 10 ? "★" : `${entry.rating}/10`;
}

function cardsPerLine(): number {
  const usable = LAYOUT.width - LAYOUT.padding * 2 - LAYOUT.labelWidth - LAYOUT.gap;
  return Math.max(1, Math.floor(usable / (LAYOUT.cardWidth + LAYOUT.gap)));
}

function rowHeight(row: TierRow): number {
  const lines = Math.max(1, Math.ceil(row.entries.length / cardsPerLine()));
  return (
    lines * (LAYOUT.coverHeight + LAYOUT.titleHeight) +
    (lines - 1) * LAYOUT.gap +
    LAYOUT.rowPadding * 2
  );
}

function renderCard(
  entry: Entry,
  x: number,
  y: number,
  cover: string | undefined,
  index: number,
): string {
  const coverY = y + LAYOUT.rowPadding;
  const clipId = `clip-${entry.id}-${index}`;
  const monogram = escapeXml(entry.title.trim().charAt(0).toUpperCase() || "?");

  const artwork = cover
    ? `<image href="${cover}" x="${x}" y="${coverY}" width="${LAYOUT.cardWidth}" height="${LAYOUT.coverHeight}" preserveAspectRatio="xMidYMid slice" clip-path="url(#${clipId})" />`
    : `<rect x="${x}" y="${coverY}" width="${LAYOUT.cardWidth}" height="${LAYOUT.coverHeight}" rx="8" fill="${COLORS.surface}" />
       <text x="${x + LAYOUT.cardWidth / 2}" y="${coverY + LAYOUT.coverHeight / 2 + 12}" font-size="34" font-weight="600" fill="${COLORS.border}" text-anchor="middle">${monogram}</text>`;

  const badgeY = coverY + 8;
  const gradeLabel = entry.grade ?? "—";
  const gradeFill = entry.grade ? (GRADE_COLORS[entry.grade] ?? COLORS.ink) : COLORS.muted;

  return `
    <defs><clipPath id="${clipId}"><rect x="${x}" y="${coverY}" width="${LAYOUT.cardWidth}" height="${LAYOUT.coverHeight}" rx="8" /></clipPath></defs>
    <rect x="${x}" y="${coverY}" width="${LAYOUT.cardWidth}" height="${LAYOUT.coverHeight}" rx="8" fill="${COLORS.surface}" stroke="${COLORS.border}" />
    ${artwork}
    <rect x="${x + 6}" y="${badgeY}" width="46" height="20" rx="5" fill="#000" fill-opacity="0.62" />
    <text x="${x + 29}" y="${badgeY + 14}" font-size="11" font-weight="600" fill="${entry.rating === 10 ? COLORS.gold : COLORS.ink}" text-anchor="middle">${escapeXml(scoreText(entry))}</text>
    <rect x="${x + LAYOUT.cardWidth - 30}" y="${badgeY}" width="24" height="20" rx="5" fill="#000" fill-opacity="0.62" />
    <text x="${x + LAYOUT.cardWidth - 18}" y="${badgeY + 14}" font-size="11" font-weight="700" fill="${gradeFill}" text-anchor="middle">${escapeXml(gradeLabel)}</text>
    <text x="${x}" y="${coverY + LAYOUT.coverHeight + 16}" font-size="11" fill="${COLORS.muted}">${escapeXml(truncate(labelFor(entry), 20))}</text>
  `;
}

export function buildTierListSvg(input: ExportInput): BuiltImage {
  const perLine = cardsPerLine();
  const rowsHeight = input.rows.reduce((total, row) => total + rowHeight(row), 0);
  const height = LAYOUT.headerHeight + rowsHeight + LAYOUT.footerHeight;

  const parts: string[] = [];
  parts.push(
    `<rect x="0" y="0" width="${LAYOUT.width}" height="${height}" fill="${COLORS.background}" />`,
  );

  // Header
  parts.push(
    `<text x="${LAYOUT.padding}" y="52" font-size="26" font-weight="700" fill="${COLORS.ink}">EveryTracker</text>`,
    `<text x="${LAYOUT.padding}" y="78" font-size="13" fill="${COLORS.muted}">${escapeXml(input.heading)} · tier list by ${input.mode} · ${escapeXml(input.generatedOn)}</text>`,
  );

  let y = LAYOUT.headerHeight;
  for (const row of input.rows) {
    const height = rowHeight(row);
    const labelColor =
      input.mode === "grade" ? (GRADE_COLORS[row.label] ?? COLORS.muted) : COLORS.ink;

    parts.push(
      `<rect x="${LAYOUT.padding}" y="${y + LAYOUT.rowPadding}" width="${LAYOUT.labelWidth - 12}" height="${height - LAYOUT.rowPadding * 2}" rx="8" fill="${COLORS.surface}" stroke="${COLORS.border}" />`,
      `<text x="${LAYOUT.padding + (LAYOUT.labelWidth - 12) / 2}" y="${y + height / 2 + 7}" font-size="20" font-weight="700" fill="${labelColor}" text-anchor="middle">${escapeXml(row.label)}</text>`,
    );

    row.entries.forEach((entry, index) => {
      const line = Math.floor(index / perLine);
      const column = index % perLine;
      const x = LAYOUT.padding + LAYOUT.labelWidth + column * (LAYOUT.cardWidth + LAYOUT.gap);
      const cardY = y + line * (LAYOUT.coverHeight + LAYOUT.titleHeight + LAYOUT.gap);
      parts.push(renderCard(entry, x, cardY, input.covers[String(entry.id)], index));
    });

    y += height;
  }

  // Footer with the wordmark in the bottom-right corner.
  const footerY = height - LAYOUT.footerHeight;
  parts.push(
    `<rect x="0" y="${footerY}" width="${LAYOUT.width}" height="${LAYOUT.footerHeight}" fill="${COLORS.background}" />`,
    `<rect x="${LAYOUT.width - LAYOUT.padding - 190}" y="${footerY + 18}" width="18" height="18" rx="4" fill="${COLORS.surface}" stroke="${COLORS.border}" />`,
    `<text x="${LAYOUT.width - LAYOUT.padding - 190 + 9}" y="${footerY + 32}" font-size="12" font-weight="700" fill="${COLORS.muted}" text-anchor="middle">E</text>`,
    `<text x="${LAYOUT.width - LAYOUT.padding}" y="${footerY + 33}" font-size="15" font-weight="600" fill="${COLORS.ink}" text-anchor="end">EveryTracker</text>`,
    `<text x="${LAYOUT.padding}" y="${footerY + 33}" font-size="11" fill="${COLORS.muted}">${escapeXml(input.heading)}</text>`,
  );

  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${LAYOUT.width}" height="${height}" viewBox="0 0 ${LAYOUT.width} ${height}" font-family="ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif">${parts.join("\n")}</svg>`;

  return { svg, width: LAYOUT.width, height };
}
