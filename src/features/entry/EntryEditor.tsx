import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button, Dialog, Field, inputClass } from "../../components/ui";
import { coverUrl } from "../../lib/covers";
import { formatTitleWithYear } from "../../lib/format";
import { describeError } from "../../lib/errors";
import { api } from "../../lib/ipc";
import { MEDIA_TYPE_LABELS_SINGULAR } from "../../lib/library";
import { DEFAULT_STATUS, MEDIA_TYPES } from "../../lib/types";
import type {
  Credit,
  CustomField,
  Entry,
  EntryPatch,
  EntryStatus,
  MediaType,
  NewCredit,
  ProgressUnit,
  ShowCategory,
} from "../../lib/types";
import { MetadataDialog } from "../metadata/MetadataDialog";
import { ShowsEditor } from "./ShowsEditor";

const UNIT_LABELS: Record<ProgressUnit, string> = {
  pages: "pages",
  episodes: "episodes",
  hours: "hours",
};

function defaultUnit(mediaType: MediaType): ProgressUnit {
  if (mediaType === "book") return "pages";
  if (mediaType === "game") return "hours";
  if (mediaType === "show") return "episodes";
  return "hours";
}

const STATUS_CHOICES: Record<MediaType, EntryStatus[]> = {
  game: ["not_played", "played", "finished", "dropped"],
  book: ["not_read", "read", "finished", "dropped"],
  movie: ["not_watched", "watched", "dropped"],
  show: ["not_watched", "watched", "dropped"],
};

const STATUS_TEXT: Record<EntryStatus, string> = {
  not_played: "Not played",
  played: "Played",
  finished: "Finished",
  dropped: "Dropped",
  not_read: "Not read",
  read: "Read",
  not_watched: "Not watched",
  watched: "Watched",
};

interface FormState {
  title: string;
  originalTitle: string;
  releaseYear: string;
  description: string;
  status: EntryStatus;
  rating: number | null;
  progress: string;
  progressUnit: ProgressUnit;
  totalUnits: string;
  runtimeMinutes: string;
  startedOn: string;
  finishedOn: string;
  notes: string;
  category: ShowCategory | "none";
}

function formFrom(entry: Entry): FormState {
  return {
    title: entry.title,
    originalTitle: entry.originalTitle ?? "",
    releaseYear: entry.releaseYear === null ? "" : String(entry.releaseYear),
    description: entry.description ?? "",
    status: entry.status,
    rating: entry.rating,
    progress: entry.progress === null ? "" : String(entry.progress),
    progressUnit: (entry.progressUnit as ProgressUnit | null) ?? defaultUnit(entry.mediaType),
    totalUnits: entry.totalUnits === null ? "" : String(entry.totalUnits),
    runtimeMinutes: entry.runtimeMinutes === null ? "" : String(entry.runtimeMinutes),
    startedOn: entry.startedOn ?? "",
    finishedOn: entry.finishedOn ?? "",
    notes: entry.notes ?? "",
    category: entry.category ?? "none",
  };
}

