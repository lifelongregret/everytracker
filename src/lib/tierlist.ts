import type { Entry, Grade, MediaType, ShowCategory } from "./types";
import { MEDIA_TYPE_LABELS } from "./library";

export type TierMode = "grade" | "score";

export interface TierRow {
  /** Stable key: a grade letter, `score-7`, or `none`. */
  key: string;
  /** What the row is called on screen. */
  label: string;
  entries: Entry[];
}

export const GRADE_ROWS: Grade[] = ["S", "A", "B", "C", "F"];

/**
 * Groups entries into tier rows.
 *
 * Grade mode shows the five letters plus Unrated. Score mode shows one numeric
 * row per rating, 10 first — and 10 is labelled with the star, matching how a
 * perfect score is displayed everywhere else. Unrated always comes last.
 */
export function buildTiers(entries: Entry[], mode: TierMode): TierRow[] {
  if (mode === "grade") {
    const rows: TierRow[] = GRADE_ROWS.map((grade) => ({
      key: grade,
      label: grade,
      entries: [],
    }));
    // A dash, not the word: the label column is narrow and "Unrated" overflows.
    const unrated: TierRow = { key: "none", label: "–", entries: [] };

    for (const entry of entries) {
      if (entry.grade === null) {
        unrated.entries.push(entry);
        continue;
      }
      const row = rows.find((candidate) => candidate.key === entry.grade);
      row?.entries.push(entry);
    }

    return [...rows, unrated];
  }

  const rows: TierRow[] = Array.from({ length: 10 }, (_, index) => {
    const score = 10 - index;
    return {
      key: `score-${score}`,
      label: score === 10 ? "★" : String(score),
      entries: [] as Entry[],
    };
  });
  const unrated: TierRow = { key: "none", label: "–", entries: [] };

  for (const entry of entries) {
    if (entry.rating === null) {
      unrated.entries.push(entry);
      continue;
    }
    const row = rows.find((candidate) => candidate.key === `score-${entry.rating}`);
    row?.entries.push(entry);
  }

  return [...rows, unrated];
}

/** Highest rating first, then title, which is how a tier board reads. */
export function sortForTiers(entries: Entry[]): Entry[] {
  return [...entries].sort((left, right) => {
    const ratingLeft = left.rating ?? -1;
    const ratingRight = right.rating ?? -1;
    if (ratingLeft !== ratingRight) return ratingRight - ratingLeft;
    return left.sortTitle.localeCompare(right.sortTitle);
  });
}

export function tierHeading(mediaType: MediaType | "all", category: ShowCategory | "all"): string {
  if (mediaType === "all") return "All media";
  if (mediaType === "show" && category !== "all") {
    return category === "anime" ? "Anime" : "TV";
  }
  return MEDIA_TYPE_LABELS[mediaType];
}
