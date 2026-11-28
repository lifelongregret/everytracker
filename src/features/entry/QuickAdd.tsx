import { useEffect, useMemo, useRef, useState } from "react";
import { Button, Dialog, inputClass } from "../../components/ui";
import { describeError } from "../../lib/errors";
import { api } from "../../lib/ipc";
import { MEDIA_TYPE_LABELS_SINGULAR } from "../../lib/library";
import { DEFAULT_STATUS, MEDIA_TYPES } from "../../lib/types";
import type { MediaType, ProviderInfo, SearchHit, ShowCategory } from "../../lib/types";

interface Props {
  onClose: () => void;
  onCreated: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
}

const TYPE_HINTS: Record<MediaType, string> = {
  game: "Searches Steam.",
  book: "Searches Open Library.",
  movie: "Searches TMDB, which needs a free API key.",
  show: "Searches AniList, and TMDB for live action.",
};

/**
 * Add an entry, with the catalogue's own suggestions under the title.
 *
 * The type comes first because it decides who is asked: Steam knows nothing
 * about books. Picking a suggestion creates the entry and fills it from that
 * provider in one step, so the common case is type, click, done.
 */
export function QuickAdd({ onClose, onCreated, onNotice, onError }: Props) {
  const [mediaType, setMediaType] = useState<MediaType>("game");
  const [category, setCategory] = useState<ShowCategory | "none">("none");
  const [title, setTitle] = useState("");
  const [suggestions, setSuggestions] = useState<SearchHit[]>([]);
  const [chosen, setChosen] = useState<SearchHit | null>(null);
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [searching, setSearching] = useState(false);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    input.current?.focus();
    void api.metadataProviders().then(setProviders).catch(() => setProviders([]));
  }, []);

  // A type with no usable provider is worth saying out loud rather than silently
  // returning nothing.
  const searchable = useMemo(() => {
    const usable = providers.filter(
      (provider) => provider.mediaTypes.includes(mediaType) && (!provider.requiresKey || provider.hasKey),
    );
    return usable.length > 0;
  }, [providers, mediaType]);

  // Typing searches, pausing so a provider is not asked on every keystroke.
  useEffect(() => {
    const query = title.trim();
    if (query.length < 2) {
      setSuggestions([]);
      setOpen(false);
      return;
    }

    let cancelled = false;
    const timer = setTimeout(async () => {
      setSearching(true);
      try {
        const hits = await api.suggestEntries(mediaType, query);
        if (cancelled) return;
        setSuggestions(hits);
        setOpen(hits.length > 0);
        setActive(-1);
      } catch {
        if (!cancelled) setSuggestions([]);
      } finally {
        if (!cancelled) setSearching(false);
      }
    }, 350);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [title, mediaType, providers.length]);

  function pick(hit: SearchHit) {
    setChosen(hit);
    setTitle(hit.title);
    setOpen(false);
    setActive(-1);
  }

  function changeType(next: MediaType) {
    setMediaType(next);
    setChosen(null);
    setSuggestions([]);
    setOpen(false);
  }

  async function create() {
    const clean = title.trim();
    if (clean === "") {
      setProblem("A title is required.");
      return;
    }

    setBusy(true);
    setProblem(null);
    try {
      const created = await api.createEntry({
        mediaType,
        category: mediaType === "show" && category !== "none" ? category : null,
        title: clean,
        releaseYear: chosen?.year ?? null,
        status: DEFAULT_STATUS[mediaType],
      });

      if (chosen) {
        // Fill it in from the catalogue that suggested it. A failure here leaves
        // a valid, if bare, entry — so it is reported, not fatal.
        try {
          await api.metadataApply({
            entryId: created.id,
            provider: chosen.provider,
            externalId: chosen.externalId,
            mediaType,
            fields: ["description", "releaseYear", "category"],
            addCredits: true,
            addSeasons: true,
            fetchCover: true,
          });
          onNotice(`${created.title} added, details filled from ${chosen.provider}`);
        } catch (cause) {
          onNotice(`${created.title} added; details could not be fetched`);
          onError(describeError(cause));
        }
      } else {
        onNotice(`${created.title} added`);
      }

      onCreated();
      onClose();
    } catch (cause) {
      setProblem(describeError(cause));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      title="Add entry"
      subtitle="Type a title and pick it from the suggestions, or just add it by hand."
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" onClick={() => void create()} disabled={busy}>
            {busy ? "Adding…" : "Create"}
          </Button>
        </>
      }
    >
      {problem && (
        <div
          role="alert"
          className="mb-4 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger"
        >
          {problem}
        </div>
      )}

      <div className="flex flex-wrap items-start gap-3">
        <label className="flex w-36 flex-col gap-1.5">
          <span className="text-[11px] uppercase tracking-wide text-ink-500">Type</span>
          <select
            aria-label="Type"
            value={mediaType}
            onChange={(event) => changeType(event.target.value as MediaType)}
            className={`${inputClass} h-10 py-2`}
          >
            {MEDIA_TYPES.map((type) => (
              <option key={type} value={type}>
                {MEDIA_TYPE_LABELS_SINGULAR[type]}
              </option>
            ))}
          </select>
        </label>

        {mediaType === "show" && (
          <label className="flex w-32 flex-col gap-1.5">
            <span className="text-[11px] uppercase tracking-wide text-ink-500">Category</span>
            <select
              aria-label="Category"
              value={category}
              onChange={(event) => setCategory(event.target.value as ShowCategory | "none")}
              className={`${inputClass} h-10 py-2`}
            >
              <option value="none">Unset</option>
              <option value="anime">Anime</option>
              <option value="tv">TV</option>
            </select>
          </label>
        )}

        <div className="relative min-w-64 flex-1">
          <label className="flex flex-col gap-1.5">
            <span className="text-[11px] uppercase tracking-wide text-ink-500">Title</span>
            <input
              ref={input}
              aria-label="Title"
              role="combobox"
              aria-expanded={open}
              aria-controls="quick-add-suggestions"
              aria-autocomplete="list"
              value={title}
              onChange={(event) => {
                setTitle(event.target.value);
                setChosen(null);
              }}
              onFocus={() => suggestions.length > 0 && setOpen(true)}
              onKeyDown={(event) => {
                if (event.key === "ArrowDown" && open) {
                  event.preventDefault();
                  setActive((current) => Math.min(suggestions.length - 1, current + 1));
                } else if (event.key === "ArrowUp" && open) {
                  event.preventDefault();
                  setActive((current) => Math.max(-1, current - 1));
                } else if (event.key === "Enter" && open && active >= 0) {
                  event.preventDefault();
                  pick(suggestions[active]!);
                } else if (event.key === "Escape" && open) {
                  event.preventDefault();
                  setOpen(false);
                } else if (event.key === "Enter") {
                  event.preventDefault();
                  void create();
                }
              }}
              placeholder="Start typing a title…"
              className={`${inputClass} h-10 py-2`}
            />
          </label>

          {open && (
            <ul
              id="quick-add-suggestions"
              role="listbox"
              className="absolute z-20 mt-2 max-h-[22rem] w-full overflow-y-auto rounded-xl border border-surface-600 bg-surface-800 py-1.5 shadow-2xl shadow-black/70"
            >
              {suggestions.map((hit, index) => (
                <li
                  key={`${hit.provider}-${hit.externalId}`}
                  role="option"
                  aria-selected={index === active}
                  // Picked on mousedown so the input keeps focus and the list
                  // does not close before the click lands.
                  onMouseDown={(event) => {
                    event.preventDefault();
                    pick(hit);
                  }}
                  onMouseEnter={() => setActive(index)}
                  className={`flex cursor-pointer items-baseline gap-3 px-3.5 py-2.5 text-left text-sm ${
                    index === active ? "bg-surface-700 text-ink-100" : "text-ink-300"
                  }`}
                >
                  <span className="min-w-0 flex-1 truncate">
                    {hit.title}
                    {hit.year ? <span className="text-ink-500"> ({hit.year})</span> : null}
                  </span>
                  <span className="shrink-0 text-[11px] uppercase tracking-wide text-ink-500">
                    {hit.provider}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>

      <p className="mt-4 text-xs text-ink-500">
        {searching
          ? "Searching…"
          : chosen
            ? `Picked from ${chosen.provider}. The rest is filled in when you press Create.`
            : searchable
              ? TYPE_HINTS[mediaType]
              : `${TYPE_HINTS[mediaType]} No provider is enabled for this type, so no suggestions appear — the entry will be added by hand.`}
      </p>
    </Dialog>
  );
}
