import { useCallback, useEffect, useState } from "react";
import { Button, Dialog } from "./components/ui";
import { describeError } from "./lib/errors";
import { formatTitleWithYear } from "./lib/format";
import { api } from "./lib/ipc";
import { EntryEditor } from "./features/entry/EntryEditor";
import { LibraryView } from "./features/library/LibraryView";
import { TierListView } from "./features/tierlist/TierListView";
import { CreditsView } from "./features/credits/CreditsView";
import type { AppStatus, Entry } from "./lib/types";

type Tab = "tierlist" | "library" | "credits";

const TABS: { id: Tab; label: string }[] = [
  { id: "tierlist", label: "Tier List" },
  { id: "library", label: "Library" },
  { id: "credits", label: "Credits" },
];

interface Toast {
  id: number;
  message: string;
  tone: "info" | "error";
}

export default function App() {
  const [tab, setTab] = useState<Tab>("library");
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [version, setVersion] = useState(0);
  const [editor, setEditor] = useState<{ open: boolean; entryId: number | null }>({
    open: false,
    entryId: null,
  });
  const [settings, setSettings] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const notify = useCallback((message: string, tone: Toast["tone"] = "info") => {
    const id = Date.now() + Math.random();
    setToasts((previous) => [...previous, { id, message, tone }]);
    setTimeout(() => setToasts((previous) => previous.filter((toast) => toast.id !== id)), 4000);
  }, []);

  const reportError = useCallback(
    (message: string) => {
      notify(describeError(message), "error");
    },
    [notify],
  );

  const refreshStatus = useCallback(async () => {
    try {
      setStatus(await api.appStatus());
    } catch (cause) {
      notify(describeError(cause), "error");
    }
  }, [notify]);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  const onSaved = useCallback(() => {
    setVersion((value) => value + 1);
    void refreshStatus();
  }, [refreshStatus]);

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-1 border-b border-surface-800 px-3 py-2">
        <nav className="flex flex-1 items-center justify-center gap-1" aria-label="Main">
          {TABS.map(({ id, label }) => {
            const centred = id === "library";
            return (
              <button
                key={id}
                type="button"
                onClick={() => setTab(id)}
                aria-current={tab === id ? "page" : undefined}
                className={`rounded-md px-4 py-1.5 text-sm transition ${
                  tab === id
                    ? "bg-surface-800 text-ink-100"
                    : "text-ink-500 hover:bg-surface-800/60 hover:text-ink-100"
                } ${centred ? "order-2" : id === "tierlist" ? "order-1" : "order-3"}`}
              >
                {label}
              </button>
            );
          })}
        </nav>
        <button
          type="button"
          onClick={() => setSettings(true)}
          aria-label="Settings"
          title="Settings"
          className="rounded-md px-2.5 py-1.5 text-ink-500 hover:bg-surface-800 hover:text-ink-100"
        >
          ⚙
        </button>
      </header>

      <main className="min-h-0 flex-1 overflow-hidden">
        {tab === "library" && (
          <LibraryView
            version={version}
            coversDir={status?.coversDir ?? null}
            onError={reportError}
            onNotice={(message) => notify(message)}
            onCreate={() => setEditor({ open: true, entryId: null })}
            onOpenEntry={(entry) => setEditor({ open: true, entryId: entry.id })}
          />
        )}

        {tab === "tierlist" && (
          <TierListView
            version={version}
            coversDir={status?.coversDir ?? null}
            onError={reportError}
            onNotice={(message) => notify(message)}
            onOpenEntry={(entry) => setEditor({ open: true, entryId: entry.id })}
          />
        )}

        {tab === "credits" && <CreditsView version={status?.appVersion ?? "0.0.0"} />}
      </main>

      {editor.open && (
        <EntryEditor
          entryId={editor.entryId}
          coversDir={status?.coversDir ?? null}
          onClose={() => setEditor({ open: false, entryId: null })}
          onSaved={onSaved}
          onError={reportError}
        />
      )}

      {settings && (
        <SettingsDialog
          status={status}
          onClose={() => setSettings(false)}
          onCopied={() => notify("Database path copied")}
          onRestored={() => {
            onSaved();
            notify("Entry restored");
          }}
        />
      )}

      <div className="pointer-events-none fixed right-4 bottom-4 z-[60] flex flex-col gap-2">
        {toasts.map((toast) => (
          <div
            key={toast.id}
            role="status"
            className={`pointer-events-auto max-w-sm rounded-lg border px-3 py-2 text-sm shadow-lg ${
              toast.tone === "error"
                ? "border-red-500/40 bg-red-950/90 text-red-100"
                : "border-surface-600 bg-surface-800/95 text-ink-100"
            }`}
          >
            {toast.message}
          </div>
        ))}
      </div>
    </div>
  );
}

function SettingsDialog({
  status,
  onClose,
  onCopied,
  onRestored,
}: {
  status: AppStatus | null;
  onClose: () => void;
  onCopied: () => void;
  onRestored: () => void;
}) {
  const [trash, setTrash] = useState<Entry[]>([]);

  const loadTrash = useCallback(async () => {
    try {
      const all = await api.listEntries({ includeDeleted: true, sort: "title" });
      setTrash(all.filter((entry) => entry.deletedAt !== null));
    } catch {
      setTrash([]);
    }
  }, []);

  useEffect(() => {
    void loadTrash();
  }, [loadTrash]);

  return (
    <Dialog
      title="Settings"
      subtitle="Data and diagnostics. Import, export, backups and the trash arrive in v0.3.0."
      onClose={onClose}
      footer={<Button onClick={onClose}>Close</Button>}
    >
      <dl className="grid grid-cols-[max-content_1fr] items-baseline gap-x-6 gap-y-3 text-sm">
        <dt className="text-ink-500">Database</dt>
        <dd className="break-all font-mono text-xs leading-5 text-ink-300">
          {status?.dbPath ?? "—"}
        </dd>

        <dt className="text-ink-500">Schema</dt>
        <dd className="text-ink-300">
          v{status?.schemaVersion ?? "—"} <span className="text-ink-500">(supported v{status?.supportedSchemaVersion ?? "—"})</span>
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

      <div className="mt-5">
        <Button
          onClick={() => {
            if (!status) return;
            void navigator.clipboard.writeText(status.dbPath).then(onCopied);
          }}
        >
          Copy database path
        </Button>
      </div>

      <section className="mt-6">
        <h3 className="text-xs uppercase tracking-wide text-ink-500">
          Trash {trash.length > 0 && <span className="text-ink-300">({trash.length})</span>}
        </h3>
        {trash.length === 0 ? (
          <p className="mt-2 text-sm text-ink-500">Nothing deleted.</p>
        ) : (
          <ul className="mt-2 divide-y divide-surface-800">
            {trash.map((entry) => (
              <li key={entry.id} className="flex items-center gap-3 py-2 text-sm">
                <span className="min-w-0 flex-1 truncate text-ink-300">
                  {formatTitleWithYear(entry.title, entry.releaseYear)}
                </span>
                <Button
                  onClick={async () => {
                    await api.restoreEntry(entry.id);
                    await loadTrash();
                    onRestored();
                  }}
                >
                  Restore
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <p className="mt-5 text-xs text-ink-500">
        The database is a plain SQLite file. Copy it while the app is closed to keep a manual backup.
      </p>
    </Dialog>
  );
}
