import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AppStatus, Entry } from "./lib/types";

const status: AppStatus = {
  appVersion: "0.0.1",
  dbPath: "/home/example/.local/share/everytracker/everytracker.db",
  schemaVersion: 1,
  supportedSchemaVersion: 1,
  entryCount: 1,
  integrity: "ok",
};

const dune: Entry = {
  id: 1,
  mediaType: "movie",
  category: null,
  title: "Dune",
  sortTitle: "dune",
  originalTitle: null,
  releaseYear: 2021,
  description: null,
  coverPath: null,
  status: "watched",
  rating: 8,
  progress: null,
  progressUnit: null,
  totalUnits: null,
  runtimeMinutes: 155,
  startedOn: null,
  finishedOn: null,
  notes: null,
  createdAt: "2026-11-28T00:00:00Z",
  updatedAt: "2026-11-28T00:00:00Z",
  deletedAt: null,
  grade: "B",
  seasonCount: 0,
  episodeCount: 0,
  episodesWatched: 0,
  progressRatio: null,
};

vi.mock("./lib/ipc", () => ({
  api: {
    appStatus: () => Promise.resolve(status),
    listEntries: () => Promise.resolve([dune]),
    createEntry: vi.fn(),
    getEntry: vi.fn(),
    updateEntry: vi.fn(),
    deleteEntry: vi.fn(),
    restoreEntry: vi.fn(),
  },
}));

const { default: App } = await import("./App");

describe("scaffolding screen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("shows the app name, the database details and the stored entries", async () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "EveryTracker" })).toBeInTheDocument();

    expect(await screen.findByText(status.dbPath)).toBeInTheDocument();
    expect(await screen.findByText("v0.0.1")).toBeInTheDocument();

    // Title is labelled with its release year so remakes stay distinguishable.
    expect(await screen.findByText("Dune (2021)")).toBeInTheDocument();
    expect(screen.getByText("8/10")).toBeInTheDocument();
    expect(screen.getByText("B")).toBeInTheDocument();
  });
});
