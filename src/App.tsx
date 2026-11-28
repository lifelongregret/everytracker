import { useCallback, useEffect, useState } from "react";
import { formatGrade, formatScore, formatTitleWithYear } from "./lib/format";
import { api } from "./lib/ipc";
import { runIpcSmokeTest } from "./lib/smoke";
import type { SmokeStep } from "./lib/smoke";
import { DEFAULT_STATUS, MEDIA_TYPES } from "./lib/types";
import type { AppStatus, Entry, MediaType } from "./lib/types";

function describeError(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const { code, message } = error as { code?: string; message: string };
    return code ? `${message} (${code})` : message;
  }
  return typeof error === "string" ? error : JSON.stringify(error);
}

/**
 * Scaffolding screen for the 0.0 line.
 *
 * Its only job is to prove the shell, the database and the IPC layer work
 * end to end. It is replaced by the Library in v0.1.0.
 */
export default function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [title, setTitle] = useState("");
  const [mediaType, setMediaType] = useState<MediaType>("game");
  const [releaseYear, setReleaseYear] = useState("");
  const [smoke, setSmoke] = useState<SmokeStep[] | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextEntries] = await Promise.all([
        api.appStatus(),
        api.listEntries({ includeDeleted: true, sort: "title" }),
      ]);
      setStatus(nextStatus);
      setEntries(nextEntries);
      setError(null);
    } catch (cause) {
      setError(describeError(cause));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function run(action: () => Promise<unknown>) {
    setBusy(true);
    try {
      await action();
      await refresh();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  async function handleAdd(event: React.FormEvent) {
    event.preventDefault();
    const trimmed = title.trim();
    if (!trimmed) {
      setError("A title is required.");
      return;
    }

    const year = releaseYear.trim() === "" ? null : Number(releaseYear);
    if (year !== null && (!Number.isInteger(year) || year < 1000 || year > 2999)) {
      setError("Release year must be a four digit number.");
      return;
    }

    await run(async () => {
      await api.createEntry({
        mediaType,
        title: trimmed,
        releaseYear: year,
        status: DEFAULT_STATUS[mediaType],
      });
      setTitle("");
      setReleaseYear("");
    });
  }

  return (
    <main className="mx-auto flex min-h-full max-w-4xl flex-col gap-6 px-6 py-10">
      <header className="flex items-baseline justify-between">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">EveryTracker</h1>
          <p className="mt-1 text-sm text-ink-500">
            Games, books, movies and shows — in one local library.
          </p>
        </div>
        <span className="rounded-full border border-surface-600 px-3 py-1 text-xs text-ink-300">
          v{status?.appVersion ?? "0.0.0"}
        </span>
      </header>

      {error && (
        <div
          role="alert"
          className="rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-3 text-sm text-red-200"
        >
          {error}
        </div>
      )}

      <section className="rounded-xl border border-surface-700 bg-surface-900 p-5">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-ink-300">Database</h2>
        <dl className="mt-4 grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
          <dt className="text-ink-500">File</dt>
          <dd className="break-all font-mono text-xs leading-5 text-ink-300">
            {status?.dbPath ?? "—"}
          </dd>
          <dt className="text-ink-500">Schema</dt>
          <dd>
            {status ? (
              <>
                v{status.schemaVersion}
                <span className="text-ink-500"> / supported v{status.supportedSchemaVersion}</span>
              </>
            ) : (
              "—"
            )}
          </dd>
          <dt className="text-ink-500">Entries</dt>
          <dd>{status?.entryCount ?? "—"}</dd>
          <dt className="text-ink-500">Integrity</dt>
          <dd>{status?.integrity ?? "—"}</dd>
        </dl>
      </section>

      <section className="rounded-xl border border-surface-700 bg-surface-900 p-5">
        <h2 className="text-sm font-semibold uppercase tracking-wider text-ink-300">Add entry</h2>
        <form onSubmit={handleAdd} className="mt-4 flex flex-wrap items-end gap-3">
          <label className="flex min-w-56 flex-1 flex-col gap-1 text-xs text-ink-500">
            Title
            <input
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              placeholder="Dune"
              className="rounded-md border border-surface-600 bg-surface-800 px-3 py-2 text-sm text-ink-100 placeholder:text-ink-500"
            />
          </label>
          <label className="flex flex-col gap-1 text-xs text-ink-500">
            Type
            <select
              value={mediaType}
              onChange={(event) => setMediaType(event.target.value as MediaType)}
              className="rounded-md border border-surface-600 bg-surface-800 px-3 py-2 text-sm text-ink-100"
            >
              {MEDIA_TYPES.map((type) => (
                <option key={type} value={type}>
                  {type}
                </option>
              ))}
            </select>
          </label>
          <label className="flex w-28 flex-col gap-1 text-xs text-ink-500">
            Year
            <input
              value={releaseYear}
              onChange={(event) => setReleaseYear(event.target.value)}
              inputMode="numeric"
              placeholder="2021"
              className="rounded-md border border-surface-600 bg-surface-800 px-3 py-2 text-sm text-ink-100 placeholder:text-ink-500"
            />
          </label>
          <button
            type="submit"
            disabled={busy}
            className="rounded-md bg-accent-500 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
          >
            Add
          </button>
        </form>
      </section>

      <section className="rounded-xl border border-surface-700 bg-surface-900 p-5">
        <h2 className="flex items-baseline gap-2 text-sm font-semibold uppercase tracking-wider text-ink-300">
          Entries ({entries.filter((entry) => !entry.deletedAt).length})
          {entries.some((entry) => entry.deletedAt) && (
            <span className="text-xs font-normal normal-case tracking-normal text-ink-500">
              {entries.filter((entry) => entry.deletedAt).length} in trash
            </span>
          )}
        </h2>
        {entries.length === 0 ? (
          <p className="mt-4 text-sm text-ink-500">Nothing here yet. Add your first entry above.</p>
        ) : (
          <ul className="mt-3 divide-y divide-surface-700">
            {entries.map((entry) => (
              <li
                key={entry.id}
                className={`flex items-center gap-3 py-2 text-sm ${
                  entry.deletedAt ? "opacity-40" : ""
                }`}
              >
                <span className="min-w-0 flex-1 truncate">
                  {formatTitleWithYear(entry.title, entry.releaseYear)}
                </span>
                <span className="w-16 text-xs uppercase tracking-wide text-ink-500">
                  {entry.mediaType}
                </span>
                <span className="w-24 text-xs text-ink-300">{entry.status}</span>
                <span className="w-14 text-right font-mono text-xs">
                  {formatScore(entry.rating)}
                </span>
                <span className="w-6 text-center text-xs font-semibold text-ink-300">
                  {formatGrade(entry.grade)}
                </span>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() =>
                    void run(() =>
                      entry.deletedAt ? api.restoreEntry(entry.id) : api.deleteEntry(entry.id),
                    )
                  }
                  className="w-16 text-right text-xs text-ink-500 hover:text-ink-100"
                >
                  {entry.deletedAt ? "restore" : "delete"}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <p className="text-xs text-ink-500">
        Scaffolding screen for the 0.0 line. It verifies the shell, SQLite and IPC; the Library
        replaces it in v0.1.0.
      </p>

      <section className="rounded-xl border border-surface-700 bg-surface-900 p-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="text-sm font-semibold uppercase tracking-wider text-ink-300">
              Backend self-check
            </h2>
            <p className="mt-1 text-xs text-ink-500">
              Drives the whole IPC surface — show, season, episodes, tags, credits, provider link —
              then deletes what it created.
            </p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                setSmoke(await runIpcSmokeTest());
                await refresh();
              } finally {
                setBusy(false);
              }
            }}
            className="shrink-0 rounded-md border border-surface-600 px-3 py-2 text-sm text-ink-100 disabled:opacity-50"
          >
            Run self-check
          </button>
        </div>

        {smoke && (
          <ul className="mt-4 space-y-1 text-xs">
            {smoke.map((step) => (
              <li key={step.name} className="flex gap-2">
                <span className={step.ok ? "text-emerald-400" : "text-red-400"}>
                  {step.ok ? "✓" : "✗"}
                </span>
                <span className="text-ink-300">{step.name}</span>
                {step.detail && <span className="text-ink-500">— {step.detail}</span>}
              </li>
            ))}
          </ul>
        )}
      </section>
    </main>
  );
}
