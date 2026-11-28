import { invoke } from "@tauri-apps/api/core";
import type {
  AppStatus,
  BackupInfo,
  Credit,
  CustomField,
  Entry,
  EntryCounts,
  EntryFilter,
  EntryPatch,
  Episode,
  ImportReport,
  ExternalId,
  FieldInput,
  FieldValue,
  FileImportPreview,
  FileImportReport,
  ImporterInfo,
  LibraryImportReport,
  MediaType,
  ProviderDetails,
  ProviderInfo,
  SearchHit,
  SteamSettings,
  NewCredit,
  NewEntry,
  Season,
  SeasonStatus,
  Tag,
  TagCount,
} from "./types";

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

  purgeEntry: (id: number) => invoke<void>("purge_entry", { id }),

  entryCounts: () => invoke<EntryCounts>("entry_counts"),

  // Covers
  setCover: (entryId: number, sourcePath: string) =>
    invoke<Entry>("set_cover", { entryId, sourcePath }),

  clearCover: (entryId: number) => invoke<Entry>("clear_cover", { entryId }),

  /** Cover bytes as data URLs, so the tier-list exporter cannot taint a canvas. */
  coverDataUrls: (entryIds: number[]) =>
    invoke<Record<string, string>>("cover_data_urls", { entryIds }),

  /** Opens a save dialog in Rust and writes the PNG; null when cancelled. */
  exportTierList: (pngBase64: string, suggestedName: string) =>
    invoke<string | null>("export_tier_list", { pngBase64, suggestedName }),

  // Library data
  exportLibrary: (format: "json" | "archive") =>
    invoke<string | null>("export_library", { format }),

  importLibrary: () => invoke<ImportReport | null>("import_library"),

  createBackup: () => invoke<string | null>("create_backup"),

  listBackups: () => invoke<BackupInfo[]>("list_backups"),

  emptyTrash: () => invoke<number>("empty_trash"),

  // Importers for other services
  importerList: () => invoke<ImporterInfo[]>("importer_list"),

  importerPreview: (importer: string, path: string | null = null) =>
    invoke<FileImportPreview | null>("importer_preview", { importer, path }),

  importerCommit: (importer: string, path: string) =>
    invoke<FileImportReport>("importer_commit", { importer, path }),

  // Whole store libraries
  steamSettings: () => invoke<SteamSettings>("steam_settings"),

  /** Opens Steam's OpenID page; resolves the SteamID64. */
  steamSignIn: () => invoke<SteamSettings>("steam_sign_in"),

  /** Games installed on this machine: no key, no network. */
  steamLocalImport: () => invoke<LibraryImportReport>("steam_local_import"),

  /** Fetches portrait cover art for one game from SteamGridDB. */
  fetchGameCover: (entryId: number) => invoke<boolean>("fetch_game_cover", { entryId }),

  setSteamgriddbKey: (key: string) => invoke<void>("set_steamgriddb_key", { key }),
  clearSteamgriddbKey: () => invoke<void>("clear_steamgriddb_key"),
  steamgriddbStatus: () => invoke<boolean>("steamgriddb_status"),

  steamLibraryImport: (key: string | null, steamId: string, fetchCovers: boolean) =>
    invoke<LibraryImportReport>("steam_library_import", { key, steamId, fetchCovers }),

  gogLibraryImport: (path: string | null, fetchCovers: boolean) =>
    invoke<LibraryImportReport | null>("gog_library_import", { path, fetchCovers }),

  // Metadata
  metadataProviders: () => invoke<ProviderInfo[]>("metadata_providers"),

  metadataSearch: (provider: string, query: string, mediaType: MediaType) =>
    invoke<SearchHit[]>("metadata_search", { provider, query, mediaType }),

  /** Suggestions for the add box, merged across every provider for that type. */
  suggestEntries: (mediaType: MediaType, query: string) =>
    invoke<SearchHit[]>("suggest_entries", { mediaType, query }),

  metadataPreview: (
    provider: string,
    externalId: string,
    mediaType: MediaType,
    yearHint: number | null = null,
  ) => invoke<ProviderDetails>("metadata_preview", { provider, externalId, mediaType, yearHint }),

  metadataApply: (options: {
    entryId: number;
    provider: string;
    externalId: string;
    mediaType: MediaType;
    fields: string[];
    addCredits: boolean;
    addSeasons: boolean;
    fetchCover: boolean;
  }) => invoke<Entry>("metadata_apply", { request: options }),

  /** Provider artwork, proxied through Rust as a data URL. */
  metadataThumbnail: (url: string) => invoke<string | null>("metadata_thumbnail", { url }),

  setProviderKey: (provider: string, key: string) =>
    invoke<void>("set_provider_key", { provider, key }),

  clearProviderKey: (provider: string) => invoke<void>("clear_provider_key", { provider }),

  // Custom fields
  listCustomFields: () => invoke<CustomField[]>("list_custom_fields"),

  createCustomField: (input: FieldInput) => invoke<CustomField>("create_custom_field", { input }),

  updateCustomField: (id: number, input: FieldInput) =>
    invoke<CustomField>("update_custom_field", { id, input }),

  deleteCustomField: (id: number) => invoke<void>("delete_custom_field", { id }),

  reorderCustomFields: (ids: number[]) => invoke<void>("reorder_custom_fields", { ids }),

  entryFieldValues: (entryId: number) => invoke<FieldValue[]>("entry_field_values", { entryId }),

  setEntryFieldValues: (entryId: number, values: FieldValue[]) =>
    invoke<FieldValue[]>("set_entry_field_values", { entryId, values }),

  // Tags
  listTags: () => invoke<TagCount[]>("list_tags"),

  entryTags: (entryId: number) => invoke<Tag[]>("entry_tags", { entryId }),

  setEntryTags: (entryId: number, names: string[]) =>
    invoke<Tag[]>("set_entry_tags", { entryId, names }),

  // Credits
  entryCredits: (entryId: number) => invoke<Credit[]>("entry_credits", { entryId }),

  setEntryCredits: (entryId: number, credits: NewCredit[]) =>
    invoke<Credit[]>("set_entry_credits", { entryId, credits }),

  // Provider identities
  entryExternalIds: (entryId: number) => invoke<ExternalId[]>("entry_external_ids", { entryId }),

  linkExternalId: (entryId: number, source: string, externalId: string) =>
    invoke<void>("link_external_id", { entryId, source, externalId }),

  unlinkExternalId: (entryId: number, source: string, externalId: string) =>
    invoke<void>("unlink_external_id", { entryId, source, externalId }),

  // Seasons and episodes
  entrySeasons: (entryId: number) => invoke<Season[]>("entry_seasons", { entryId }),

  addSeason: (entryId: number, number: number, title: string | null, episodeCount: number) =>
    invoke<Season>("add_season", { entryId, number, title, episodeCount }),

  addEpisodes: (seasonId: number, count: number) => invoke<Episode[]>("add_episodes", { seasonId, count }),

  setSeasonStatus: (seasonId: number, status: SeasonStatus) =>
    invoke<Season>("set_season_status", { seasonId, status }),

  renameSeason: (seasonId: number, title: string | null) =>
    invoke<Season>("rename_season", { seasonId, title }),

  removeSeason: (seasonId: number) => invoke<void>("remove_season", { seasonId }),

  seasonEpisodes: (seasonId: number) => invoke<Episode[]>("season_episodes", { seasonId }),

  setEpisodeWatched: (episodeId: number, watched: boolean) =>
    invoke<Episode>("set_episode_watched", { episodeId, watched }),

  setSeasonWatched: (seasonId: number, watched: boolean) =>
    invoke<Season>("set_season_watched", { seasonId, watched }),

  renameEpisode: (episodeId: number, title: string | null) =>
    invoke<Episode>("rename_episode", { episodeId, title }),
};

export type Api = typeof api;
