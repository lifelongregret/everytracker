import { useCallback, useEffect, useMemo, useState } from "react";
import { Button, Dropdown, GRADE_FILLS, GradeBadge, MediaIcon, ScoreBadge } from "../../components/ui";
import { coverUrl } from "../../lib/covers";
import { formatDate, scoreColour } from "../../lib/format";
import { api } from "../../lib/ipc";
import {
  CATEGORY_OPTIONS,
  MEDIA_TYPE_OPTIONS,
  isFinished,
  isDropped,
} from "../../lib/library";
import { exportFileName, svgToPngBase64 } from "../../lib/rasterise";
import { buildTiers, sortForTiers, tierHeading } from "../../lib/tierlist";
import type { TierMode, TierRow } from "../../lib/tierlist";
import type { Entry, Grade, MediaType, ShowCategory } from "../../lib/types";
import { buildTierListSvg } from "./export";

interface Props {
  version: number;
  coversDir: string | null;
  onOpenEntry: (entry: Entry) => void;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
}

export function TierListView({ version, coversDir, onOpenEntry, onError, onNotice }: Props) {
  const [mode, setMode] = useState<TierMode>("grade");
  const [mediaType, setMediaType] = useState<MediaType | "all">("all");
  const [category, setCategory] = useState<ShowCategory | "all">("all");
  const [entries, setEntries] = useState<Entry[]>([]);
  const [loading, setLoading] = useState(true);
  const [exporting, setExporting] = useState(false);

  const load = useCallback(async () => {
    try {
      const fetched = await api.listEntries({
        mediaType: mediaType === "all" ? null : mediaType,
        category: category === "all" ? null : category,
        sort: "rating",
        descending: true,
      });
      setEntries(fetched);
    } catch (cause) {
      onError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, [mediaType, category, onError]);

  useEffect(() => {
    void load();
  }, [load, version]);

  const rows = useMemo(() => buildTiers(sortForTiers(entries), mode), [entries, mode]);
  const heading = tierHeading(mediaType, category);
  const filled = rows.reduce((total, row) => total + row.entries.length, 0);

  async function saveImage() {
    setExporting(true);
    try {
      const ids = rows.flatMap((row) => row.entries.map((entry) => entry.id));
      const covers = await api.coverDataUrls(ids);
      const { svg, width, height } = buildTierListSvg({
        rows,
        mode,
        heading,
        covers,
        generatedOn: formatDate(new Date().toISOString().slice(0, 10)),
      });
      const png = await svgToPngBase64(svg, width, height);
      const saved = await api.exportTierList(png, exportFileName(mode));
      if (saved) onNotice(`Saved to ${saved}`);
    } catch (cause) {
      onError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setExporting(false);
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-surface-800 px-5 py-3">
        <div className="flex overflow-hidden rounded-md border border-surface-600">
          {(["grade", "score"] as const).map((candidate) => (
            <button
              key={candidate}
              type="button"
              onClick={() => setMode(candidate)}
              aria-pressed={mode === candidate}
              className={`px-3 py-1.5 text-sm capitalize ${
                mode === candidate
                  ? "bg-surface-700 text-ink-100"
                  : "text-ink-500 hover:bg-surface-800"
              }`}
            >
              {candidate}
            </button>
          ))}
        </div>

        <Dropdown
          label="Media type"
          value={mediaType}
          options={MEDIA_TYPE_OPTIONS}
          onChange={(next) => {
            setMediaType(next);
            setCategory("all");
          }}
        />

        {mediaType === "show" && (
          <Dropdown
            label="Show category"
            value={category}
            options={CATEGORY_OPTIONS}
            onChange={(next) => setCategory(next)}
          />
        )}

        <span className="text-xs text-ink-500">
          {filled} {filled === 1 ? "entry" : "entries"}
        </span>

        <div className="ml-auto">
          <Button onClick={() => void saveImage()} disabled={exporting || filled === 0}>
            {exporting ? "Rendering…" : "Save as image…"}
          </Button>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        {loading ? (
          <p className="text-sm text-ink-500">Loading…</p>
        ) : filled === 0 ? (
          <p className="py-16 text-center text-sm text-ink-500">
            Nothing to rank here yet. Rate something in the Library and it will appear.
          </p>
        ) : (
          <div className="flex flex-col gap-3">
            {rows.map((row) => (
              <TierRowView
                key={row.key}
                row={row}
                mode={mode}
                coversDir={coversDir}
                onOpenEntry={onOpenEntry}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function TierRowView({
  row,
  mode,
  coversDir,
  onOpenEntry,
}: {
  row: TierRow;
  mode: TierMode;
  coversDir: string | null;
  onOpenEntry: (entry: Entry) => void;
}) {
  // Colour goes in the block, not the text: a filled tier label reads at a
  // glance and keeps the letter dark and legible.
  const fill =
    mode === "grade"
      ? row.key === "none"
        ? undefined
        : GRADE_FILLS[row.label as Grade]
      : row.key === "none"
        ? undefined
        : (scoreColour(Number(row.label)) ?? undefined);

  // The top of the board glows, in both modes.
  const shining =
    fill !== undefined && (mode === "grade" ? row.label === "S" : row.label === "10");

  return (
    <section className="flex gap-3">
      <div
        style={{
          backgroundColor: fill,
          boxShadow: shining ? "0 0 14px rgba(255,59,92,0.55)" : undefined,
        }}
        className={`flex w-14 shrink-0 items-center justify-center rounded-lg border ${
          fill ? "border-transparent" : "border-surface-700 bg-surface-900"
        }`}
      >
        <span
          className={`text-lg font-bold ${fill ? "text-[#141414]" : "text-ink-500"}`}
        >
          {row.label}
        </span>
      </div>

      <div className="flex min-h-24 flex-1 flex-wrap gap-2 rounded-lg border border-surface-800 p-2">
        {row.entries.length === 0 ? (
          <span className="self-center px-1 text-xs text-ink-500/70">—</span>
        ) : (
          row.entries.map((entry) => (
            <TierCard
              key={entry.id}
              entry={entry}
              coversDir={coversDir}
              onOpen={() => onOpenEntry(entry)}
            />
          ))
        )}
      </div>
    </section>
  );
}

function TierCard({
  entry,
  coversDir,
  onOpen,
}: {
  entry: Entry;
  coversDir: string | null;
  onOpen: () => void;
}) {
  const url = coverUrl(coversDir, entry.coverPath);
  const [broken, setBroken] = useState(false);
  const title = entry.releaseYear ? `${entry.title} (${entry.releaseYear})` : entry.title;

  return (
    <button
      type="button"
      onClick={onOpen}
      title={`${title}${isFinished(entry) ? " · finished" : isDropped(entry) ? " · dropped" : ""}`}
      className="group w-[104px] text-left"
    >
      <div className="relative aspect-[2/3] w-full overflow-hidden rounded-md border border-surface-700 bg-gradient-to-br from-surface-800 to-surface-900 group-hover:border-surface-600">
        {url && !broken ? (
          <img
            src={url}
            alt=""
            loading="lazy"
            onError={() => setBroken(true)}
            className="h-full w-full object-cover"
          />
        ) : (
          <div className="flex h-full items-center justify-center text-ink-500/50">
            <MediaIcon mediaType={entry.mediaType} category={entry.category} className="h-7 w-7" />
          </div>
        )}
        <div className="absolute top-1 left-1">
          <ScoreBadge rating={entry.rating} />
        </div>
        <div className="absolute top-1 right-1">
          <GradeBadge grade={entry.grade} />
        </div>
      </div>
      <p className="mt-1 truncate text-[11px] text-ink-500 group-hover:text-ink-300">{title}</p>
    </button>
  );
}
