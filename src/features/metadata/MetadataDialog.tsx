import { useCallback, useEffect, useState } from "react";
import { Button, Dialog, Dropdown, inputClass } from "../../components/ui";
import { describeError } from "../../lib/errors";
import { api } from "../../lib/ipc";
import type {
  Entry,

  ProviderDetails,
  ProviderInfo,
  SearchHit,
} from "../../lib/types";

interface Props {
  entry: Entry;
  onClose: () => void;
  onApplied: (entry: Entry) => void;
  onError: (message: string) => void;
}

/** Which fields the user may take from a provider. */
const FIELDS: { key: string; label: string; readable: (details: ProviderDetails) => string }[] = [
  { key: "title", label: "Title", readable: (details) => details.title },
  {
    key: "originalTitle",
    label: "Original title",
    readable: (details) => details.originalTitle ?? "—",
  },
  {
    key: "releaseYear",
    label: "Release year",
    readable: (details) => (details.releaseYear ? String(details.releaseYear) : "—"),
  },
  {
    key: "description",
    label: "Description",
    readable: (details) =>
      details.description
        ? `${details.description.slice(0, 90)}${details.description.length > 90 ? "…" : ""}`
        : "—",
  },
  {
    key: "runtimeMinutes",
    label: "Runtime",
    readable: (details) => (details.runtimeMinutes ? `${details.runtimeMinutes} min` : "—"),
  },
  {
    key: "category",
    label: "Anime / TV",
    readable: (details) => details.category ?? "—",
  },
];

/**
 * Search a provider, preview what it offers, then take only the fields the user
 * ticks. Nothing is written before the Apply button, and nothing is overwritten
 * that was not explicitly selected.
 */
