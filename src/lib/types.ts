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

export type SeasonStatus = "not_watched" | "watched" | "dropped";

/** A show's season, with counts derived by the database. */
export interface Season {
  id: number;
  entryId: number;
  number: number;
  title: string | null;
  status: SeasonStatus;
  episodeCount: number;
  watchedCount: number;
}

/** An episode is a bare watched flag: it deliberately has no dates. */
export interface Episode {
  id: number;
  seasonId: number;
  number: number;
  title: string | null;
  airDate: string | null;
  watched: boolean;
}

export interface Tag {
  id: number;
  name: string;
}

/** A tag plus how many live entries carry it, for the filter dropdown. */
export interface TagCount {
  name: string;
  entryCount: number;
}

export interface Credit {
  id: number;
  role: string;
  name: string;
  position: number;
}

export interface NewCredit {
  role: string;
  name: string;
}

/** A provider identity such as `tmdb/95396`. Unique across the library. */
export interface ExternalId {
  source: string;
  externalId: string;
}

export type FieldKind = "text" | "number" | "date" | "boolean" | "select" | "url";

/** A user-defined field. `appliesTo` is `*` or a media type. */
export interface CustomField {
  id: number;
  key: string;
  label: string;
  kind: FieldKind;
  appliesTo: string;
  unit: string | null;
  options: string[];
  position: number;
}

/** A value in its canonical string form, which is also what exports carry. */
export interface FieldValue {
  key: string;
  value: string | null;
}

export interface FieldInput {
  label: string;
  key?: string | null;
  kind: FieldKind;
  appliesTo?: string | null;
  unit?: string | null;
  options?: string[];
}

export type EntrySort = "title" | "rating" | "created" | "finished" | "custom";

export interface EntryFilter {
  mediaType?: MediaType | null;
  category?: ShowCategory | null;
  status?: EntryStatus | null;
  grade?: Grade | "none" | null;
  tag?: string | null;
  search?: string | null;
  includeDeleted?: boolean | null;
  sort?: EntrySort;
  descending?: boolean | null;
  /** Field key used when `sort` is `custom`. */
  customField?: string | null;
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
  /** Absolute path of the covers directory, for building asset URLs. */
  coversDir: string;
  schemaVersion: number;
  supportedSchemaVersion: number;
  entryCount: number;
  integrity: string;
}

/** Metadata providers. ------------------------------------------------------------------ */

export interface Attribution {
  notice: string | null;
  url: string;
  label: string;
}

export interface ProviderInfo {
  id: string;
  label: string;
  mediaTypes: MediaType[];
  requiresKey: boolean;
  hasKey: boolean;
  attribution: Attribution | null;
}

export interface SearchHit {
  provider: string;
  externalId: string;
  title: string;
  year: number | null;
  subtitle: string | null;
  coverUrl: string | null;
}

export interface CreditDraft {
  role: string;
  name: string;
}

export interface ExternalIdDraft {
  source: string;
  externalId: string;
}

export interface EpisodeDraft {
  number: number;
  title: string | null;
  airDate: string | null;
}

export interface SeasonDraft {
  number: number;
  title: string | null;
  episodes: EpisodeDraft[];
}

export interface ProviderDetails {
  provider: string;
  externalId: string;
  title: string;
  originalTitle: string | null;
  releaseYear: number | null;
  description: string | null;
  coverUrl: string | null;
  runtimeMinutes: number | null;
  category: ShowCategory | null;
  credits: CreditDraft[];
  externalIds: ExternalIdDraft[];
  seasons: SeasonDraft[];
}

/** File importers for other services. ----------------------------------------------------- */

export interface ImporterInfo {
  id: string;
  label: string;
  mediaType: MediaType;
  extensions: string[];
  note: string;
}

export interface FileImportPreview {
  path: string;
  source: string;
  importer: string;
  total: number;
  duplicates: number;
  ready: number;
  warnings: string[];
}

export interface FileImportReport {
  source: string;
  added: number;
  skipped: number;
  failed: number;
  errors: string[];
}

/** Store library import (Steam, GOG). ----------------------------------------------------- */

export interface SteamSettings {
  steamId: string | null;
  persona: string | null;
  hasSession: boolean;
  hasKey: boolean;
}

export interface LibraryImportReport {
  source: string;
  added: number;
  skipped: number;
  failed: number;
  covers: number;
  errors: string[];
}

/** What an import did, so the UI can report it honestly. */
export interface ImportReport {
  source: string;
  added: number;
  skipped: number;
  failed: number;
  covers: number;
  errors: string[];
}

export interface BackupInfo {
  fileName: string;
  path: string;
  size: number;
}

/** Error shape serialized by the Rust `Error` enum. */
export interface AppError {
  code: string;
  message: string;
  detail: string | null;
}
