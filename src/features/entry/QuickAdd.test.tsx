import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { QuickAdd } from "./QuickAdd";
import type { SearchHit } from "../../lib/types";

const apiMock = vi.hoisted(() => ({
  suggestEntries: vi.fn(),
  createEntry: vi.fn(),
  metadataApply: vi.fn(),
  metadataProviders: vi.fn(),
  fetchGameCover: vi.fn(),
}));

vi.mock("../../lib/ipc", () => ({ api: apiMock }));

const HIT: SearchHit = {
  provider: "steam",
  externalId: "1145360",
  title: "Hades",
  year: 2020,
  subtitle: null,
  coverUrl: null,
};

const noop = () => undefined;

function renderQuickAdd(overrides: Partial<Parameters<typeof QuickAdd>[0]> = {}) {
  return render(
    <QuickAdd onClose={noop} onCreated={noop} onNotice={noop} onError={noop} {...overrides} />,
  );
}

describe("QuickAdd", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    apiMock.metadataProviders.mockResolvedValue([
      {
        id: "steam",
        label: "Steam",
        mediaTypes: ["game"],
        requiresKey: false,
        hasKey: false,
        attribution: null,
      },
    ]);
    apiMock.suggestEntries.mockResolvedValue([HIT]);
    apiMock.createEntry.mockResolvedValue({ id: 7, title: "Hades" });
    apiMock.metadataApply.mockResolvedValue({ id: 7, title: "Hades" });
    apiMock.fetchGameCover.mockResolvedValue(true);
  });

  it("puts the type before the title and offers no release year field", async () => {
    renderQuickAdd();

    const type = screen.getByLabelText("Type");
    const title = screen.getByLabelText("Title");

    // The type control comes first in the dialog.
    expect(type.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.queryByLabelText(/release year/i)).not.toBeInTheDocument();
  });

  it("suggests catalogue entries while typing and fills the title from one", async () => {
    const user = userEvent.setup();
    renderQuickAdd();

    await user.type(screen.getByLabelText("Title"), "had");

    const suggestion = await screen.findByRole("option", { name: /Hades/ });
    expect(apiMock.suggestEntries).toHaveBeenCalledWith("game", "had");

    await user.click(suggestion);
    expect(screen.getByLabelText("Title")).toHaveValue("Hades");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("draws the list outside the dialog, so the footer cannot clip it", async () => {
    const user = userEvent.setup();
    renderQuickAdd();

    await user.type(screen.getByLabelText("Title"), "had");
    const list = await screen.findByRole("listbox");

    // A portal at the end of <body> is what keeps it from being cut off by the
    // dialog's scrolling body.
    expect(list.parentElement).toBe(document.body);
    expect(screen.getByRole("dialog")).not.toContainElement(list);
  });

  it("closes the list on Escape without closing the dialog", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    renderQuickAdd({ onClose });

    await user.type(screen.getByLabelText("Title"), "had");
    await screen.findByRole("listbox");

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("creates the entry and fills it from the provider that suggested it", async () => {
    const user = userEvent.setup();
    const onCreated = vi.fn();
    const onNotice = vi.fn();
    renderQuickAdd({ onCreated, onNotice });

    await user.type(screen.getByLabelText("Title"), "hades");
    await user.click(await screen.findByRole("option", { name: /Hades/ }));
    await user.click(screen.getByRole("button", { name: "Create" }));

    await waitFor(() => expect(apiMock.createEntry).toHaveBeenCalled());
    expect(apiMock.createEntry).toHaveBeenCalledWith(
      expect.objectContaining({ mediaType: "game", title: "Hades", releaseYear: 2020 }),
    );
    expect(apiMock.metadataApply).toHaveBeenCalledWith(
      expect.objectContaining({ entryId: 7, provider: "steam", externalId: "1145360" }),
    );
    expect(onCreated).toHaveBeenCalled();
    expect(onNotice).toHaveBeenCalled();
  });

  it("still adds a hand-typed entry when nothing is suggested", async () => {
    apiMock.suggestEntries.mockResolvedValue([]);
    const user = userEvent.setup();
    renderQuickAdd();

    await user.type(screen.getByLabelText("Title"), "My private notes");
    await waitFor(() => expect(screen.queryByRole("listbox")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Create" }));

    expect(apiMock.createEntry).toHaveBeenCalledWith(
      expect.objectContaining({ title: "My private notes" }),
    );
    expect(apiMock.metadataApply).not.toHaveBeenCalled();
    // The hand-typed game still asks for portrait art.
    expect(apiMock.fetchGameCover).toHaveBeenCalledWith(7);
  });

  it("refuses to create an entry without a title", async () => {
    const user = userEvent.setup();
    renderQuickAdd();

    await user.click(screen.getByRole("button", { name: "Create" }));

    expect(apiMock.createEntry).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent("title is required");
  });
});
