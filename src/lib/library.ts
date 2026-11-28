import type {
  Entry,
  EntryFilter,
  EntrySort,
  EntryStatus,
  Grade,
  MediaType,
  ShowCategory,
} from "./types";
import type { Option } from "../components/ui";

export const MEDIA_TYPE_LABELS: Record<MediaType, string> = {
  game: "Games",
  book: "Books",
  movie: "Movies",
  show: "Shows",
};

export const MEDIA_TYPE_LABELS_SINGULAR: Record<MediaType, string> = {
  game: "Game",
  book: "Book",
  movie: "Movie",
  show: "Show",
};

/** Status wording differs per type because the media differ. */
const STATUS_LABELS: Record<EntryStatus, string> = {
  not_played: "Not played",
  played: "Played",
  finished: "Finished",
  dropped: "Dropped",
  not_read: "Not read",
  read: "Read",
  not_watched: "Not watched",
  watched: "Watched",
};

export function statusLabel(status: EntryStatus): string {
  return STATUS_LABELS[status] ?? status;
}

export const MEDIA_TYPE_OPTIONS: Option<MediaType | "all">[] = [
  { value: "all", label: "All types" },
  { value: "game", label: "Games" },
  { value: "book", label: "Books" },
  { value: "movie", label: "Movies" },
  { value: "show", label: "Shows" },
];

export const CATEGORY_OPTIONS: Option<ShowCategory | "all">[] = [
  { value: "all", label: "Anime and TV" },
  { value: "anime", label: "Anime" },
  { value: "tv", label: "TV" },
];

export const SORT_OPTIONS: Option<EntrySort>[] = [
  { value: "title", label: "Title" },
  { value: "rating", label: "Rating" },
  { value: "created", label: "Time added" },
  { value: "finished", label: "Time completed" },
  { value: "custom", label: "Custom field" },
];

export const GRADE_FILTER_OPTIONS: Option<Grade | "none" | "any">[] = [
  { value: "any", label: "Any grade" },
  { value: "S", label: "S" },
  { value: "A", label: "A" },
  { value: "B", label: "B" },
  { value: "C", label: "C" },
  { value: "F", label: "F" },
  { value: "none", label: "Unrated" },
];

export function statusOptions(mediaType: MediaType | null): Option<EntryStatus | "any">[] {
  const any: Option<EntryStatus | "any"> = { value: "any", label: "Any status" };
  if (mediaType === "game") {
    return [any, ...(["not_played", "played", "finished", "dropped"] as EntryStatus[])
      .map((value) => ({ value, label: statusLabel(value) }))];
  }
  if (mediaType === "book") {
    return [any, ...(["not_read", "read", "finished", "dropped"] as EntryStatus[])
      .map((value) => ({ value, label: statusLabel(value) }))];
  }
  // Movies and shows share the watched vocabulary.
  return [any, ...(["not_watched", "watched", "dropped"] as EntryStatus[])
    .map((value) => ({ value, label: statusLabel(value) }))];
}

/** A media item is "finished" when its type-specific terminal status is reached. */
export function isFinished(entry: Entry): boolean {
  return entry.status === "finished" || entry.status === "watched";
}

export function isDropped(entry: Entry): boolean {
  return entry.status === "dropped";
}

export interface Summary {
  total: number;
  finished: number;
  dropped: number;
  inProgress: number;
  byGrade: Record<Grade | "none", number>;
}

/**
 * Counts for the summary strip. Computed from the entries currently listed, so
 * the numbers always describe what is on screen rather than the whole library.
 */
export function summarize(entries: Entry[]): Summary {
  const byGrade: Record<Grade | "none", number> = { S: 0, A: 0, B: 0, C: 0, F: 0, none: 0 };
  let finished = 0;
  let dropped = 0;

  for (const entry of entries) {
    byGrade[entry.grade ?? "none"] += 1;
    if (isFinished(entry)) finished += 1;
    if (isDropped(entry)) dropped += 1;
  }

  return {
    total: entries.length,
    finished,
    dropped,
    inProgress: entries.length - finished - dropped,
    byGrade,
  };
}

export interface LibraryState {
  mediaType: MediaType | "all";
  category: ShowCategory | "all";
  status: EntryStatus | "any";
  grade: Grade | "none" | "any";
  tag: string | "any";
  search: string;
  sort: EntrySort;
  descending: boolean;
  customField: string | "none";
}

export const DEFAULT_LIBRARY_STATE: LibraryState = {
  mediaType: "all",
  category: "all",
  status: "any",
  grade: "any",
  tag: "any",
  search: "",
  sort: "title",
  descending: false,
  customField: "none",
};

/** Translates the toolbar state into the backend filter. */
export function toFilter(state: LibraryState): EntryFilter {
  return {
    mediaType: state.mediaType === "all" ? null : state.mediaType,
    category: state.category === "all" ? null : state.category,
    status: state.status === "any" ? null : state.status,
    grade: state.grade === "any" ? null : state.grade,
    tag: state.tag === "any" ? null : state.tag,
    search: state.search.trim() === "" ? null : state.search.trim(),
    sort: state.sort,
    descending: state.descending,
    customField: state.sort === "custom" && state.customField !== "none" ? state.customField : null,
  };
}

/** Column labels for the list view, and which of them sort. */
export const LIST_COLUMNS = [
  { key: "title", label: "Name", sortable: true },
  { key: "mediaType", label: "Type", sortable: false },
  { key: "created", label: "Added", sortable: true },
  { key: "finished", label: "Completed", sortable: true },
  { key: "rating", label: "Score", sortable: true },
] as const;
