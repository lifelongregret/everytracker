import { invoke } from "@tauri-apps/api/core";
import type { AppStatus, Entry, EntryFilter, EntryPatch, NewEntry } from "./types";

/**
 * The single place in the frontend that talks to the Rust backend.
 * No component may call `invoke` directly, and nothing in the frontend may
 * perform network requests.
 */
export const api = {
  appStatus: () => invoke<AppStatus>("app_status"),

  listEntries: (filter: EntryFilter = {}) => invoke<Entry[]>("list_entries", { filter }),

  getEntry: (id: number) => invoke<Entry>("get_entry", { id }),

  createEntry: (input: NewEntry) => invoke<Entry>("create_entry", { input }),

  updateEntry: (id: number, patch: EntryPatch) => invoke<Entry>("update_entry", { id, patch }),

  deleteEntry: (id: number) => invoke<void>("delete_entry", { id }),

  restoreEntry: (id: number) => invoke<void>("restore_entry", { id }),
};

export type Api = typeof api;
