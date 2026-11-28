/**
 * Shared contract between the Rust backend and the TypeScript frontend.
 *
 * These types mirror the serde representations in `src-tauri/src/db/models.rs`.
 * Drift is caught by `src/lib/contract.test.ts` (frontend) and
 * `src-tauri/tests/contract.rs` (backend), which both read `contract/`.
 */

export type MediaType = "game" | "book" | "movie" | "show";

export type ShowCategory = "anime" | "tv";

export type Grade = "S" | "A" | "B" | "C" | "F";

export type ProgressUnit = "pages" | "episodes" | "hours";

export type GameStatus = "not_played" | "played" | "finished" | "dropped";
export type BookStatus = "not_read" | "read" | "finished" | "dropped";
export type MovieStatus = "not_watched" | "watched" | "dropped";
export type ShowStatus = "not_watched" | "watched" | "dropped";

export type EntryStatus = GameStatus | BookStatus | MovieStatus | ShowStatus;

export const MEDIA_TYPES: readonly MediaType[] = ["game", "book", "movie", "show"];

export const STATUS_BY_MEDIA_TYPE: Record<MediaType, readonly EntryStatus[]> = {
  game: ["not_played", "played", "finished", "dropped"],
  book: ["not_read", "read", "finished", "dropped"],
  movie: ["not_watched", "watched", "dropped"],
  show: ["not_watched", "watched", "dropped"],
};

export const DEFAULT_STATUS: Record<MediaType, EntryStatus> = {
  game: "not_played",
  book: "not_read",
  movie: "not_watched",
  show: "not_watched",
};

/** An entry as returned by the backend (already joined with the v_entries view). */
export interface Entry {
  id: number;
  mediaType: MediaType;
  category: ShowCategory | null;
  title: string;
  sortTitle: string;
  originalTitle: string | null;
  releaseYear: number | null;
  description: string | null;
  coverPath: string | null;
  status: EntryStatus;
  rating: number | null;
  progress: number | null;
  progressUnit: ProgressUnit | null;
  totalUnits: number | null;
  runtimeMinutes: number | null;
  startedOn: string | null;
  finishedOn: string | null;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
  /** Set when the entry sits in the trash; cleared on restore. */
  deletedAt: string | null;
  /** Derived by the database, never written by the frontend. */
  grade: Grade | null;
  seasonCount: number;
  episodeCount: number;
  episodesWatched: number;
  progressRatio: number | null;
}

export type EntrySort = "title" | "rating" | "created" | "finished";

export interface EntryFilter {
  mediaType?: MediaType | null;
  category?: ShowCategory | null;
  status?: EntryStatus | null;
  grade?: Grade | null;
  tag?: string | null;
  search?: string | null;
  includeDeleted?: boolean | null;
  sort?: EntrySort;
  descending?: boolean | null;
}

export interface NewEntry {
  mediaType: MediaType;
  category?: ShowCategory | null;
  title: string;
  releaseYear?: number | null;
  status?: EntryStatus | null;
  rating?: number | null;
  notes?: string | null;
}

export interface EntryPatch {
  category?: ShowCategory | null;
  title?: string | null;
  sortTitle?: string | null;
  originalTitle?: string | null;
  releaseYear?: number | null;
  description?: string | null;
  coverPath?: string | null;
  status?: EntryStatus | null;
  rating?: number | null;
  progress?: number | null;
  progressUnit?: ProgressUnit | null;
  totalUnits?: number | null;
  runtimeMinutes?: number | null;
  startedOn?: string | null;
  finishedOn?: string | null;
  notes?: string | null;
}

/** Aggregate counts used by the Library summary strip. */
export interface EntryCounts {
  total: number;
  byMediaType: Record<string, number>;
  byGrade: Record<string, number>;
}

export interface AppStatus {
  appVersion: string;
  dbPath: string;
  schemaVersion: number;
  supportedSchemaVersion: number;
  entryCount: number;
  integrity: string;
}

/** Error shape serialized by the Rust `Error` enum. */
export interface AppError {
  code: string;
  message: string;
  detail: string | null;
}
