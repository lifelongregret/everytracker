import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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
      coverDataUrls: command(),
      exportTierList: command(),
      setCover: command(),
      clearCover: command(),
      exportLibrary: command(),
      importLibrary: command(),
      createBackup: command(),
      listBackups: command(),
      listCustomFields: command(),
      createCustomField: command(),
      updateCustomField: command(),
      deleteCustomField: command(),
      reorderCustomFields: command(),
      entryFieldValues: command(),
      setEntryFieldValues: command(),
      metadataProviders: command(),
      metadataSearch: command(),
      suggestEntries: command(),
      metadataPreview: command(),
      metadataApply: command(),
      setProviderKey: command(),
      clearProviderKey: command(),
      metadataThumbnail: command(),
      importerList: command(),
      importerPreview: command(),
      importerCommit: command(),
      steamSettings: command(),
      steamSignIn: command(),
      steamWebSignIn: command(),
      steamWebSignOut: command(),
      steamImport: command(),
      fetchGameCover: command(),
      setSteamgriddbKey: command(),
      clearSteamgriddbKey: command(),
      steamgriddbStatus: command(),

      emptyTrash: command(),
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
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.suggestEntries.mockResolvedValue([]);

    await renderApp();

    for (const label of ["TierList", "Library", "Credits"]) {
      expect(screen.getByRole("button", { name: label })).toBeInTheDocument();
    }

    expect(await screen.findByText("Your shelf is empty.")).toBeInTheDocument();
    expect(screen.getByText("0 items")).toBeInTheDocument();
  });

  it("opens the add dialog from the empty state", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.suggestEntries.mockResolvedValue([]);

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
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.suggestEntries.mockResolvedValue([]);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Credits" }));

    expect(screen.getAllByText(/no metadata providers are enabled/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/source code/i)).toBeInTheDocument();
  });

  it("reports the database details and the data controls in settings", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([
      { fileName: "everytracker-20261128-120000.db", path: "/tmp/a.db", size: 4096 },
    ]);
    apiMock.listCustomFields.mockResolvedValue([]);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));

    expect(await screen.findByText(appStatus.dbPath)).toBeInTheDocument();
    expect(screen.getByText("ok")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /export archive/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^import…/i })).toBeInTheDocument();
    expect(await screen.findByText(/1 kept/)).toBeInTheDocument();
  });

  it("signs in through Steam instead of asking for an id", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.steamWebSignIn.mockResolvedValue({ steamId: "76561198000000000", persona: "gaben", hasSession: true, hasKey: false });

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await userEvent.click(await screen.findByRole("button", { name: "Sign in with Steam" }));

    expect(apiMock.steamWebSignIn).toHaveBeenCalled();
    expect(await screen.findByText(/signed in as gaben/)).toBeInTheDocument();
    // No SteamID field to fill in any more.
    expect(screen.queryByLabelText("SteamID64")).not.toBeInTheDocument();
  });

  it("scales the interface from the text size slider", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));

    const slider = screen.getByLabelText("Text size") as HTMLInputElement;
    expect(slider.type).toBe("range");
    // Four steps: 12, 18, 24, 32.
    expect(slider.min).toBe("0");
    expect(slider.max).toBe("3");

    fireEvent.change(slider, { target: { value: "2" } });
    expect(document.documentElement.style.fontSize).toBe("24px");

    fireEvent.change(slider, { target: { value: "3" } });
    expect(document.documentElement.style.fontSize).toBe("32px");
  });

  it("says a key is needed, in yellow, for the providers that need one", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.metadataProviders.mockResolvedValue([
      {
        id: "tmdb",
        label: "TMDB",
        mediaTypes: ["movie", "show"],
        requiresKey: true,
        hasKey: false,
        attribution: null,
      },
      {
        id: "openlibrary",
        label: "Open Library",
        mediaTypes: ["book"],
        requiresKey: false,
        hasKey: false,
        attribution: null,
      },
    ]);
    apiMock.steamgriddbStatus.mockResolvedValue(false);

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));

    const needed = await screen.findAllByText("key needed");
    // SteamGridDB and TMDB both read "key needed".
    expect(needed.length).toBe(2);
    for (const label of needed) {
      expect(label).toHaveClass("text-warn");
    }
    // A keyless provider is not listed at all.
    expect(screen.queryByText("Open Library")).not.toBeInTheDocument();
  });

  it("signs out of Steam so another account can be used", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({
      steamId: "76561198000000000",
      persona: "gaben",
      hasSession: true,
      hasKey: false,
    });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.steamWebSignOut.mockResolvedValue({
      steamId: null,
      persona: null,
      hasSession: false,
      hasKey: false,
    });

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByText(/signed in as gaben/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Sign out" }));

    expect(apiMock.steamWebSignOut).toHaveBeenCalled();
    expect(await screen.findByText("not signed in")).toBeInTheDocument();
    // The account is gone, so the sign-out button is too.
    expect(screen.queryByRole("button", { name: "Sign out" })).not.toBeInTheDocument();
  });

  it("imports a Steam library, falling back to local games without a key", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.steamImport.mockResolvedValue({
      source: "Steam (installed)",
      added: 37,
      skipped: 3,
      failed: 0,
      covers: 0,
      errors: [],
    });

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await userEvent.click(await screen.findByRole("button", { name: "Import library" }));

    expect(apiMock.steamImport).toHaveBeenCalledWith(null);
    expect(
      await screen.findByText(/Steam \(installed\): 37 added · 3 already here · 0 failed/),
    ).toBeInTheDocument();
  });

  it("reports what an import did", async () => {
    apiMock.appStatus.mockResolvedValue(appStatus);
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);
    apiMock.listBackups.mockResolvedValue([]);
    apiMock.listCustomFields.mockResolvedValue([]);
    apiMock.metadataProviders.mockResolvedValue([]);
    apiMock.importerList.mockResolvedValue([]);
    apiMock.steamSettings.mockResolvedValue({ steamId: null, persona: null, hasSession: false, hasKey: false });
    apiMock.steamgriddbStatus.mockResolvedValue(false);
    apiMock.suggestEntries.mockResolvedValue([]);
    apiMock.importLibrary.mockResolvedValue({
      source: "library.backlog",
      added: 4,
      skipped: 2,
      failed: 1,
      covers: 3,
      errors: ["Broken (1999): invalid status"],
    });

    await renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await userEvent.click(await screen.findByRole("button", { name: /^import…/i }));

    expect(
      await screen.findByText(/library.backlog: 4 added · 2 skipped · 1 failed · 3 covers/),
    ).toBeInTheDocument();
    expect(screen.getByText("Broken (1999): invalid status")).toBeInTheDocument();
  });
});