export function MetadataDialog({ entry, onClose, onApplied, onError }: Props) {
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [providerId, setProviderId] = useState("");
  const [query, setQuery] = useState(entry.title);
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [details, setDetails] = useState<ProviderDetails | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(
    new Set(["title", "releaseYear", "description"]),
  );
  const [addCredits, setAddCredits] = useState(true);
  const [addSeasons, setAddSeasons] = useState(true);
  const [fetchCover, setFetchCover] = useState(true);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    void (async () => {
      try {
        const list = await api.metadataProviders();
        const usable = list.filter(
          (provider) =>
            provider.mediaTypes.includes(entry.mediaType) && (!provider.requiresKey || provider.hasKey),
        );
        setProviders(usable);
        setProviderId(usable[0]?.id ?? "");
      } catch (cause) {
        onError(describeError(cause));
      }
    })();
  }, [entry.mediaType, onError]);

  const search = useCallback(async () => {
    if (!providerId) return;
    setBusy(true);
    setProblem(null);
    setDetails(null);
    try {
      setHits(await api.metadataSearch(providerId, query, entry.mediaType));
    } catch (cause) {
      setProblem(describeError(cause));
      setHits(null);
    } finally {
      setBusy(false);
    }
  }, [providerId, query, entry.mediaType]);

  async function preview(hit: SearchHit) {
    setBusy(true);
    setProblem(null);
    try {
      const result = await api.metadataPreview(
        hit.provider,
        hit.externalId,
        entry.mediaType,
        hit.year,
      );
      setDetails(result);
      // Only offer fields the provider actually has.
      setChosen(
        new Set(
          FIELDS.filter((field) => field.readable(result) !== "—").map((field) => field.key),
        ),
      );
    } catch (cause) {
      setProblem(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  async function apply() {
    if (!details) return;
    setBusy(true);
    setProblem(null);
    try {
      const updated = await api.metadataApply({
        entryId: entry.id,
        provider: details.provider,
        externalId: details.externalId,
        mediaType: entry.mediaType,
        fields: [...chosen],
        addCredits,
        addSeasons,
        fetchCover,
      });
      onApplied(updated);
      onClose();
    } catch (cause) {
      setProblem(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  // Remote images are fetched through Rust, so keep them in a small map.
  const [thumbs, setThumbs] = useState<Record<string, string>>({});

  useEffect(() => {
    const urls = [
      ...(hits ?? []).map((hit) => hit.coverUrl),
      details?.coverUrl ?? null,
    ].filter((url): url is string => Boolean(url) && !(url! in thumbs));

    if (urls.length === 0) return;

    let cancelled = false;
    void (async () => {
      for (const url of urls) {
        try {
          const data = await api.metadataThumbnail(url);
          if (!cancelled && data) {
            setThumbs((previous) => ({ ...previous, [url]: data }));
          }
        } catch {
          // A missing thumbnail is not worth reporting.
        }
      }
    })();

    return () => {
      cancelled = true;
    };
    // `thumbs` is read to avoid refetching, but must not retrigger the effect.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hits, details]);

  const noProviders = providers.length === 0;

  return (
    <Dialog
      wide
      title="Find online"
      subtitle={providers.length > 0 ? "Search, preview, then choose what to keep." : undefined}
      onClose={onClose}
      footer={
        details ? (
          <>
            <Button onClick={() => setDetails(null)}>Back to results</Button>
            <Button variant="primary" onClick={() => void apply()} disabled={busy}>
              {busy ? "Applying…" : "Apply selected"}
            </Button>
          </>
        ) : (
          <Button onClick={onClose}>Close</Button>
        )
      }
    >
      {problem && (
        <div
          role="alert"
          className="mb-4 rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-sm text-red-200"
        >
          {problem}
        </div>
      )}

      {noProviders ? (
        <p className="text-sm text-ink-300">
          No provider is available for this media type yet. TMDB needs a key: Settings → Providers.
        </p>
      ) : details ? (
        <div className="flex flex-col gap-4">
          <div className="flex gap-4">
            {details.coverUrl && thumbs[details.coverUrl] && (
              <img
                src={thumbs[details.coverUrl]}
                alt=""
                className="h-40 w-28 shrink-0 rounded-md border border-surface-700 object-cover"
              />
            )}
            <div className="text-sm">
              <p className="text-base font-medium text-ink-100">{details.title}</p>
              <p className="mt-1 text-ink-500">
                {details.releaseYear ?? "year unknown"} · {details.provider}
              </p>
              {details.seasons.length > 0 && (
                <p className="mt-1 text-xs text-ink-500">
                  {details.seasons.length} seasons ·{" "}
                  {details.seasons.reduce((total, season) => total + season.episodes.length, 0)}{" "}
                  episodes
                </p>
              )}
              {details.credits.length > 0 && (
                <p className="mt-1 text-xs text-ink-500">
                  {details.credits.length} credits, e.g.{" "}
                  {details.credits
                    .slice(0, 3)
                    .map((credit) => `${credit.role}: ${credit.name}`)
                    .join(", ")}
                </p>
              )}
            </div>
          </div>

          <table className="w-full text-sm">
            <thead>
              <tr className="border-b border-surface-800 text-left text-xs uppercase tracking-wide text-ink-500">
                <th className="w-8 py-2" />
                <th className="py-2 pr-3 font-medium">Field</th>
                <th className="py-2 pr-3 font-medium">Now</th>
                <th className="py-2 font-medium">From {details.provider}</th>
              </tr>
            </thead>
            <tbody>
              {FIELDS.map((field) => {
                const offered = field.readable(details);
                const disabled = offered === "—";
                return (
                  <tr key={field.key} className="border-b border-surface-800/60">
                    <td className="py-1.5">
                      <input
                        type="checkbox"
                        aria-label={`Take ${field.label}`}
                        disabled={disabled}
                        checked={chosen.has(field.key) && !disabled}
                        onChange={(event) => {
                          const next = new Set(chosen);
                          if (event.target.checked) next.add(field.key);
                          else next.delete(field.key);
                          setChosen(next);
                        }}
                      />
                    </td>
                    <td className="py-1.5 pr-3 text-ink-300">{field.label}</td>
                    <td className="py-1.5 pr-3 text-ink-500">
                      {currentValue(entry, field.key)}
                    </td>
                    <td className={`py-1.5 ${disabled ? "text-ink-500" : "text-ink-100"}`}>
                      {offered}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          <div className="flex flex-wrap gap-4 text-sm text-ink-300">
            {details.credits.length > 0 && (
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={addCredits}
                  onChange={(event) => setAddCredits(event.target.checked)}
                />
                Add {details.credits.length} credits
              </label>
            )}
            {entry.mediaType === "show" && details.seasons.length > 0 && (
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={addSeasons}
                  onChange={(event) => setAddSeasons(event.target.checked)}
                />
                Add seasons and episodes
              </label>
            )}
            {details.coverUrl && (
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={fetchCover}
                  onChange={(event) => setFetchCover(event.target.checked)}
                />
                Download the cover
              </label>
            )}
          </div>

          <p className="text-xs text-ink-500">
            Fields you leave unticked, and anything already in the entry, stay exactly as they are.
          </p>
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <Dropdown
              label="Provider"
              value={providerId}
              options={providers.map((provider) => ({
                value: provider.id,
                label: provider.label,
              }))}
              onChange={setProviderId}
            />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void search();
              }}
              aria-label="Search query"
              placeholder="Title…"
              className={`${inputClass} max-w-sm flex-1`}
            />
            <Button variant="primary" onClick={() => void search()} disabled={busy || !providerId}>
              {busy ? "Searching…" : "Search"}
            </Button>
          </div>

          {hits === null ? (
            <p className="text-xs text-ink-500">
              Searches leave this machine only for the provider you pick.
            </p>
          ) : hits.length === 0 ? (
            <p className="text-sm text-ink-300">Nothing found. Try a shorter title.</p>
          ) : (
            <ul className="divide-y divide-surface-800">
              {hits.map((hit) => (
                <li key={`${hit.provider}-${hit.externalId}`}>
                  <button
                    type="button"
                    onClick={() => void preview(hit)}
                    className="flex w-full items-center gap-3 py-2 text-left hover:bg-surface-800/50"
                  >
                    {hit.coverUrl && thumbs[hit.coverUrl] ? (
                      <img
                        src={thumbs[hit.coverUrl]}
                        alt=""
                        className="h-14 w-10 rounded border border-surface-700 object-cover"
                      />
                    ) : (
                      <span className="flex h-14 w-10 items-center justify-center rounded border border-surface-700 text-ink-500">
                        ▦
                      </span>
                    )}
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-sm text-ink-100">
                        {hit.title} {hit.year ? `(${hit.year})` : ""}
                      </span>
                      {hit.subtitle && (
                        <span className="block truncate text-xs text-ink-500">{hit.subtitle}</span>
                      )}
                    </span>
                    <span className="text-xs text-ink-500">Preview →</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Dialog>
  );
}

function currentValue(entry: Entry, key: string): string {
  switch (key) {
    case "title":
      return entry.title;
    case "originalTitle":
      return entry.originalTitle ?? "—";
    case "releaseYear":
      return entry.releaseYear ? String(entry.releaseYear) : "—";
    case "description":
      return entry.description ? "set" : "—";
    case "runtimeMinutes":
      return entry.runtimeMinutes ? `${entry.runtimeMinutes} min` : "—";
    case "category":
      return entry.category ?? "—";
    default:
      return "—";
  }
}
