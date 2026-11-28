import { useCallback, useEffect, useState } from "react";
import { describeError } from "./lib/errors";
import { api } from "./lib/ipc";
import { EntryEditor } from "./features/entry/EntryEditor";
import { QuickAdd } from "./features/entry/QuickAdd";
import { LibraryView } from "./features/library/LibraryView";
import { TierListView } from "./features/tierlist/TierListView";
import { CreditsView } from "./features/credits/CreditsView";
import { SettingsDialog } from "./features/settings/SettingsDialog";
import { Logo } from "./components/Logo";
import {
  applyFontSize,
  applyTheme,
  loadFontSize,
  loadTheme,
  saveFontSize,
  saveTheme,
  watchSystemTheme,
} from "./lib/theme";
import type { FontSize, Theme } from "./lib/theme";
import type { AppStatus } from "./lib/types";

type Tab = "tierlist" | "library" | "credits";

const TABS: { id: Tab; label: string }[] = [
  { id: "tierlist", label: "TierList" },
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
  const [fontSize, setFontSize] = useState<FontSize>(() => loadFontSize());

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
    applyFontSize(fontSize);
  }, [fontSize]);

  useEffect(() => {
    applyTheme(theme);
    if (theme !== "system") return;
    return watchSystemTheme(() => applyTheme("system"));
  }, [theme]);

  const onSaved = useCallback(() => {
    setVersion((value) => value + 1);
    void refreshStatus();
  }, [refreshStatus]);

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-2 border-b border-surface-700 bg-surface-900 px-3 py-2">
        <Logo className="h-6 w-6" />
        <nav
          className="mx-auto flex items-center gap-0.5 rounded-[9px] bg-surface-800 p-0.5"
          aria-label="Main"
        >
          {TABS.map(({ id, label }) => {
            const centred = id === "library";
            return (
              <button
                key={id}
                type="button"
                onClick={() => setTab(id)}
                aria-current={tab === id ? "page" : undefined}
                className={`rounded-[7px] px-4 py-1 text-sm font-medium transition ${
                  tab === id
                    ? "bg-surface-700 text-ink-100 shadow-sm"
                    : "text-ink-500 hover:text-ink-100"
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

      {editor.open && editor.entryId === null && (
        <QuickAdd
          onClose={() => setEditor({ open: false, entryId: null })}
          onCreated={onSaved}
          onNotice={(message) => notify(message)}
          onError={reportError}
        />
      )}

      {editor.open && editor.entryId !== null && (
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
          fontSize={fontSize}
          onFontSize={(next) => {
            setFontSize(next);
            saveFontSize(next);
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
