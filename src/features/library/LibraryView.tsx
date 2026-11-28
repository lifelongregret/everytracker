import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Button,
  Dropdown,
  GradeBadge,
  MediaIcon,
  ProgressBar,
  ScoreBadge,
  inputClass,
} from "../../components/ui";
import { coverUrl } from "../../lib/covers";
import { formatDate, formatTitleWithYear } from "../../lib/format";
import { api } from "../../lib/ipc";
import {
  CATEGORY_OPTIONS,
  DEFAULT_LIBRARY_STATE,
  GRADE_FILTER_OPTIONS,
  LIST_COLUMNS,
  MEDIA_TYPE_LABELS,
  MEDIA_TYPE_OPTIONS,
  SORT_OPTIONS,
  isDropped,
  isFinished,
  statusLabel,
  statusOptions,
  summarize,
  toFilter,
} from "../../lib/library";
import type { LibraryState } from "../../lib/library";
import type { Entry, EntrySort, Grade, MediaType, ShowCategory, TagCount } from "../../lib/types";

export type LibraryViewMode = "grid" | "list";

interface Props {
  version: number;
  coversDir: string | null;
  onOpenEntry: (entry: Entry) => void;
  onCreate: () => void;
  onError: (message: string) => void;
}

export function LibraryView({ version, coversDir, onOpenEntry, onCreate, onError }: Props) {
  const [state, setState] = useState<LibraryState>(DEFAULT_LIBRARY_STATE);
  const [search, setSearch] = useState("");
  const [entries, setEntries] = useState<Entry[]>([]);
  const [tags, setTags] = useState<TagCount[]>([]);
  const [view, setView] = useState<LibraryViewMode>("grid");
  const [loading, setLoading] = useState(true);
  const [everLoaded, setEverLoaded] = useState(false);

  // Typing should not fire a query per keystroke.
  useEffect(() => {
    const timer = setTimeout(() => {
      setState((previous) => (previous.search === search ? previous : { ...previous, search }));
    }, 200);
    return () => clearTimeout(timer);
  }, [search]);

  const load = useCallback(async () => {
    try {
      const [nextEntries, nextTags] = await Promise.all([
        api.listEntries(toFilter(state)),
        api.listTags(),
      ]);
      setEntries(nextEntries);
      setTags(nextTags);
    } catch (cause) {
      onError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
      setEverLoaded(true);
    }
  }, [state, onError]);

  useEffect(() => {
    void load();
  }, [load, version]);

  const summary = useMemo(() => summarize(entries), [entries]);
  const hasFilters =
    state.mediaType !== "all" ||
    state.category !== "all" ||
    state.status !== "any" ||
    state.grade !== "any" ||
    state.tag !== "any" ||
    state.search.trim() !== "";

  function patch(next: Partial<LibraryState>) {
    setState((previous) => ({ ...previous, ...next }));
  }

  function sortBy(key: EntrySort) {
    setState((previous) =>
      previous.sort === key
        ? { ...previous, descending: !previous.descending }
        : { ...previous, sort: key, descending: false },
    );
  }

  const tagOptions = [
    { value: "any", label: "Any tag" },
    ...tags.map((tag) => ({ value: tag.name, label: `${tag.name} (${tag.entryCount})` })),
  ];

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-surface-800 px-5 py-3">
        <div className="relative min-w-48 flex-1">
          <input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search titles, notes and tags…"
            aria-label="Search"
            className={`${inputClass} pl-8`}
          />
          <span className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-500">
            ⌕
          </span>
        </div>

        <Dropdown
          label="Media type"
          value={state.mediaType}
          options={MEDIA_TYPE_OPTIONS}
          onChange={(mediaType) => patch({ mediaType, category: "all", status: "any" })}
        />

        {state.mediaType === "show" && (
          <Dropdown
            label="Show category"
            value={state.category}
            options={CATEGORY_OPTIONS}
            onChange={(category: ShowCategory | "all") => patch({ category })}
          />
        )}

        <Dropdown
          label="Status"
          value={state.status}
          options={statusOptions(state.mediaType === "all" ? null : state.mediaType)}
          onChange={(status) => patch({ status })}
        />

        <Dropdown
          label="Grade"
          value={state.grade}
          options={GRADE_FILTER_OPTIONS}
          onChange={(grade: Grade | "none" | "any") => patch({ grade })}
        />

        {tags.length > 0 && (
          <Dropdown label="Tag" value={state.tag} options={tagOptions} onChange={(tag) => patch({ tag })} />
        )}

        <Dropdown
          label="Sort by"
          value={state.sort}
          options={SORT_OPTIONS}
          onChange={(sort: EntrySort) => patch({ sort })}
        />

        <button
          type="button"
          onClick={() => patch({ descending: !state.descending })}
          title={state.descending ? "Descending" : "Ascending"}
          aria-label={state.descending ? "Sort descending" : "Sort ascending"}
          className="rounded-md border border-surface-600 px-2 py-1.5 text-sm text-ink-300 hover:bg-surface-800"
        >
          {state.descending ? "↓" : "↑"}
        </button>

        <div className="ml-auto flex items-center gap-1.5">
          <div className="flex overflow-hidden rounded-md border border-surface-600">
            {(["grid", "list"] as const).map((mode) => (
              <button
                key={mode}
                type="button"
                onClick={() => setView(mode)}
                aria-pressed={view === mode}
                aria-label={mode === "grid" ? "Grid view" : "List view"}
                title={mode === "grid" ? "Grid view" : "List view"}
                className={`px-2.5 py-1.5 text-sm ${
                  view === mode ? "bg-surface-700 text-ink-100" : "text-ink-500 hover:bg-surface-800"
                }`}
              >
                {mode === "grid" ? "▦" : "☰"}
              </button>
            ))}
          </div>
          <Button variant="primary" onClick={onCreate}>
            + Add
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-x-5 gap-y-1 border-b border-surface-800 px-5 py-2 text-xs text-ink-300">
        <span className="font-medium text-ink-100">{summary.total} items</span>
        <span>{summary.finished} finished</span>
        <span>{summary.inProgress} unfinished</span>
        <span>{summary.dropped} dropped</span>
        <span className="text-ink-500">
          {(["S", "A", "B", "C", "F"] as Grade[])
            .map((grade) => `${grade}${summary.byGrade[grade]}`)
            .join(" · ")}
          {summary.byGrade.none > 0 && ` · unrated ${summary.byGrade.none}`}
        </span>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        {loading && !everLoaded ? (
          <p className="text-sm text-ink-500">Loading…</p>
        ) : entries.length === 0 ? (
          <EmptyState
            hasFilters={hasFilters}
            onCreate={onCreate}
            onClear={() => {
              setSearch("");
              setState(DEFAULT_LIBRARY_STATE);
            }}
          />
        ) : view === "grid" ? (
          <ul className="grid grid-cols-[repeat(auto-fill,minmax(140px,1fr))] gap-x-4 gap-y-6">
            {entries.map((entry) => (
              <li key={entry.id}>
                <EntryCard
                  entry={entry}
                  coversDir={coversDir}
                  onOpen={() => onOpenEntry(entry)}
                />
              </li>
            ))}
          </ul>
        ) : (
          <table className="w-full border-collapse text-sm">
            <thead>
              <tr className="border-b border-surface-800 text-left text-xs uppercase tracking-wide text-ink-500">
                {LIST_COLUMNS.map((column) => (
                  <th key={column.key} className="py-2 pr-4 font-medium">
                    {column.sortable ? (
                      <button
                        type="button"
                        onClick={() => sortBy(column.key as EntrySort)}
                        className={`inline-flex items-center gap-1 hover:text-ink-100 ${
                          state.sort === column.key ? "text-ink-100" : ""
                        }`}
                      >
                        {column.label}
                        {state.sort === column.key && <span>{state.descending ? "↓" : "↑"}</span>}
                      </button>
                    ) : (
                      column.label
                    )}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {entries.map((entry) => (
                <EntryRow key={entry.id} entry={entry} onOpen={() => onOpenEntry(entry)} />
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

function EntryCard({
  entry,
  coversDir,
  onOpen,
}: {
  entry: Entry;
  coversDir: string | null;
  onOpen: () => void;
}) {
  const title = formatTitleWithYear(entry.title, entry.releaseYear);
  const url = coverUrl(coversDir, entry.coverPath);
  const [broken, setBroken] = useState(false);

  return (
    <button
      type="button"
      onClick={onOpen}
      className="group block w-full text-left"
      title={title}
    >
      <div className="relative aspect-[2/3] w-full overflow-hidden rounded-lg border border-surface-700 bg-gradient-to-br from-surface-800 to-surface-900 transition group-hover:border-surface-600">
        {url && !broken ? (
          <img
            src={url}
            alt=""
            loading="lazy"
            onError={() => setBroken(true)}
            className="absolute inset-0 h-full w-full object-cover"
          />
        ) : (
          <div className="absolute inset-0 flex items-center justify-center text-ink-500/50">
            <MediaIcon mediaType={entry.mediaType} category={entry.category} className="h-10 w-10" />
          </div>
        )}

        {/* A cover makes the badges hard to read, so darken the corners. */}
        {url && !broken && <div className="absolute inset-0 bg-gradient-to-b from-black/40 via-transparent to-black/30" />}

        <div className="absolute top-1.5 left-1.5">
          <ScoreBadge rating={entry.rating} />
        </div>
        <div className="absolute top-1.5 right-1.5">
          <GradeBadge grade={entry.grade} />
        </div>

        <div
          className="absolute right-1.5 bottom-1.5 text-ink-100/80"
          title={entry.category ?? entry.mediaType}
        >
          <MediaIcon mediaType={entry.mediaType} category={entry.category} />
        </div>

        {entry.progressRatio !== null && (
          <div className="absolute inset-x-0 bottom-0">
            <ProgressBar ratio={entry.progressRatio} />
          </div>
        )}
      </div>

      <p className="mt-1.5 truncate text-xs text-ink-300 group-hover:text-ink-100">{title}</p>
    </button>
  );
}

function EntryRow({ entry, onOpen }: { entry: Entry; onOpen: () => void }) {
  const status = statusLabel(entry.status);

  return (
    <tr
      onClick={onOpen}
      tabIndex={0}
      onKeyDown={(event) => {
        if (event.key === "Enter") onOpen();
      }}
      className="cursor-pointer border-b border-surface-800/60 hover:bg-surface-800/50"
    >
      <td className="py-2 pr-4">
        <span className="flex items-center gap-2 text-ink-100">
          <span className="text-ink-500">
            <MediaIcon mediaType={entry.mediaType} category={entry.category} />
          </span>
          <span className="truncate">{formatTitleWithYear(entry.title, entry.releaseYear)}</span>
          {isFinished(entry) && <span className="text-[10px] text-emerald-400">●</span>}
          {isDropped(entry) && <span className="text-[10px] text-red-400">●</span>}
        </span>
      </td>
      <td className="py-2 pr-4 text-xs text-ink-500">
        {entry.category === "anime" ? "Anime" : entry.category === "tv" ? "TV" : MEDIA_TYPE_LABELS[entry.mediaType as MediaType]}
      </td>
      <td className="py-2 pr-4 text-xs text-ink-300 tabular-nums">{formatDate(entry.createdAt)}</td>
      <td className="py-2 pr-4 text-xs text-ink-300 tabular-nums">{formatDate(entry.finishedOn)}</td>
      <td className="py-2 pr-4">
        <span className="flex items-center gap-2">
          <span className="w-12 text-xs tabular-nums text-ink-300">
            {entry.rating === 10 ? "★" : entry.rating ? `${entry.rating}/10` : "—"}
          </span>
          <GradeBadge grade={entry.grade} />
          <span className="text-xs text-ink-500">{status}</span>
        </span>
      </td>
    </tr>
  );
}

function EmptyState({
  hasFilters,
  onCreate,
  onClear,
}: {
  hasFilters: boolean;
  onCreate: () => void;
  onClear: () => void;
}) {
  if (hasFilters) {
    return (
      <div className="mx-auto max-w-md py-16 text-center">
        <p className="text-sm text-ink-300">Nothing matches those filters.</p>
        <div className="mt-3">
          <Button onClick={onClear}>Clear filters</Button>
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-md py-16 text-center">
      <p className="text-base text-ink-100">Your shelf is empty.</p>
      <p className="mt-1 text-sm text-ink-500">
        Add a game, book, movie or show — manually, with no account and no network.
      </p>
      <div className="mt-4">
        <Button variant="primary" onClick={onCreate}>
          Add your first entry
        </Button>
      </div>
    </div>
  );
}
