import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EntryEditor } from "./EntryEditor";
import { makeEntry } from "../../test/fixtures";

const { apiMock } = vi.hoisted(() => {
  const command = () => vi.fn();
  return {
    apiMock: {
      getEntry: command(),
      entryTags: command(),
      entryCredits: command(),
      listCustomFields: command(),
      entryFieldValues: command(),
      updateEntry: command(),
      setEntryTags: command(),
      setEntryCredits: command(),
      setEntryFieldValues: command(),
      deleteEntry: command(),
      setCover: command(),
      clearCover: command(),
      entrySeasons: command(),
      seasonEpisodes: command(),
    },
  };
});

vi.mock("../../lib/ipc", () => ({ api: apiMock }));

const lentTo = {
  id: 1,
  key: "lent_to",
  label: "Lent to",
  kind: "text" as const,
  appliesTo: "book",
  unit: null,
  options: [] as string[],
  position: 0,
};

const condition = {
  id: 2,
  key: "condition",
  label: "Condition",
  kind: "select" as const,
  appliesTo: "*",
  unit: null,
  options: ["Fine", "Worn"],
  position: 1,
};

function prime(overrides: { mediaType?: "book" | "movie" } = {}) {
  const entry = makeEntry({
    id: 7,
    title: "Piranesi",
    mediaType: overrides.mediaType ?? "book",
    status: overrides.mediaType === "movie" ? "watched" : "read",
  });
  apiMock.getEntry.mockResolvedValue(entry);
  apiMock.entryTags.mockResolvedValue([]);
  apiMock.entryCredits.mockResolvedValue([]);
  apiMock.listCustomFields.mockResolvedValue([lentTo, condition]);
  apiMock.entryFieldValues.mockResolvedValue([{ key: "condition", value: "Fine" }]);
  apiMock.updateEntry.mockResolvedValue(entry);
  apiMock.setEntryTags.mockResolvedValue([]);
  apiMock.setEntryCredits.mockResolvedValue([]);
  apiMock.setEntryFieldValues.mockResolvedValue([]);
  return entry;
}

function renderEditor() {
  return render(
    <EntryEditor
      entryId={7}
      coversDir={null}
      onClose={() => undefined}
      onSaved={() => undefined}
      onError={() => undefined}
    />,
  );
}

describe("EntryEditor custom fields", () => {
  it("shows only the fields that apply to this media type", async () => {
    prime({ mediaType: "book" });
    renderEditor();

    expect(await screen.findByLabelText("Lent to")).toBeInTheDocument();
    expect(screen.getByLabelText("Condition")).toBeInTheDocument();
  });

  it("hides a field scoped to another media type", async () => {
    prime({ mediaType: "movie" });
    renderEditor();

    expect(await screen.findByLabelText("Condition")).toBeInTheDocument();
    expect(screen.queryByLabelText("Lent to")).not.toBeInTheDocument();
  });

  it("saves the values with the rest of the entry", async () => {
    prime({ mediaType: "book" });
    renderEditor();

    const input = await screen.findByLabelText("Lent to");
    await userEvent.type(input, "Ana");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(apiMock.setEntryFieldValues).toHaveBeenCalledWith(7, [
        { key: "lent_to", value: "Ana" },
        { key: "condition", value: "Fine" },
      ]),
    );
  });
});
