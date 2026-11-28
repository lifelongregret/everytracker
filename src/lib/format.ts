import type { Grade } from "./types";

/**
 * Grade mapping, mirroring the SQL CASE in the `v_entries` view.
 *
 * The authoritative copy is the database view; this function exists for display
 * only. Both sides are verified against `contract/grade-vector.json`, so they
 * cannot drift apart silently.
 */
export function gradeForRating(rating: number | null | undefined): Grade | null {
  if (rating === null || rating === undefined) return null;
  if (rating >= 10) return "S";
  if (rating === 9) return "A";
  if (rating === 8 || rating === 7) return "B";
  if (rating === 6 || rating === 5 || rating === 4) return "C";
  if (rating >= 1) return "F";
  return null;
}

/** `8/10`, or an em dash when unrated. */
export function formatScore(rating: number | null | undefined): string {
  if (rating === null || rating === undefined) return "—";
  return `${rating}/10`;
}

/** `B` for graded entries, an em dash when unrated. */
export function formatGrade(grade: Grade | null | undefined): string {
  return grade ?? "—";
}

/** `2026-03-12` -> `12 Mar 2026`. Returns an em dash for missing dates. */
export function formatDate(isoDate: string | null | undefined): string {
  if (!isoDate) return "—";
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(isoDate);
  if (!match) return isoDate;

  const [, year, month, day] = match;
  if (!year || !month || !day) return isoDate;

  const months = [
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "May",
    "Jun",
    "Jul",
    "Aug",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
  ];
  const monthIndex = Number(month) - 1;
  const monthName = months[monthIndex] ?? month;
  return `${Number(day)} ${monthName} ${year}`;
}

/** `Dune (2021)`; the year is omitted when unknown. */
export function formatTitleWithYear(title: string, releaseYear: number | null | undefined): string {
  return releaseYear ? `${title} (${releaseYear})` : title;
}

/**
 * One fill per score, running from green at 1 to a vivid red at 10.
 *
 * The steps line up with the grade anchors (10 = S, 9 = A, 8/7 = B, 6/5/4 = C,
 * 3/2/1 = F) so the score badge and the grade badge on the same cover never
 * contradict each other.
 */
export const SCORE_FILLS: Record<number, string> = {
  1: "#6FE86B",
  2: "#8FEA5A",
  3: "#AEEF4B",
  4: "#CDF34A",
  5: "#E6F44A",
  6: "#F8EE45",
  7: "#FFDD3C",
  8: "#FFC93C",
  9: "#FF8A2B",
  10: "#FF3B5C",
};

export function scoreColour(rating: number | null | undefined): string | null {
  if (rating === null || rating === undefined) return null;
  return SCORE_FILLS[Math.min(10, Math.max(1, Math.round(rating)))] ?? null;
}

/** Ten out of ten glows, the way the S grade does. */
export function isPerfect(rating: number | null | undefined): boolean {
  return rating === 10;
}
