import { useCallback, useEffect, useState } from "react";
import { Button, ProgressBar, inputClass } from "../../components/ui";
import { describeError } from "../../lib/errors";
import { api } from "../../lib/ipc";
import type { Episode, Season, SeasonStatus } from "../../lib/types";

const SEASON_STATUS_LABELS: Record<SeasonStatus, string> = {
  not_watched: "Not watched",
  watched: "Watched",
  dropped: "Dropped",
};

/**
 * Seasons and episodes. Every action is applied immediately: episode ticks,
 * season status and structure are separate facts, not part of the entry form,
 * and the backend recomputes the show's status after each one.
 */
export function ShowsEditor({
  entryId,
  onChanged,
  onError,
}: {
  entryId: number;
  onChanged: () => void;
  onError: (message: string) => void;
}) {
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [episodes, setEpisodes] = useState<Record<number, Episode[]>>({});
  const [loading, setLoading] = useState(true);

  const [newNumber, setNewNumber] = useState("1");
  const [newTitle, setNewTitle] = useState("");
  const [newEpisodes, setNewEpisodes] = useState("12");

  const report = useCallback((cause: unknown) => onError(describeError(cause)), [onError]);

  const load = useCallback(async () => {
    try {
      const next = await api.entrySeasons(entryId);
      setSeasons(next);
      const nextEpisodes = await Promise.all(
        next.map((season) =>
          api.seasonEpisodes(season.id).then((list) => [season.id, list] as const),
        ),
      );
      setEpisodes(Object.fromEntries(nextEpisodes));
      setNewNumber(String((next.at(-1)?.number ?? 0) + 1));
    } catch (cause) {
      report(cause);
    } finally {
      setLoading(false);
    }
  }, [entryId, report]);

  useEffect(() => {
    void load();
  }, [load]);

  async function apply(action: () => Promise<unknown>) {
    try {
      await action();
      await load();
      onChanged();
    } catch (cause) {
      report(cause);
    }
  }

  async function addSeason() {
    const number = Number(newNumber);
    const count = Number(newEpisodes);
    if (!Number.isInteger(number) || number < 1) {
      onError("Season number must be a whole number of 1 or more.");
      return;
    }
    if (!Number.isInteger(count) || count < 0) {
      onError("Episode count must be a whole number of 0 or more.");
      return;
    }
    await apply(async () => {
      await api.addSeason(entryId, number, newTitle.trim() === "" ? null : newTitle.trim(), count);
      setNewTitle("");
    });
  }

  if (loading) return <p className="text-sm text-ink-500">Loading seasons…</p>;

  return (
    <div className="flex flex-col gap-4">
      {seasons.length === 0 && (
        <p className="text-sm text-ink-500">
          No seasons yet. Add one below — placeholder episodes are created so you can tick them off.
        </p>
      )}

      {seasons.map((season) => {
        const list = episodes[season.id] ?? [];
        const ratio = season.episodeCount > 0 ? season.watchedCount / season.episodeCount : null;

        return (
          <section
            key={season.id}
            className="rounded-lg border border-surface-700 bg-surface-800/40 p-3"
          >
            <header className="flex flex-wrap items-center gap-2">
              <h3 className="text-sm font-medium text-ink-100">
                {season.title ? season.title : `Season ${season.number}`}
                {season.title && <span className="text-ink-500"> · S{season.number}</span>}
              </h3>

              <span className="text-xs text-ink-500 tabular-nums">
                {season.watchedCount}/{season.episodeCount} episodes
              </span>

              <select
                aria-label={`Status for season ${season.number}`}
                value={season.status}
                onChange={(event) =>
                  void apply(() =>
                    api.setSeasonStatus(season.id, event.target.value as SeasonStatus),
                  )
                }
                className="ml-auto rounded-md border border-surface-600 bg-surface-800 px-2 py-1 text-xs text-ink-100"
              >
                {(Object.keys(SEASON_STATUS_LABELS) as SeasonStatus[]).map((status) => (
                  <option key={status} value={status}>
                    {SEASON_STATUS_LABELS[status]}
                  </option>
                ))}
              </select>

              <Button onClick={() => void apply(() => api.setSeasonWatched(season.id, true))}>
                Tick all
              </Button>
              <Button onClick={() => void apply(() => api.setSeasonWatched(season.id, false))}>
                Clear
              </Button>
              <Button
                onClick={() => void apply(() => api.addEpisodes(season.id, 1))}
                title="Append one episode"
              >
                +1
              </Button>
              <Button
                variant="danger"
                onClick={() => {
                  if (confirm(`Remove season ${season.number} and its episodes?`)) {
                    void apply(() => api.removeSeason(season.id));
                  }
                }}
              >
                Remove
              </Button>
            </header>

            {ratio !== null && (
              <div className="mt-2">
                <ProgressBar ratio={ratio} />
              </div>
            )}

            <ul className="mt-3 flex flex-wrap gap-1.5">
              {list.map((episode) => (
                <li key={episode.id}>
                  <button
                    type="button"
                    title={episode.title ?? `Episode ${episode.number}`}
                    aria-pressed={episode.watched}
                    onClick={() =>
                      void apply(() => api.setEpisodeWatched(episode.id, !episode.watched))
                    }
                    className={`h-8 w-8 rounded-md text-xs tabular-nums transition ${
                      episode.watched
                        ? "bg-accent-500 text-white"
                        : "border border-surface-600 text-ink-300 hover:border-accent-400"
                    }`}
                  >
                    {episode.number}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        );
      })}

      <section className="rounded-lg border border-dashed border-surface-600 p-3">
        <h3 className="text-xs text-ink-500">Add season</h3>
        <div className="mt-2 flex flex-wrap items-end gap-2">
          <label className="flex w-20 flex-col gap-1 text-xs text-ink-500">
            Number
            <input
              value={newNumber}
              onChange={(event) => setNewNumber(event.target.value)}
              inputMode="numeric"
              className={inputClass}
            />
          </label>
          <label className="flex min-w-40 flex-1 flex-col gap-1 text-xs text-ink-500">
            Title (optional)
            <input
              value={newTitle}
              onChange={(event) => setNewTitle(event.target.value)}
              placeholder="Season 1"
              className={inputClass}
            />
          </label>
          <label className="flex w-24 flex-col gap-1 text-xs text-ink-500">
            Episodes
            <input
              value={newEpisodes}
              onChange={(event) => setNewEpisodes(event.target.value)}
              inputMode="numeric"
              className={inputClass}
            />
          </label>
          <Button variant="primary" onClick={() => void addSeason()}>
            Add
          </Button>
        </div>
      </section>
    </div>
  );
}
