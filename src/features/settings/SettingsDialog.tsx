import { useCallback, useEffect, useState } from "react";
import { Button, Dialog } from "../../components/ui";
import { describeError } from "../../lib/errors";
import { formatDate, formatTitleWithYear } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { AppStatus, BackupInfo, Entry, ImportReport } from "../../lib/types";

interface Props {
  status: AppStatus | null;
  onClose: () => void;
  onChanged: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
}

/**
 * Settings and data management.
 *
 * Import is a merge, never a replace, and the report says so rather than
 * silently doing something surprising to a library the user has spent hours on.
 */
export function SettingsDialog({ status, onClose, onChanged, onNotice, onError }: Props) {
  const [trash, setTrash] = useState<Entry[]>([]);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const [all, saved] = await Promise.all([
        api.listEntries({ includeDeleted: true, sort: "title" }),
        api.listBackups(),
      ]);
      setTrash(all.filter((entry) => entry.deletedAt !== null));
      setBackups(saved);
    } catch (cause) {
      onError(describeError(cause));
    }
  }, [onError]);

  useEffect(() => {
    void load();
  }, [load]);

  async function guarded(action: () => Promise<void>) {
    setBusy(true);
    try {
      await action();
      await load();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  async function exportAs(format: "json" | "archive") {
    await guarded(async () => {
      const saved = await api.exportLibrary(format);
      if (saved) onNotice(`Exported to ${saved}`);
    });
  }

  async function importFile() {
    await guarded(async () => {
      const result = await api.importLibrary();
      if (!result) return;
      setReport(result);
      onChanged();
    });
  }

  return (
    <Dialog
      wide
      title="Settings"
      subtitle="Your data, backups and diagnostics."
      onClose={onClose}
      footer={<Button onClick={onClose}>Close</Button>}
    >
      <section>
        <h3 className="text-xs uppercase tracking-wide text-ink-500">Export and import</h3>
        <div className="mt-2 flex flex-wrap gap-2">
          <Button onClick={() => void exportAs("archive")} disabled={busy}>
            Export archive…
          </Button>
          <Button onClick={() => void exportAs("json")} disabled={busy}>
            Export JSON…
          </Button>
          <Button onClick={() => void importFile()} disabled={busy}>
            Import…
          </Button>
        </div>

        <p className="mt-2 text-xs leading-5 text-ink-500">
          The archive is a <code>.backlog</code> zip that carries your covers as well as the data, so
          it restores on another machine. JSON is the same data on its own. Importing <strong>merges</strong>:
          entries you already have are recognised by provider id, or by title and year, and left
          untouched.
        </p>

        {report && (
          <div className="mt-3 rounded-md border border-surface-700 bg-surface-800/60 px-3 py-2 text-xs text-ink-300">
            <p className="font-medium text-ink-100">
              {report.source}: {report.added} added · {report.skipped} skipped · {report.failed}{" "}
              failed
              {report.covers > 0 && ` · ${report.covers} covers`}
            </p>
            {report.errors.length > 0 && (
              <ul className="mt-1 list-inside list-disc text-red-300">
                {report.errors.map((error) => (
                  <li key={error}>{error}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </section>

      <section className="mt-6">
        <h3 className="text-xs uppercase tracking-wide text-ink-500">Backups</h3>
        <p className="mt-2 text-xs text-ink-500">
          A copy is taken every time the app starts, and the newest ten are kept.
        </p>
        <div className="mt-2 flex items-center gap-2">
          <Button
            onClick={() =>
              void guarded(async () => {
                const saved = await api.createBackup();
                if (saved) onNotice("Backup written");
              })
            }
            disabled={busy}
          >
            Back up now
          </Button>
          <span className="text-xs text-ink-500">
            {backups.length === 0
              ? "No backups yet"
              : `${backups.length} kept · newest ${backups[0]?.fileName}`}
          </span>
        </div>
        {backups.length > 0 && (
          <ul className="mt-2 max-h-32 overflow-y-auto text-xs text-ink-500">
            {backups.map((backup) => (
              <li key={backup.path} className="flex justify-between gap-3 py-1">
                <span className="truncate">{backup.fileName}</span>
                <span className="shrink-0 tabular-nums">
                  {(backup.size / 1024).toFixed(0)} KB
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="mt-6">
        <div className="flex items-baseline justify-between gap-3">
          <h3 className="text-xs uppercase tracking-wide text-ink-500">
            Trash {trash.length > 0 && <span className="text-ink-300">({trash.length})</span>}
          </h3>
          {trash.length > 0 && (
            <Button
              variant="danger"
              disabled={busy}
              onClick={() => {
                if (!confirm(`Permanently delete ${trash.length} entries? This cannot be undone.`)) {
                  return;
                }
                void guarded(async () => {
                  const removed = await api.emptyTrash();
                  onNotice(`${removed} entries deleted for good`);
                  onChanged();
                });
              }}
            >
              Empty trash
            </Button>
          )}
        </div>

        {trash.length === 0 ? (
          <p className="mt-2 text-sm text-ink-500">Nothing deleted.</p>
        ) : (
          <ul className="mt-2 divide-y divide-surface-800">
            {trash.map((entry) => (
              <li key={entry.id} className="flex items-center gap-3 py-2 text-sm">
                <span className="min-w-0 flex-1 truncate text-ink-300">
                  {formatTitleWithYear(entry.title, entry.releaseYear)}
                </span>
                <span className="text-xs text-ink-500">
                  deleted {formatDate(entry.deletedAt?.slice(0, 10) ?? null)}
                </span>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void guarded(async () => {
                      await api.restoreEntry(entry.id);
                      onNotice("Entry restored");
                      onChanged();
                    })
                  }
                >
                  Restore
                </Button>
                <Button
                  variant="danger"
                  disabled={busy}
                  onClick={() =>
                    void guarded(async () => {
                      await api.purgeEntry(entry.id);
                      onNotice("Entry deleted for good");
                    })
                  }
                >
                  Delete
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="mt-6">
        <h3 className="text-xs uppercase tracking-wide text-ink-500">Diagnostics</h3>
        <dl className="mt-2 grid grid-cols-[max-content_1fr] items-baseline gap-x-6 gap-y-2 text-sm">
          <dt className="text-ink-500">Database</dt>
          <dd className="break-all font-mono text-xs leading-5 text-ink-300">
            {status?.dbPath ?? "—"}
          </dd>

          <dt className="text-ink-500">Schema</dt>
          <dd className="text-ink-300">
            v{status?.schemaVersion ?? "—"}{" "}
            <span className="text-ink-500">(supported v{status?.supportedSchemaVersion ?? "—"})</span>
          </dd>

          <dt className="text-ink-500">Entries</dt>
          <dd className="text-ink-300">{status?.entryCount ?? "—"}</dd>

          <dt className="text-ink-500">Integrity</dt>
          <dd className={status?.integrity === "ok" ? "text-emerald-300" : "text-amber-300"}>
            {status?.integrity ?? "—"}
          </dd>

          <dt className="text-ink-500">Version</dt>
          <dd className="text-ink-300">{status?.appVersion ?? "—"}</dd>
        </dl>

        <div className="mt-3">
          <Button
            onClick={() => {
              if (!status) return;
              void navigator.clipboard.writeText(status.dbPath).then(() => onNotice("Path copied"));
            }}
          >
            Copy database path
          </Button>
        </div>
      </section>
    </Dialog>
  );
}
