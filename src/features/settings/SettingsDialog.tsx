import { useCallback, useEffect, useState } from "react";
import type { ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Dialog, inputClass } from "../../components/ui";
import { describeError } from "../../lib/errors";
import { formatDate, formatTitleWithYear } from "../../lib/format";
import { api } from "../../lib/ipc";
import { FONT_STEPS } from "../../lib/theme";
import type { FontSize, Theme } from "../../lib/theme";
import type {
  AppStatus,
  BackupInfo,
  CustomField,
  Entry,
  FieldInput,
  FieldKind,
  FileImportPreview,
  ImporterInfo,
  ImportReport,
  LibraryImportReport,
  ProviderInfo,
  SteamSettings,
} from "../../lib/types";

interface Props {
  status: AppStatus | null;
  onClose: () => void;
  onChanged: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  fontSize: FontSize;
  onFontSize: (size: FontSize) => void;
}

/**
 * Settings and data management.
 *
 * Import is a merge, never a replace, and the report says so rather than
 * silently doing something surprising to a library the user has spent hours on.
 */
export function SettingsDialog({
  status,
  onClose,
  onChanged,
  onNotice,
  onError,
  theme,
  onTheme,
  fontSize,
  onFontSize,
}: Props) {
  const [trash, setTrash] = useState<Entry[]>([]);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [fields, setFields] = useState<CustomField[]>([]);
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [importers, setImporters] = useState<ImporterInfo[]>([]);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const [all, saved, custom, metadata, services] = await Promise.all([
        api.listEntries({ includeDeleted: true, sort: "title" }),
        api.listBackups(),
        api.listCustomFields(),
        api.metadataProviders(),
        api.importerList(),
      ]);
      setTrash(all.filter((entry) => entry.deletedAt !== null));
      setBackups(saved);
      setFields(custom);
      setProviders(metadata);
      setImporters(services);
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
        <h3 className="text-xs text-ink-500">Appearance</h3>
        <div className="mt-2 flex gap-2">
          {(["dark", "light", "system"] as Theme[]).map((candidate) => (
            <Button
              key={candidate}
              onClick={() => onTheme(candidate)}
              className={theme === candidate ? "border-accent-400 text-ink-100" : ""}
            >
              <span className="capitalize">{candidate}</span>
            </Button>
          ))}
        </div>
        <div className="mt-4 flex items-center gap-3">
          <span className="shrink-0 text-xs text-ink-500">Text size</span>
          <input
            type="range"
            aria-label="Text size"
            min={0}
            max={FONT_STEPS.length - 1}
            step={1}
            value={Math.max(0, FONT_STEPS.indexOf(fontSize as (typeof FONT_STEPS)[number]))}
            onChange={(event) => onFontSize(FONT_STEPS[Number(event.target.value)] ?? FONT_STEPS[1])}
            className="slider h-1.5 w-56 cursor-pointer appearance-none rounded-full"
          />
          <span className="flex w-20 shrink-0 justify-between text-[10px] tabular-nums text-ink-500">
            {FONT_STEPS.map((step) => (
              <span key={step} className={step === fontSize ? "text-ink-100" : ""}>
                {step}
              </span>
            ))}
          </span>
        </div>

        <p className="mt-2 text-xs text-ink-500">
          Theme and size are remembered on this machine. The library itself is unaffected.
        </p>
      </section>

      <section className="mt-6">
        <h3 className="text-xs text-ink-500">Export and import</h3>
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
              <ul className="mt-1 list-inside list-disc text-danger">
                {report.errors.map((error) => (
                  <li key={error}>{error}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </section>

      
      <section className="mt-6">
        <div className="flex items-baseline justify-between gap-3">
          <h3 className="text-xs text-ink-500">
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

      <ServiceImportSection
        importers={importers}
        onChanged={onChanged}
        onNotice={onNotice}
        onError={onError}
        steam={<StoreLibrariesSection onChanged={onChanged} onNotice={onNotice} onError={onError} />}
      />

      <CoverArtSection onNotice={onNotice} onError={onError} />

      <ProvidersSection providers={providers} onChanged={load} onError={onError} />

      <CustomFieldsSection fields={fields} busy={busy} onChanged={load} onError={onError} />

      <section className="mt-6">
        <h3 className="text-xs text-ink-500">Backups</h3>
        <p className="mt-2 text-xs text-ink-500">
          A copy is taken every time the app starts, and the newest three are kept.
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
        <h3 className="text-xs text-ink-500">Diagnostics</h3>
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
          <dd className={status?.integrity === "ok" ? "text-ok" : "text-warn"}>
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

const KIND_LABELS: Record<FieldKind, string> = {
  text: "Text",
  number: "Number",
  date: "Date",
  boolean: "Yes / no",
  select: "List",
  url: "Link",
};

const APPLIES_LABELS: Record<string, string> = {
  "*": "Every type",
  game: "Games",
  book: "Books",
  movie: "Movies",
  show: "Shows",
};

function emptyInput(): FieldInput {
  return { label: "", kind: "text", appliesTo: "*", unit: "", options: [] };
}

/**
 * Field definitions. Editing keeps the key, because exports and existing values
 * are addressed by it: renaming a key would quietly orphan a library's data.
 */
function CustomFieldsSection({
  fields,
  busy,
  onChanged,
  onError,
}: {
  fields: CustomField[];
  busy: boolean;
  onChanged: () => Promise<void>;
  onError: (message: string) => void;
}) {
  const [draft, setDraft] = useState<FieldInput | null>(null);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [optionText, setOptionText] = useState("");
  const [saving, setSaving] = useState(false);

  function startCreate() {
    setEditingId(null);
    setDraft(emptyInput());
    setOptionText("");
  }

  function startEdit(field: CustomField) {
    setEditingId(field.id);
    setDraft({
      label: field.label,
      key: field.key,
      kind: field.kind,
      appliesTo: field.appliesTo,
      unit: field.unit ?? "",
      options: field.options,
    });
    setOptionText(field.options.join(", "));
  }

  async function submit() {
    if (!draft) return;
    setSaving(true);
    try {
      const input: FieldInput = {
        ...draft,
        key: draft.key ?? null,
        options:
          draft.kind === "select"
            ? optionText.split(",").map((option) => option.trim()).filter(Boolean)
            : [],
      };
      if (editingId === null) await api.createCustomField(input);
      else await api.updateCustomField(editingId, input);
      setDraft(null);
      setEditingId(null);
      await onChanged();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setSaving(false);
    }
  }

  async function move(index: number, direction: -1 | 1) {
    const target = index + direction;
    if (target < 0 || target >= fields.length) return;
    const order = fields.map((field) => field.id);
    const [moved] = order.splice(index, 1);
    if (moved === undefined) return;
    order.splice(target, 0, moved);
    try {
      await api.reorderCustomFields(order);
      await onChanged();
    } catch (cause) {
      onError(describeError(cause));
    }
  }

  return (
    <section className="mt-6">
      <div className="flex items-baseline justify-between gap-3">
        <h3 className="text-xs text-ink-500">
          Your fields {fields.length > 0 && <span className="text-ink-300">({fields.length})</span>}
        </h3>
        <Button onClick={startCreate} disabled={busy || saving}>
          Add field
        </Button>
      </div>

      {fields.length === 0 ? (
        <p className="mt-2 text-xs text-ink-500">
          Define a field once — “Lent to”, “Platform”, “Where I stopped” — and it appears on every
          entry it applies to, and in exports.
        </p>
      ) : (
        <ul className="mt-2 divide-y divide-surface-800">
          {fields.map((field, index) => (
            <li key={field.id} className="flex flex-wrap items-center gap-2 py-2 text-sm">
              <span className="min-w-0 flex-1 truncate text-ink-200">
                {field.label}
                <span className="ml-2 text-xs text-ink-500">
                  {KIND_LABELS[field.kind]}
                  {field.appliesTo !== "*" && ` · ${APPLIES_LABELS[field.appliesTo] ?? field.appliesTo}`}
                  {field.kind === "select" && field.options.length > 0 && ` · ${field.options.join("/")}`}
                </span>
              </span>
              <button
                type="button"
                aria-label={`Move ${field.label} up`}
                onClick={() => void move(index, -1)}
                className="px-1 text-ink-500 hover:text-ink-100"
              >
                ↑
              </button>
              <button
                type="button"
                aria-label={`Move ${field.label} down`}
                onClick={() => void move(index, 1)}
                className="px-1 text-ink-500 hover:text-ink-100"
              >
                ↓
              </button>
              <Button onClick={() => startEdit(field)}>Edit</Button>
              <Button
                variant="danger"
                onClick={() => {
                  if (!confirm(`Delete “${field.label}” and every value stored for it?`)) return;
                  void (async () => {
                    try {
                      await api.deleteCustomField(field.id);
                      await onChanged();
                    } catch (cause) {
                      onError(describeError(cause));
                    }
                  })();
                }}
              >
                Delete
              </Button>
            </li>
          ))}
        </ul>
      )}

      {draft && (
        <div className="mt-3 rounded-md border border-surface-700 bg-surface-800/40 p-3">
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-xs text-ink-500">
              Label
              <input
                aria-label="Field label"
                value={draft.label}
                onChange={(event) => setDraft({ ...draft, label: event.target.value })}
                placeholder="Lent to"
                className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-ink-500">
              Key
              <input
                aria-label="Field key"
                value={draft.key ?? ""}
                disabled={editingId !== null}
                onChange={(event) => setDraft({ ...draft, key: event.target.value })}
                placeholder="generated from the label"
                className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 font-mono text-xs text-ink-300 disabled:opacity-60"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-ink-500">
              Kind
              <select
                aria-label="Field kind"
                value={draft.kind}
                onChange={(event) => setDraft({ ...draft, kind: event.target.value as FieldKind })}
                className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
              >
                {(Object.keys(KIND_LABELS) as FieldKind[]).map((kind) => (
                  <option key={kind} value={kind}>
                    {KIND_LABELS[kind]}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-ink-500">
              Applies to
              <select
                aria-label="Field scope"
                value={draft.appliesTo ?? "*"}
                onChange={(event) => setDraft({ ...draft, appliesTo: event.target.value })}
                className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
              >
                {Object.entries(APPLIES_LABELS).map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            {draft.kind === "select" ? (
              <label className="flex flex-col gap-1 text-xs text-ink-500 sm:col-span-2">
                Options (comma separated)
                <input
                  aria-label="Field options"
                  value={optionText}
                  onChange={(event) => setOptionText(event.target.value)}
                  placeholder="Owned, Borrowed, Loaned"
                  className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
                />
              </label>
            ) : (
              <label className="flex flex-col gap-1 text-xs text-ink-500">
                Unit (optional)
                <input
                  aria-label="Field unit"
                  value={draft.unit ?? ""}
                  onChange={(event) => setDraft({ ...draft, unit: event.target.value })}
                  placeholder="hours, pages…"
                  className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
                />
              </label>
            )}
          </div>
          <div className="mt-2 flex gap-2">
            <Button variant="primary" onClick={() => void submit()} disabled={saving}>
              {editingId === null ? "Add field" : "Save field"}
            </Button>
            <Button
              onClick={() => {
                setDraft(null);
                setEditingId(null);
              }}
            >
              Cancel
            </Button>
          </div>
        </div>
      )}
    </section>
  );
}

/**
 * Provider keys live in the OS keyring, never in the database and never in an
 * export. The field is write-only: a stored key is never shown back.
 */
function ProvidersSection({
  providers,
  onChanged,
  onError,
}: {
  providers: ProviderInfo[];
  onChanged: () => Promise<void>;
  onError: (message: string) => void;
}) {
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState<string | null>(null);

  async function save(provider: ProviderInfo) {
    const key = (drafts[provider.id] ?? "").trim();
    if (!key) return;
    setSaving(provider.id);
    try {
      await api.setProviderKey(provider.id, key);
      setDrafts({ ...drafts, [provider.id]: "" });
      await onChanged();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setSaving(null);
    }
  }

  return (
    <section className="mt-6">
      <h3 className="text-xs text-ink-500">Providers</h3>


      <ul className="mt-2 flex flex-col gap-3">
        {providers
          .filter((provider) => provider.requiresKey)
          .map((provider) => (
          <li key={provider.id} className="rounded-md border border-surface-700 bg-surface-800/40 p-3">
            <div className="flex flex-wrap items-baseline gap-2">
              <span className="text-sm text-ink-100">{provider.label}</span>
              <span className="text-xs text-ink-500">
                {provider.mediaTypes.join(", ").replaceAll("show", "shows")}
              </span>
              <span
                className={`ml-auto text-xs ${
                  provider.requiresKey
                    ? provider.hasKey
                      ? "text-ok"
                      : "text-warn"
                    : "text-ink-500"
                }`}
              >
                {provider.requiresKey
                  ? provider.hasKey
                    ? "key stored"
                    : "key needed"
                  : "no key needed"}
              </span>
            </div>

            {provider.attribution?.notice && (
              <p className="mt-1 text-xs text-ink-500">{provider.attribution.notice}</p>
            )}

            {provider.requiresKey && (
              <div className="mt-2 flex flex-wrap items-center gap-2">
                <input
                  type="password"
                  aria-label={`${provider.label} API key`}
                  value={drafts[provider.id] ?? ""}
                  onChange={(event) =>
                    setDrafts({ ...drafts, [provider.id]: event.target.value })
                  }
                  placeholder={provider.hasKey ? "Replace the stored key…" : "Paste an API key…"}
                  className="min-w-56 flex-1 rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 font-mono text-xs text-ink-100"
                />
                <Button
                  onClick={() => void save(provider)}
                  disabled={saving === provider.id || !(drafts[provider.id] ?? "").trim()}
                >
                  Save key
                </Button>
                {provider.hasKey && (
                  <Button
                    variant="danger"
                    onClick={() =>
                      void (async () => {
                        try {
                          await api.clearProviderKey(provider.id);
                          await onChanged();
                        } catch (cause) {
                          onError(describeError(cause));
                        }
                      })()
                    }
                  >
                    Remove
                  </Button>
                )}
              </div>
            )}

            {provider.attribution && (
              <p className="mt-1 text-xs text-ink-500">
                Data from{" "}
                <a
                  href={provider.attribution.url}
                  target="_blank"
                  rel="noreferrer"
                  className="text-accent-400 hover:underline"
                >
                  {provider.attribution.label}
                </a>
              </p>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

/**
 * Importing from other services.
 *
 * Parsing happens first and writes nothing: the user sees how many rows are new
 * and how many are already here before committing.
 */
function ServiceImportSection({
  importers,
  onChanged,
  onNotice,
  onError,
  steam,
}: {
  importers: ImporterInfo[];
  onChanged: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
  steam: ReactNode;
}) {
  const [importerId, setImporterId] = useState(importers[0]?.id ?? "");
  const [preview, setPreview] = useState<FileImportPreview | null>(null);
  const [report, setReport] = useState<{ source: string; added: number; skipped: number; failed: number; errors: string[] } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!importerId && importers[0]) setImporterId(importers[0].id);
  }, [importers, importerId]);

  const selected = importers.find((importer) => importer.id === importerId);

  async function choose() {
    if (!importerId) return;
    setBusy(true);
    setReport(null);
    try {
      setPreview(await api.importerPreview(importerId));
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  async function commit() {
    if (!preview) return;
    setBusy(true);
    try {
      const result = await api.importerCommit(preview.importer, preview.path);
      setReport(result);
      setPreview(null);
      onNotice(`${result.added} entries imported`);
      onChanged();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="mt-6">
      <h3 className="text-xs text-ink-500">Import from another service</h3>
      <div className="mt-2 flex flex-wrap items-end gap-2">
        <label className="flex min-w-56 flex-col gap-1 text-xs text-ink-500">
          Service
          <select
            aria-label="Import service"
            value={importerId}
            onChange={(event) => {
              setImporterId(event.target.value);
              setPreview(null);
              setReport(null);
            }}
            className="rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
          >
            {importers.map((importer) => (
              <option key={importer.id} value={importer.id}>
                {importer.label}
              </option>
            ))}
          </select>
        </label>
        <Button onClick={() => void choose()} disabled={busy || !importerId}>
          Choose file…
        </Button>
      </div>

      {selected && <p className="mt-1 text-xs text-ink-500">{selected.note}</p>}

      {preview && (
        <div className="mt-3 rounded-md border border-surface-700 bg-surface-800/60 px-3 py-2 text-xs text-ink-300">
          <p className="text-ink-100">
            {preview.source}: {preview.total} rows · {preview.ready} new ·{" "}
            {preview.duplicates} already here
          </p>
          {preview.warnings.length > 0 && (
            <ul className="mt-1 list-inside list-disc text-warn">
              {preview.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          )}
          <div className="mt-2 flex gap-2">
            <Button variant="primary" onClick={() => void commit()} disabled={busy || preview.ready === 0}>
              {busy ? "Importing…" : `Import ${preview.ready} entries`}
            </Button>
            <Button onClick={() => setPreview(null)}>Cancel</Button>
          </div>
        </div>
      )}

      {report && (
        <div className="mt-3 rounded-md border border-surface-700 bg-surface-800/60 px-3 py-2 text-xs text-ink-300">
          <p className="font-medium text-ink-100">
            {report.source}: {report.added} added · {report.skipped} skipped · {report.failed} failed
          </p>
          {report.errors.length > 0 && (
            <ul className="mt-1 list-inside list-disc text-danger">
              {report.errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          )}
        </div>
      )}

      {steam}
    </section>
  );
}

/** A whole Steam library, signed in rather than typed. */
function StoreLibrariesSection({
  onChanged,
  onNotice,
  onError,
}: {
  onChanged: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
}) {
  const [steam, setSteam] = useState<SteamSettings | null>(null);
  const [busy, setBusy] = useState<"steam" | "signin" | null>(null);
  const [key, setKey] = useState("");
  const [steamId, setSteamId] = useState<string | null>(null);
  const [report, setReport] = useState<LibraryImportReport | null>(null);

  useEffect(() => {
    void api
      .steamSettings()
      .then((current) => {
        setSteam(current);
        setSteamId(current.steamId);
      })
      .catch(() => setSteam(null));

  }, []);

  async function signIn() {
    setBusy("signin");
    setReport(null);
    try {
      const signed = await api.steamWebSignIn();
      setSteam(signed);
      setSteamId(signed.steamId);
      onNotice("Signed in to Steam");
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(null);
    }
  }

  async function signOut() {
    setBusy("signin");
    setReport(null);
    try {
      const signedOut = await api.steamWebSignOut();
      setSteam(signedOut);
      setSteamId(null);
      onNotice("Signed out of Steam");
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(null);
    }
  }

  async function importLibrary() {
    setBusy("steam");
    setReport(null);
    try {
      const result = await api.steamImport(key.trim() === "" ? null : key.trim());
      setReport(result);
      setKey("");
      onNotice(`${result.added} games imported`);
      setSteam(await api.steamSettings());
      onChanged();
    } catch (cause) {
      onError(describeError(cause));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="mt-2">
      <div className="rounded-md border border-surface-700 bg-surface-800/40 p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <span className="text-sm text-ink-100">Steam</span>
            {steam?.hasSession ? (
              <span className="text-xs text-ok">
                signed in as {steam.persona ?? steam.steamId ?? "your account"}
              </span>
            ) : steam?.steamId ? (
              <span className="text-xs text-ink-500">account known, no session</span>
            ) : (
              <span className="text-xs text-ink-500">not signed in</span>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button onClick={() => void signIn()} disabled={busy !== null}>
              {busy === "signin" ? "Waiting for the sign-in…" : "Sign in with Steam"}
            </Button>
            <Button onClick={() => void importLibrary()} disabled={busy !== null}>
              {busy === "steam" ? "Importing…" : "Import library"}
            </Button>
            {(steam?.hasSession || steam?.steamId) && (
              <Button variant="danger" onClick={() => void signOut()} disabled={busy !== null}>
                Sign out
              </Button>
            )}
          </div>
        </div>

        <div className="mt-2 flex flex-wrap items-end gap-2">
          <label className="flex min-w-56 flex-1 flex-col gap-1 text-[11px] text-ink-500">
            Web API key{" "}
            <span className="normal-case text-ink-500">
              {steam?.hasKey ? "(stored)" : "(optional)"}
            </span>
            <input
              aria-label="Steam Web API key"
              type="password"
              value={key}
              onChange={(event) => setKey(event.target.value)}
              placeholder={steam?.hasKey ? "Replace the stored key…" : "Paste a key to import everything"}
              className={`${inputClass} h-9 py-1.5 font-mono text-xs`}
            />
          </label>
        </div>
        <p className="mt-1 text-[11px] text-ink-500">
          {steamId
            ? "Signed in: Import library reads the whole account. The key below is only a fallback."
            : "Sign in with Steam, then Import library reads the whole account — no key, no SteamDB. Without sign-in it imports what is installed here."}
        </p>
      </div>

      {report && (
        <div className="mt-2 rounded-md border border-surface-700 bg-surface-800/60 px-3 py-2 text-xs text-ink-300">
          <p className="font-medium text-ink-100">
            {report.source}: {report.added} added · {report.skipped} already here ·{" "}
            {report.failed} failed
            {report.covers > 0 ? ` · ${report.covers} covers` : ""}
          </p>
          {report.errors.length > 0 && (
            <ul className="mt-1 list-inside list-disc text-danger">
              {report.errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

/** SteamGridDB cover art, which is a setting rather than an import. */
function CoverArtSection({
  onNotice,
  onError,
}: {
  onNotice: (message: string) => void;
  onError: (message: string) => void;
}) {
  const [gridKey, setGridKey] = useState("");
  const [hasGridKey, setHasGridKey] = useState(false);

  useEffect(() => {
    void api.steamgriddbStatus().then(setHasGridKey).catch(() => setHasGridKey(false));
  }, []);

  return (
    <section className="mt-6">
      <h3 className="text-xs text-ink-500">Cover art</h3>
      <div className="mt-2 rounded-md border border-surface-700 bg-surface-800/40 p-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm text-ink-100">SteamGridDB</span>
          <span className={`ml-auto text-xs ${hasGridKey ? "text-ok" : "text-warn"}`}>
            {hasGridKey ? "key stored" : "key needed"}
          </span>
        </div>
        <div className="mt-2 flex flex-wrap items-end gap-2">
          <label className="flex min-w-56 flex-1 flex-col gap-1 text-[11px] text-ink-500">
            SteamGridDB API key
            <input
              aria-label="SteamGridDB API key"
              type="password"
              value={gridKey}
              onChange={(event) => setGridKey(event.target.value)}
              placeholder={hasGridKey ? "Replace the stored key…" : "Paste a key…"}
              className={`${inputClass} h-9 py-1.5 font-mono text-xs`}
            />
          </label>
          <Button
            onClick={() =>
              void (async () => {
                try {
                  await api.setSteamgriddbKey(gridKey.trim());
                  setGridKey("");
                  setHasGridKey(true);
                  onNotice("SteamGridDB key saved");
                } catch (cause) {
                  onError(describeError(cause));
                }
              })()
            }
            disabled={gridKey.trim() === ""}
          >
            Save key
          </Button>
          {hasGridKey && (
            <Button
              variant="danger"
              onClick={() =>
                void (async () => {
                  try {
                    await api.clearSteamgriddbKey();
                    setHasGridKey(false);
                    onNotice("SteamGridDB key removed");
                  } catch (cause) {
                    onError(describeError(cause));
                  }
                })()
              }
            >
              Remove
            </Button>
          )}
        </div>
        <p className="mt-1 text-[11px] text-ink-500">
          Portrait art is fetched automatically for games you add or import.{" "}
          <button
            type="button"
            onClick={() =>
              void openUrl("https://www.steamgriddb.com/profile/preferences/api").catch((cause) =>
                onError(describeError(cause)),
              )
            }
            className="text-accent-400 hover:underline"
          >
            Get a free SteamGridDB key
          </button>
        </p>
      </div>

    </section>
  );
}
