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

/** `8/10` for 1-9, a bare star for 10, an em dash when unrated. */
export function formatScore(rating: number | null | undefined): string {
  if (rating === null || rating === undefined) return "—";
  if (rating === 10) return "★";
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
 * Colour for a score, from red at 1 to a shiny gold at 10.
 *
 * Hue walks 0° (red) to 45° (gold) so the ramp reads as a scale rather than a
 * set of categories; the last step is brightened and glows.
 */
export function scoreColour(rating: number | null | undefined): string | null {
  if (rating === null || rating === undefined) return null;
  const clamped = Math.min(10, Math.max(1, rating));
  const hue = ((clamped - 1) / 9) * 45;
  const lightness = clamped === 10 ? 58 : 50;
  return `hsl(${hue.toFixed(1)} 85% ${lightness}%)`;
}
