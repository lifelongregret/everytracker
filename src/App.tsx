import { useCallback, useEffect, useState } from "react";
import { describeError } from "./lib/errors";
import { api } from "./lib/ipc";
import { EntryEditor } from "./features/entry/EntryEditor";
import { LibraryView } from "./features/library/LibraryView";
import { TierListView } from "./features/tierlist/TierListView";
import { CreditsView } from "./features/credits/CreditsView";
import { SettingsDialog } from "./features/settings/SettingsDialog";
import { Logo } from "./components/Logo";
import { applyTheme, loadTheme, saveTheme, watchSystemTheme } from "./lib/theme";
import type { Theme } from "./lib/theme";
import type { AppStatus } from "./lib/types";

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
  const [theme, setTheme] = useState<Theme>(() => loadTheme());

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

  useEffect(() => {
    applyTheme(theme);
    if (theme !== "system") return;
    return watchSystemTheme(() => applyTheme("system"));
  }, [theme]);

  // Mod+K focuses search, Mod+N adds, Mod+1..3 switch tabs, Escape closes dialogs.
  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey)) return;
      switch (event.key.toLowerCase()) {
        case "k":
          event.preventDefault();
          setTab("library");
          window.dispatchEvent(new CustomEvent("everytracker:focus-search"));
          break;
        case "n":
          event.preventDefault();
          setEditor({ open: true, entryId: null });
          break;
        case "1":
          event.preventDefault();
          setTab("tierlist");
          break;
        case "2":
          event.preventDefault();
          setTab("library");
          break;
        case "3":
          event.preventDefault();
          setTab("credits");
          break;
        default:
          break;
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const onSaved = useCallback(() => {
    setVersion((value) => value + 1);
    void refreshStatus();
  }, [refreshStatus]);

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-2 border-b border-surface-800 px-3 py-2">
        <Logo className="h-6 w-6" />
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
          onChanged={onSaved}
          onNotice={(message) => notify(message)}
          onError={reportError}
          theme={theme}
          onTheme={(next) => {
            setTheme(next);
            saveTheme(next);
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
                ? "border-danger/40 bg-surface-800/95 text-danger"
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
