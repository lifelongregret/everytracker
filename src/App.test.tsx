import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { appStatus } from "./test/fixtures";

/**
 * Every IPC command, stubbed. `vi.hoisted` keeps the object reachable from the
 * `vi.mock` factory, which vitest hoists above the imports.
 */
const { apiMock } = vi.hoisted(() => {
  const command = () => vi.fn();
  return {
    apiMock: {
      appStatus: command(),
      listEntries: command(),
      getEntry: command(),
      createEntry: command(),
      updateEntry: command(),
      deleteEntry: command(),
      restoreEntry: command(),
      purgeEntry: command(),
      entryCounts: command(),
      listTags: command(),
      entryTags: command(),
      setEntryTags: command(),
      entryCredits: command(),
      setEntryCredits: command(),
      entryExternalIds: command(),
      linkExternalId: command(),
      unlinkExternalId: command(),
      entrySeasons: command(),
      addSeason: command(),
      addEpisodes: command(),
      setSeasonStatus: command(),
      renameSeason: command(),
      removeSeason: command(),
      seasonEpisodes: command(),
      setEpisodeWatched: command(),
      setSeasonWatched: command(),
      renameEpisode: command(),
    },
  };
});

vi.mock("./lib/ipc", () => ({ api: apiMock }));

async function renderApp() {
  const { default: App } = await import("./App");
  return render(<App />);
}

describe("app shell", () => {
  it("opens on the Library with the three tabs and the empty state", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    await renderApp();

    for (const label of ["Tier List", "Library", "Credits"]) {
      expect(screen.getByRole("button", { name: label })).toBeInTheDocument();
    }

    expect(await screen.findByText("Your shelf is empty.")).toBeInTheDocument();
    expect(screen.getByText("0 items")).toBeInTheDocument();
  });

  it("opens the add dialog from the empty state", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /add your first entry/i }));

    expect(screen.getByRole("dialog", { name: "Add entry" })).toBeInTheDocument();
    expect(screen.getByLabelText("Title")).toBeInTheDocument();
  });

  it("surfaces backend validation errors with their code", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.createEntry.mockRejectedValue({
      code: "validation",
      message: "a title is required",
      detail: null,
    });

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /add your first entry/i }));
    await userEvent.type(screen.getByLabelText("Title"), "Piranesi");
    await userEvent.click(screen.getByRole("button", { name: "Create" }));

    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent("a title is required (validation)"),
    );
  });

  it("shows the licence and the provider policy on the credits tab", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Credits" }));

    expect(screen.getAllByText(/GNU General Public License/i).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/no metadata providers are enabled/i).length).toBeGreaterThan(0);
  });

  it("reports the database details in settings", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));

    expect(await screen.findByText(appStatus.dbPath)).toBeInTheDocument();
    expect(screen.getByText("ok")).toBeInTheDocument();
  });
});
