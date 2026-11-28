import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LibraryView } from "./LibraryView";
import { makeEntry } from "../../test/fixtures";

const { apiMock } = vi.hoisted(() => ({
  apiMock: {
    listEntries: vi.fn(),
    listTags: vi.fn(),
  },
}));

vi.mock("../../lib/ipc", () => ({ api: apiMock }));

function renderLibrary() {
  return render(
    <LibraryView
      version={0}
      coversDir={null}
      onOpenEntry={() => undefined}
      onCreate={() => undefined}
      onError={() => undefined}
    />,
  );
}

describe("LibraryView", () => {
  it("renders a grid card with the score top-left, grade top-right and title below", async () => {
    apiMock.listEntries.mockResolvedValue([
      makeEntry({ id: 1, title: "Dune", releaseYear: 2021, rating: 8, grade: "B" }),
      makeEntry({ id: 2, title: "Piranesi", releaseYear: null, rating: 10, grade: "S" }),
    ]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();

    expect(await screen.findByText("Dune (2021)")).toBeInTheDocument();
    // A ten renders as a bare star, never "10/10".
    expect(screen.getByText("★")).toBeInTheDocument();
    expect(screen.queryByText("10/10")).not.toBeInTheDocument();
    expect(screen.getByText("8/10")).toBeInTheDocument();
    // Both badges also sit inside a positioned wrapper, so query all matches.
    expect(screen.getAllByText("B").length).toBeGreaterThan(0);
    expect(screen.getAllByText("S").length).toBeGreaterThan(0);
  });

  it("summarises what is on screen", async () => {
    apiMock.listEntries.mockResolvedValue([
      makeEntry({ id: 1, status: "watched", grade: "S" }),
      makeEntry({ id: 2, status: "dropped", grade: "F" }),
      makeEntry({ id: 3, status: "not_watched", grade: null }),
    ]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();

    expect(await screen.findByText("3 items")).toBeInTheDocument();
    expect(screen.getByText("1 finished")).toBeInTheDocument();
    expect(screen.getByText("1 dropped")).toBeInTheDocument();
    expect(screen.getByText("1 unfinished")).toBeInTheDocument();
    expect(screen.getByText(/unrated 1/)).toBeInTheDocument();
  });

  it("asks the backend for the selected media type", async () => {
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();
    await screen.findByText("Your shelf is empty.");

    await userEvent.selectOptions(screen.getByLabelText("Media type"), "book");

    await waitFor(() =>
      expect(apiMock.listEntries).toHaveBeenLastCalledWith(
        expect.objectContaining({ mediaType: "book" }),
      ),
    );
  });

  it("shows the category filter only for shows", async () => {
    apiMock.listEntries.mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();
    await screen.findByText("Your shelf is empty.");
    expect(screen.queryByLabelText("Show category")).not.toBeInTheDocument();

    await userEvent.selectOptions(screen.getByLabelText("Media type"), "show");
    expect(await screen.findByLabelText("Show category")).toBeInTheDocument();
  });

  it("switches to the list view with the agreed columns", async () => {
    apiMock.listEntries.mockResolvedValue([makeEntry({ id: 1, title: "Arrival" })]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();
    await screen.findByText("Arrival (2021)");

    await userEvent.click(screen.getByRole("button", { name: "List view" }));

    for (const column of ["Name", "Type", "Added", "Completed", "Score"]) {
      expect(screen.getByRole("columnheader", { name: new RegExp(column, "i") })).toBeInTheDocument();
    }
    // Dates render as `12 Mar 2026`, never raw ISO.
    expect(screen.getByText("12 Mar 2026")).toBeInTheDocument();
  });

  it("clears filters from the empty state", async () => {
    apiMock.listEntries.mockResolvedValueOnce([makeEntry({ id: 1 })]).mockResolvedValue([]);
    apiMock.listTags.mockResolvedValue([]);

    renderLibrary();
    await screen.findByText("Dune (2021)");

    await userEvent.selectOptions(screen.getByLabelText("Media type"), "book");
    expect(await screen.findByText("Nothing matches those filters.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(await screen.findByText("Your shelf is empty.")).toBeInTheDocument();
  });
});
