import { api } from "./ipc";
import type { Season } from "./types";

export interface SmokeStep {
  name: string;
  ok: boolean;
  detail?: string;
}

function assert(condition: boolean, message: string): void {
  if (!condition) throw new Error(message);
}

/**
 * Drives the whole IPC surface the way the real UI will, then removes what it
 * created. It exists so the backend can be verified before any of the screens
 * exist; v0.1.0 replaces the scaffolding screen that hosts it.
 */
export async function runIpcSmokeTest(): Promise<SmokeStep[]> {
  const steps: SmokeStep[] = [];
  const record = (name: string, detail?: string) => steps.push({ name, ok: true, detail });

  let entryId: number | null = null;
  try {
    const entry = await api.createEntry({
      mediaType: "show",
      category: "anime",
      title: "IPC smoke test",
      releaseYear: 2000,
      status: "not_watched",
    });
    entryId = entry.id;
    record("create entry", `#${entry.id} ${entry.title}`);

    const season: Season = await api.addSeason(entry.id, 1, "Season 1", 2);
    assert(season.episodeCount === 2, "season should have two placeholder episodes");
    record("add season", `season ${season.number} · ${season.episodeCount} episodes`);

    const episodes = await api.seasonEpisodes(season.id);
    assert(episodes.length === 2, "two episodes expected");
    record("list episodes", `${episodes.length} episodes`);

    for (const episode of episodes) {
      await api.setEpisodeWatched(episode.id, true);
    }
    const seasons = await api.entrySeasons(entry.id);
    assert(seasons[0]?.status === "watched", "season should flip to watched");
    const rolled = await api.getEntry(entry.id);
    assert(rolled.status === "watched", "show status should roll up to watched");
    record("episode rollup", `season ${seasons[0]?.status} → show ${rolled.status}`);

    const tags = await api.setEntryTags(entry.id, ["Smoke", "temporary"]);
    assert(tags.length === 2, "two tags expected");
    const allTags = await api.listTags();
    assert(
      allTags.some((tag) => tag.name === "Smoke"),
      "the new tag should appear in the tag list",
    );
    record("tags", tags.map((tag) => tag.name).join(", "));

    const credits = await api.setEntryCredits(entry.id, [{ role: "Studio", name: "Test Studio" }]);
    assert(credits[0]?.name === "Test Studio", "credit should round-trip");
    record("credits", `${credits.length} credit`);

    await api.linkExternalId(entry.id, "smoke", "1");
    const links = await api.entryExternalIds(entry.id);
    assert(links[0]?.externalId === "1", "provider link should round-trip");
    record("provider link", `smoke/${links[0]?.externalId}`);

    const counts = await api.entryCounts();
    assert(counts.total >= 1, "counts should include the new entry");
    record("counts", `${counts.total} live entries`);
  } catch (cause) {
    steps.push({
      name: "IPC smoke test failed",
      ok: false,
      detail: cause instanceof Error ? cause.message : JSON.stringify(cause),
    });
  } finally {
    if (entryId !== null) {
      try {
        // purge removes the entry, its season, its episodes, tags links and credits.
        await api.purgeEntry(entryId);
        const after = await api.entryCounts();
        record("cleanup", `${after.total} live entries remain`);
      } catch (cause) {
        steps.push({
          name: "cleanup failed",
          ok: false,
          detail: cause instanceof Error ? cause.message : JSON.stringify(cause),
        });
      }
    }
  }

  return steps;
}