function numberOrNull(value: string): number | null {
  const trimmed = value.trim();
  if (trimmed === "") return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

interface Props {
  entryId: number | null;
  coversDir: string | null;
  onClose: () => void;
  onSaved: () => void;
  onError: (message: string) => void;
}

export function EntryEditor({ entryId, coversDir, onClose, onSaved, onError }: Props) {
  const [currentId, setCurrentId] = useState<number | null>(entryId);
  const [entry, setEntry] = useState<Entry | null>(null);
  const [form, setForm] = useState<FormState | null>(null);
  const [tags, setTags] = useState<string[]>([]);
  const [tagDraft, setTagDraft] = useState("");
  const [credits, setCredits] = useState<NewCredit[]>([]);
  const [fields, setFields] = useState<CustomField[]>([]);
  const [fieldValues, setFieldValues] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [findOpen, setFindOpen] = useState(false);

  // Create mode: what is needed before an entry exists.
  const [newTitle, setNewTitle] = useState("");
  const [newType, setNewType] = useState<MediaType>("game");
  const [newYear, setNewYear] = useState("");
  const [newCategory, setNewCategory] = useState<ShowCategory | "none">("none");

  const loadEntry = useCallback(
    async (id: number) => {
      try {
        const [loaded, loadedTags, loadedCredits, allFields, values] = await Promise.all([
          api.getEntry(id),
          api.entryTags(id),
          api.entryCredits(id),
          api.listCustomFields(),
          api.entryFieldValues(id),
        ]);
        setEntry(loaded);
        setForm(formFrom(loaded));
        setTags(loadedTags.map((tag) => tag.name));
        setCredits(loadedCredits.map((credit: Credit) => ({ role: credit.role, name: credit.name })));

        // Only the fields that apply to this media type are shown.
        const applicable = allFields.filter(
          (field) => field.appliesTo === "*" || field.appliesTo === loaded.mediaType,
        );
        setFields(applicable);
        setFieldValues(
          Object.fromEntries(
            values.map((value) => [value.key, value.value ?? ""]),
          ),
        );
      } catch (cause) {
        onError(describeError(cause));
      }
    },
    [onError],
  );

  useEffect(() => {
    if (currentId !== null) void loadEntry(currentId);
  }, [currentId, loadEntry]);

  function patch(next: Partial<FormState>) {
    setForm((previous) => (previous ? { ...previous, ...next } : previous));
  }

  async function create() {
    const title = newTitle.trim();
    if (title === "") {
      setProblem("A title is required.");
      return;
    }
    const year = newYear.trim() === "" ? null : Number(newYear);
    if (year !== null && (!Number.isInteger(year) || year < 1000 || year > 2999)) {
      setProblem("Release year must be a four digit number.");
      return;
    }

    setSaving(true);
    setProblem(null);
    try {
      const created = await api.createEntry({
        mediaType: newType,
        category: newType === "show" && newCategory !== "none" ? newCategory : null,
        title,
        releaseYear: year,
        status: DEFAULT_STATUS[newType],
      });
      setCurrentId(created.id);
      onSaved();
    } catch (cause) {
      setProblem(describeError(cause));
    } finally {
      setSaving(false);
    }
  }

  async function save() {
    if (!form || currentId === null || !entry) return;

    const title = form.title.trim();
    if (title === "") {
      setProblem("A title is required.");
      return;
    }
    const year = numberOrNull(form.releaseYear);
    if (year !== null && (!Number.isInteger(year) || year < 1000 || year > 2999)) {
      setProblem("Release year must be four digit.");
      return;
    }
    if (form.rating !== null && (form.rating < 1 || form.rating > 10)) {
      setProblem("A rating is between 1 and 10.");
      return;
    }

    const patchBody: EntryPatch = {
      title,
      originalTitle: form.originalTitle.trim() === "" ? null : form.originalTitle.trim(),
      releaseYear: year,
      description: form.description.trim() === "" ? null : form.description,
      rating: form.rating,
      progress: numberOrNull(form.progress),
      progressUnit: form.progressUnit,
      totalUnits: numberOrNull(form.totalUnits),
      runtimeMinutes: numberOrNull(form.runtimeMinutes),
      startedOn: form.startedOn === "" ? null : form.startedOn,
      finishedOn: form.finishedOn === "" ? null : form.finishedOn,
      notes: form.notes.trim() === "" ? null : form.notes,
    };

    // A show's status follows its seasons, so it is never sent.
    if (entry.mediaType !== "show") {
      patchBody.status = form.status;
    }
    if (entry.mediaType === "show") {
      patchBody.category = form.category === "none" ? null : form.category;
    }

    setSaving(true);
    setProblem(null);
    try {
      await api.updateEntry(currentId, patchBody);
      await api.setEntryTags(currentId, tags);
      await api.setEntryCredits(
        currentId,
        credits.filter((credit) => credit.role.trim() !== "" || credit.name.trim() !== ""),
      );
      await api.setEntryFieldValues(
        currentId,
        fields.map((field) => {
          const raw = fieldValues[field.key] ?? "";
          return { key: field.key, value: raw.trim() === "" ? null : raw };
        }),
      );
      await loadEntry(currentId);
      onSaved();
    } catch (cause) {
      setProblem(describeError(cause));
    } finally {
      setSaving(false);
    }
  }

  async function remove() {
    if (currentId === null) return;
    if (!confirm("Move this entry to the trash? You can restore it later.")) return;
    try {
      await api.deleteEntry(currentId);
      onSaved();
      onClose();
    } catch (cause) {
      setProblem(describeError(cause));
    }
  }

  const title =
    currentId === null
      ? "Add entry"
      : entry
        ? formatTitleWithYear(entry.title, entry.releaseYear)
        : "Loading…";

  return (
    <Dialog
      wide
      title={title}
      subtitle={
        entry ? `${MEDIA_TYPE_LABELS_SINGULAR[entry.mediaType]}${entry.category ? ` · ${entry.category}` : ""}` : undefined
      }
      onClose={onClose}
      footer={
        currentId === null ? (
          <>
            <Button onClick={onClose}>Cancel</Button>
            <Button variant="primary" onClick={() => void create()} disabled={saving}>
              {saving ? "Creating…" : "Create"}
            </Button>
          </>
        ) : (
          <>
            <Button variant="danger" onClick={() => void remove()}>
              Move to trash
            </Button>
            <span className="flex-1" />
            <Button onClick={onClose}>Close</Button>
            <Button variant="primary" onClick={() => void save()} disabled={saving}>
              {saving ? "Saving…" : "Save"}
            </Button>
          </>
        )
      }
    >
      {problem && (
        <div role="alert" className="mb-4 rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-sm text-red-200">
          {problem}
        </div>
      )}

      {currentId === null ? (
        <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-56 flex-1">
            <Field label="Title">
              <input
                value={newTitle}
                onChange={(event) => setNewTitle(event.target.value)}
                placeholder="Dune"
                className={inputClass}
              />
            </Field>
          </div>
          <Field label="Type">
            <select
              value={newType}
              onChange={(event) => setNewType(event.target.value as MediaType)}
              className={inputClass}
            >
              {MEDIA_TYPES.map((type) => (
                <option key={type} value={type}>
                  {MEDIA_TYPE_LABELS_SINGULAR[type]}
                </option>
              ))}
            </select>
          </Field>
          {newType === "show" && (
            <Field label="Category">
              <select
                value={newCategory}
                onChange={(event) => setNewCategory(event.target.value as ShowCategory | "none")}
                className={inputClass}
              >
                <option value="none">Unset</option>
                <option value="anime">Anime</option>
                <option value="tv">TV</option>
              </select>
            </Field>
          )}
          <Field label="Release year">
            <input
              value={newYear}
              onChange={(event) => setNewYear(event.target.value)}
              inputMode="numeric"
              placeholder="2021"
              className={`${inputClass} w-28`}
            />
          </Field>
          <p className="w-full text-xs text-ink-500">
            Create the entry first; tags, credits, seasons and dates appear right after.
          </p>
        </div>
      ) : !form || !entry ? (
        <p className="text-sm text-ink-500">Loading…</p>
      ) : (
        <div className="flex flex-col gap-6">
          <section className="flex items-start gap-4">
            <div className="relative aspect-[2/3] w-24 shrink-0 overflow-hidden rounded-lg border border-surface-700 bg-gradient-to-br from-surface-800 to-surface-900">
              {coverUrl(coversDir, entry.coverPath) ? (
                <img
                  src={coverUrl(coversDir, entry.coverPath) ?? undefined}
                  alt=""
                  className="h-full w-full object-cover"
                />
              ) : (
                <div className="flex h-full items-center justify-center text-ink-500/50">
                  <span className="text-2xl">▦</span>
                </div>
              )}
            </div>
            <div className="flex flex-col gap-2">
              <Button onClick={() => setFindOpen(true)}>Find online…</Button>
              <Button
                onClick={async () => {
                  const chosen = await open({
                    multiple: false,
                    directory: false,
                    title: "Choose a cover image",
                    filters: [
                      { name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp"] },
                    ],
                  });
                  if (typeof chosen !== "string") return;
                  try {
                    await api.setCover(entry.id, chosen);
                    await loadEntry(entry.id);
                    onSaved();
                  } catch (cause) {
                    setProblem(describeError(cause));
                  }
                }}
              >
                {entry.coverPath ? "Replace cover…" : "Set cover…"}
              </Button>
              {entry.coverPath && (
                <Button
                  variant="danger"
                  onClick={async () => {
                    try {
                      await api.clearCover(entry.id);
                      await loadEntry(entry.id);
                      onSaved();
                    } catch (cause) {
                      setProblem(describeError(cause));
                    }
                  }}
                >
                  Remove cover
                </Button>
              )}
              <p className="max-w-56 text-xs text-ink-500">
                Stored locally, scaled to {900}px and re-encoded so any source format works.
              </p>
            </div>
          </section>

          <section className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <Field label="Title">
              <input
                value={form.title}
                onChange={(event) => patch({ title: event.target.value })}
                className={inputClass}
              />
            </Field>
            <Field label="Original title">
              <input
                value={form.originalTitle}
                onChange={(event) => patch({ originalTitle: event.target.value })}
                className={inputClass}
              />
            </Field>
            <Field label="Release year">
              <input
                value={form.releaseYear}
                onChange={(event) => patch({ releaseYear: event.target.value })}
                inputMode="numeric"
                className={inputClass}
              />
            </Field>
            {entry.mediaType === "show" ? (
              <Field label="Category" hint="Anime and TV share the show type.">
                <select
                  value={form.category}
                  onChange={(event) => patch({ category: event.target.value as ShowCategory | "none" })}
                  className={inputClass}
                >
                  <option value="none">Unset</option>
                  <option value="anime">Anime</option>
                  <option value="tv">TV</option>
                </select>
              </Field>
            ) : (
              <Field label="Status">
                <select
                  value={form.status}
                  onChange={(event) => patch({ status: event.target.value as EntryStatus })}
                  aria-label="Status"
                  className={inputClass}
                >
                  {STATUS_CHOICES[entry.mediaType].map((status) => (
                    <option key={status} value={status}>
                      {STATUS_TEXT[status]}
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </section>

          {entry.mediaType === "show" && (
            <p className="-mt-3 text-xs text-ink-500">
              The show's status follows its seasons: dropped if any is dropped, watched when all are.
            </p>
          )}

          <section>
            <h3 className="mb-2 text-xs uppercase tracking-wide text-ink-500">Rating</h3>
            <div className="flex flex-wrap items-center gap-1.5">
              {Array.from({ length: 10 }, (_, index) => index + 1).map((value) => {
                const active = form.rating === value;
                return (
                  <button
                    key={value}
                    type="button"
                    aria-pressed={active}
                    aria-label={`Rate ${value} out of 10`}
                    onClick={() => patch({ rating: active ? null : value })}
                    className={`h-8 w-8 rounded-md text-sm tabular-nums transition ${
                      active
                        ? "bg-accent-500 text-white"
                        : "border border-surface-600 text-ink-300 hover:border-accent-400"
                    } ${value === 10 && active ? "text-gold-400" : ""}`}
                  >
                    {value === 10 ? "★" : value}
                  </button>
                );
              })}
              <span className="ml-2 text-xs text-ink-500">
                {form.rating === null ? "Unrated" : `${form.rating}/10`}
              </span>
              {form.rating !== null && (
                <Button onClick={() => patch({ rating: null })}>Clear</Button>
              )}
            </div>
          </section>

          <section className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <Field label="Progress">
              <input
                value={form.progress}
                onChange={(event) => patch({ progress: event.target.value })}
                inputMode="decimal"
                placeholder="240"
                className={inputClass}
              />
            </Field>
            <Field label="Unit">
              <select
                value={form.progressUnit}
                onChange={(event) => patch({ progressUnit: event.target.value as ProgressUnit })}
                className={inputClass}
              >
                {(Object.keys(UNIT_LABELS) as ProgressUnit[]).map((unit) => (
                  <option key={unit} value={unit}>
                    {UNIT_LABELS[unit]}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Total">
              <input
                value={form.totalUnits}
                onChange={(event) => patch({ totalUnits: event.target.value })}
                inputMode="decimal"
                placeholder="600"
                className={inputClass}
              />
            </Field>
            {entry.mediaType === "movie" && (
              <Field label="Runtime (minutes)">
                <input
                  value={form.runtimeMinutes}
                  onChange={(event) => patch({ runtimeMinutes: event.target.value })}
                  inputMode="numeric"
                  className={inputClass}
                />
              </Field>
            )}
          </section>

          <section className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <Field label="Started">
              <input
                type="date"
                value={form.startedOn}
                onChange={(event) => patch({ startedOn: event.target.value })}
                className={inputClass}
              />
            </Field>
            <Field label="Finished">
              <input
                type="date"
                value={form.finishedOn}
                onChange={(event) => patch({ finishedOn: event.target.value })}
                className={inputClass}
              />
            </Field>
          </section>

          <Field label="Notes">
            <textarea
              value={form.notes}
              onChange={(event) => patch({ notes: event.target.value })}
              rows={3}
              className={inputClass}
            />
          </Field>

          <section>
            <h3 className="mb-2 text-xs uppercase tracking-wide text-ink-500">Tags</h3>
            <div className="flex flex-wrap items-center gap-1.5">
              {tags.map((tag) => (
                <span
                  key={tag}
                  className="inline-flex items-center gap-1 rounded-full border border-surface-600 px-2 py-0.5 text-xs text-ink-300"
                >
                  {tag}
                  <button
                    type="button"
                    aria-label={`Remove tag ${tag}`}
                    onClick={() => setTags(tags.filter((candidate) => candidate !== tag))}
                    className="text-ink-500 hover:text-ink-100"
                  >
                    ×
                  </button>
                </span>
              ))}
              <input
                value={tagDraft}
                onChange={(event) => setTagDraft(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === ",") {
                    event.preventDefault();
                    const name = tagDraft.trim().replace(/,$/, "");
                    if (name && !tags.some((tag) => tag.toLowerCase() === name.toLowerCase())) {
                      setTags([...tags, name]);
                    }
                    setTagDraft("");
                  }
                }}
                placeholder="Add a tag…"
                aria-label="Add a tag"
                className={`${inputClass} w-40`}
              />
            </div>
          </section>

          {fields.length > 0 && (
            <section>
              <h3 className="mb-2 text-xs uppercase tracking-wide text-ink-500">Your fields</h3>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {fields.map((field) => (
                  <Field key={field.key} label={field.unit ? `${field.label} (${field.unit})` : field.label}>
                    {field.kind === "boolean" ? (
                      <label className="flex items-center gap-2 text-sm text-ink-300">
                        <input
                          type="checkbox"
                          aria-label={field.label}
                          checked={fieldValues[field.key] === "true"}
                          onChange={(event) =>
                            setFieldValues({
                              ...fieldValues,
                              [field.key]: event.target.checked ? "true" : "false",
                            })
                          }
                        />
                        {fieldValues[field.key] === "true" ? "Yes" : "No"}
                      </label>
                    ) : field.kind === "select" ? (
                      <select
                        aria-label={field.label}
                        value={fieldValues[field.key] ?? ""}
                        onChange={(event) =>
                          setFieldValues({ ...fieldValues, [field.key]: event.target.value })
                        }
                        className={inputClass}
                      >
                        <option value="">—</option>
                        {field.options.map((option) => (
                          <option key={option} value={option}>
                            {option}
                          </option>
                        ))}
                      </select>
                    ) : (
                      <input
                        aria-label={field.label}
                        type={field.kind === "date" ? "date" : field.kind === "number" ? "number" : "text"}
                        inputMode={field.kind === "number" ? "decimal" : undefined}
                        value={fieldValues[field.key] ?? ""}
                        onChange={(event) =>
                          setFieldValues({ ...fieldValues, [field.key]: event.target.value })
                        }
                        placeholder={field.kind === "url" ? "https://…" : undefined}
                        className={inputClass}
                      />
                    )}
                  </Field>
                ))}
              </div>
            </section>
          )}

          <section>
            <h3 className="mb-2 text-xs uppercase tracking-wide text-ink-500">Credits</h3>
            <ul className="flex flex-col gap-1.5">
              {credits.map((credit, index) => (
                <li key={index} className="flex items-center gap-1.5">
                  <input
                    value={credit.role}
                    onChange={(event) =>
                      setCredits(credits.map((item, position) => (position === index ? { ...item, role: event.target.value } : item)))
                    }
                    placeholder="Role"
                    aria-label={`Role ${index + 1}`}
                    className={`${inputClass} w-36`}
                  />
                  <input
                    value={credit.name}
                    onChange={(event) =>
                      setCredits(credits.map((item, position) => (position === index ? { ...item, name: event.target.value } : item)))
                    }
                    placeholder="Name"
                    aria-label={`Name ${index + 1}`}
                    className={`${inputClass} flex-1`}
                  />
                  <button
                    type="button"
                    aria-label={`Remove credit ${index + 1}`}
                    onClick={() => setCredits(credits.filter((_, position) => position !== index))}
                    className="px-2 text-ink-500 hover:text-ink-100"
                  >
                    ×
                  </button>
                </li>
              ))}
            </ul>
            <div className="mt-2">
              <Button onClick={() => setCredits([...credits, { role: "", name: "" }])}>
                + Add credit
              </Button>
            </div>
          </section>

          {entry.mediaType === "show" && (
            <section>
              <h3 className="mb-2 text-xs uppercase tracking-wide text-ink-500">Seasons</h3>
              <ShowsEditor
                entryId={entry.id}
                onError={onError}
                onChanged={() => void loadEntry(entry.id)}
              />
            </section>
          )}
        </div>
      )}

      {findOpen && entry && (
        <MetadataDialog
          entry={entry}
          onClose={() => setFindOpen(false)}
          onError={onError}
          onApplied={async () => {
            await loadEntry(entry.id);
            onSaved();
          }}
        />
      )}
    </Dialog>
  );
}
