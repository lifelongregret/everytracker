import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Button,
  Dropdown,
  GradeBadge,
  MediaIcon,
  ScoreBadge,
  inputClass,
} from "../../components/ui";
import { coverUrl } from "../../lib/covers";
import { describeError } from "../../lib/errors";
import { formatDate, formatTitleWithYear } from "../../lib/format";
import { api } from "../../lib/ipc";
import {
  CATEGORY_OPTIONS,
  DEFAULT_LIBRARY_STATE,
  GRADE_FILTER_OPTIONS,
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
import type {
  CustomField,
  Entry,
  EntrySort,
  EntryStatus,
  Grade,
  MediaType,
  ShowCategory,
  TagCount,
} from "../../lib/types";

export type LibraryViewMode = "grid" | "list";

interface Props {
  version: number;
  coversDir: string | null;
  onOpenEntry: (entry: Entry) => void;
  onCreate: () => void;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
}

const STATUSES_BY_TYPE: Record<MediaType, EntryStatus[]> = {
  game: ["not_played", "played", "finished", "dropped"],
  book: ["not_read", "read", "finished", "dropped"],
  movie: ["not_watched", "watched", "dropped"],
  show: ["not_watched", "watched", "dropped"],
};

export function LibraryView({
  version,
  coversDir,
  onOpenEntry,
  onCreate,
  onError,
  onNotice,
}: Props) {
  const [state, setState] = useState<LibraryState>(DEFAULT_LIBRARY_STATE);
  const [search, setSearch] = useState("");
  const [entries, setEntries] = useState<Entry[]>([]);
  const [tags, setTags] = useState<TagCount[]>([]);
  const [fields, setFields] = useState<CustomField[]>([]);
  const [view, setView] = useState<LibraryViewMode>("grid");
  const [loading, setLoading] = useState(true);
  const [everLoaded, setEverLoaded] = useState(false);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);

  // Typing should not fire a query per keystroke.
  useEffect(() => {
    const timer = setTimeout(() => {
      setState((previous) => (previous.search === search ? previous : { ...previous, search }));
    }, 200);
    return () => clearTimeout(timer);
  }, [search]);

  const load = useCallback(async () => {
    try {
      const [nextEntries, nextTags, nextFields] = await Promise.all([
        api.listEntries(toFilter(state)),
        api.listTags(),
        api.listCustomFields(),
      ]);
      setEntries(nextEntries);
      setTags(nextTags);
      setFields(nextFields);
      // Drop selections that are no longer visible.
      setSelected((previous) => {
        const visible = new Set(nextEntries.map((entry) => entry.id));
        const kept = [...previous].filter((id) => visible.has(id));
        return kept.length === previous.size ? previous : new Set(kept);
      });
    } catch (cause) {
      onError(describeError(cause));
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

  /** Applies one field change to one entry, then refreshes the list. */
  async function updateOne(id: number, patchBody: Parameters<typeof api.updateEntry>[1]) {
    setBusy(true);
    try {
      await api.updateEntry(id, patchBody);
      await load();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  const selectedEntries = entries.filter((entry) => selected.has(entry.id));
  const sharedType =
    selectedEntries.length > 0 &&
    selectedEntries.every((entry) => entry.mediaType === selectedEntries[0]?.mediaType)
      ? (selectedEntries[0]?.mediaType ?? null)
      : null;

  async function bulkStatus(status: EntryStatus) {
    setBusy(true);
    try {
      for (const entry of selectedEntries) {
        await api.updateEntry(entry.id, { status });
      }
      onNotice(`${selectedEntries.length} set to ${statusLabel(status).toLowerCase()}`);
      setSelected(new Set());
      await load();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  async function bulkTrash() {
    if (!confirm(`Move ${selectedEntries.length} entries to the trash?`)) return;
    setBusy(true);
    try {
      for (const entry of selectedEntries) {
        await api.deleteEntry(entry.id);
      }
      onNotice(`${selectedEntries.length} moved to the trash`);
      setSelected(new Set());
      await load();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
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

        {state.sort === "custom" && (
          <Dropdown
            label="Sort field"
            value={state.customField}
            options={[
              { value: "none", label: "Choose field…" },
              ...fields
                .filter(
                  (field) =>
                    state.mediaType === "all" ||
                    field.appliesTo === "*" ||
                    field.appliesTo === state.mediaType,
                )
                .map((field) => ({ value: field.key, label: field.label })),
            ]}
            onChange={(customField) => patch({ customField })}
          />
        )}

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
          {selected.size > 0 ? (
            // Selection mode replaces the view controls rather than adding a row:
            // the toolbar keeps its height and the list never jumps.
            <div className="flex items-center gap-1.5" role="group" aria-label="Selection actions">
              <span className="pr-1 text-xs font-medium text-ink-100">{selected.size} selected</span>

              {sharedType && sharedType !== "show" ? (
                <select
                  aria-label="Set status for selected"
                  value=""
                  disabled={busy}
                  onChange={(event) => {
                    if (event.target.value) void bulkStatus(event.target.value as EntryStatus);
                  }}
                  className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-xs text-ink-100"
                >
                  <option value="">Set status…</option>
                  {STATUSES_BY_TYPE[sharedType].map((status) => (
                    <option key={status} value={status}>
                      {statusLabel(status)}
                    </option>
                  ))}
                </select>
              ) : (
                <span className="text-xs text-ink-500">
                  {sharedType === "show"
                    ? "A show's status follows its seasons"
                    : "One type at a time for status"}
                </span>
              )}

              <Button variant="danger" onClick={() => void bulkTrash()} disabled={busy}>
                Move to trash
              </Button>
              <button
                type="button"
                onClick={() => setSelected(new Set())}
                className="rounded-md px-2 py-1.5 text-xs text-ink-400 hover:bg-surface-800 hover:text-ink-100"
              >
                Clear
              </button>
            </div>
          ) : (
            <>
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
                      view === mode
                        ? "bg-surface-700 text-ink-100"
                        : "text-ink-500 hover:bg-surface-800"
                    }`}
                  >
                    {mode === "grid" ? "▦" : "☰"}
                  </button>
                ))}
              </div>
              <Button variant="primary" onClick={onCreate}>
                + Add
              </Button>
            </>
          )}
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
                <th className="w-8 py-2 pr-2">
                  <input
                    type="checkbox"
                    aria-label="Select all"
                    checked={entries.length > 0 && selected.size === entries.length}
                    onChange={(event) =>
                      setSelected(
                        event.target.checked ? new Set(entries.map((entry) => entry.id)) : new Set(),
                      )
                    }
                  />
                </th>
                <SortableHeader label="Name" sortKey="title" state={state} onSort={sortBy} />
                <th className="py-2 pr-4 font-medium">Type</th>
                <th className="py-2 pr-4 font-medium">Status</th>
                <SortableHeader label="Added" sortKey="created" state={state} onSort={sortBy} />
                <SortableHeader label="Completed" sortKey="finished" state={state} onSort={sortBy} />
                <SortableHeader label="Score" sortKey="rating" state={state} onSort={sortBy} />
              </tr>
            </thead>
            <tbody>
              {entries.map((entry) => (
                <EntryRow
                  key={entry.id}
                  entry={entry}
                  busy={busy}
                  selected={selected.has(entry.id)}
                  onToggleSelected={() =>
                    setSelected((previous) => {
                      const next = new Set(previous);
                      if (next.has(entry.id)) next.delete(entry.id);
                      else next.add(entry.id);
                      return next;
                    })
                  }
                  onOpen={() => onOpenEntry(entry)}
                  onStatus={(status) => void updateOne(entry.id, { status })}
                  onRating={(rating) => void updateOne(entry.id, { rating })}
                />
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

function SortableHeader({
  label,
  sortKey,
  state,
  onSort,
}: {
  label: string;
  sortKey: EntrySort;
  state: LibraryState;
  onSort: (key: EntrySort) => void;
}) {
  return (
    <th className="py-2 pr-4 font-medium">
      <button
        type="button"
        onClick={() => onSort(sortKey)}
        className={`inline-flex items-center gap-1 hover:text-ink-100 ${
          state.sort === sortKey ? "text-ink-100" : ""
        }`}
      >
        {label}
        {state.sort === sortKey && <span>{state.descending ? "↓" : "↑"}</span>}
      </button>
    </th>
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
    <button type="button" onClick={onOpen} className="group block w-full text-left" title={title}>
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

        {url && !broken && (
          <div className="absolute inset-0 bg-gradient-to-b from-black/40 via-transparent to-black/30" />
        )}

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
      </div>

      <p className="mt-1.5 truncate text-xs text-ink-300 group-hover:text-ink-100">{title}</p>
    </button>
  );
}

function EntryRow({
  entry,
  busy,
  selected,
  onToggleSelected,
  onOpen,
  onStatus,
  onRating,
}: {
  entry: Entry;
  busy: boolean;
  selected: boolean;
  onToggleSelected: () => void;
  onOpen: () => void;
  onStatus: (status: EntryStatus) => void;
  onRating: (rating: number | null) => void;
}) {
  function openUnlessInteractive(event: React.MouseEvent<HTMLTableRowElement>) {
    if ((event.target as HTMLElement).closest("select, input, button")) return;
    onOpen();
  }

  return (
    <tr
      onClick={openUnlessInteractive}
      onKeyDown={(event) => {
        if (event.key === "Enter" && !(event.target as HTMLElement).closest("select, input")) onOpen();
      }}
      className={`border-b border-surface-800/60 hover:bg-surface-800/50 ${
        selected ? "bg-surface-800/60" : ""
      }`}
    >
      <td className="py-1.5 pr-2">
        <input
          type="checkbox"
          aria-label={`Select ${entry.title}`}
          checked={selected}
          onChange={onToggleSelected}
        />
      </td>
      <td className="cursor-pointer py-1.5 pr-4">
        <span className="flex items-center gap-2 text-ink-100">
          <span className="text-ink-500">
            <MediaIcon mediaType={entry.mediaType} category={entry.category} />
          </span>
          <span className="truncate">{formatTitleWithYear(entry.title, entry.releaseYear)}</span>
          {isFinished(entry) && <span className="text-[10px] text-ok">●</span>}
          {isDropped(entry) && <span className="text-[10px] text-danger">●</span>}
        </span>
      </td>
      <td className="py-1.5 pr-4 text-xs text-ink-500">
        {entry.category === "anime"
          ? "Anime"
          : entry.category === "tv"
            ? "TV"
            : MEDIA_TYPE_LABELS[entry.mediaType]}
      </td>
      <td className="py-1.5 pr-4">
        {entry.mediaType === "show" ? (
          <span className="text-xs text-ink-500" title="A show's status follows its seasons">
            {statusLabel(entry.status)} · derived
          </span>
        ) : (
          <select
            aria-label={`Status for ${entry.title}`}
            value={entry.status}
            disabled={busy}
            onChange={(event) => onStatus(event.target.value as EntryStatus)}
            className="rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-ink-300 hover:border-surface-600"
          >
            {STATUSES_BY_TYPE[entry.mediaType].map((status) => (
              <option key={status} value={status}>
                {statusLabel(status)}
              </option>
            ))}
          </select>
        )}
      </td>
      <td className="py-1.5 pr-4 text-xs text-ink-300 tabular-nums">{formatDate(entry.createdAt)}</td>
      <td className="py-1.5 pr-4 text-xs text-ink-300 tabular-nums">{formatDate(entry.finishedOn)}</td>
      <td className="py-1.5 pr-4">
        <span className="flex items-center gap-2">
          <select
            aria-label={`Rating for ${entry.title}`}
            value={entry.rating === null ? "" : String(entry.rating)}
            disabled={busy}
            onChange={(event) => onRating(event.target.value === "" ? null : Number(event.target.value))}
            className="w-16 rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-ink-300 hover:border-surface-600"
          >
            <option value="">—</option>
            {Array.from({ length: 10 }, (_, index) => index + 1).map((value) => (
              <option key={value} value={value}>
                {`${value}/10`}
              </option>
            ))}
          </select>
          <GradeBadge grade={entry.grade} />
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
