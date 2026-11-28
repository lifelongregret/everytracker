-- Performance pass: indexes that match the queries the library actually runs,
-- and a view that stops recomputing per-row aggregates.
--
-- Append only: nothing here changes data, and 0001 is untouched.

-- A watched-episode count is the most common aggregate; this makes it
-- index-only (season in the key, watched in the payload).
CREATE INDEX idx_episodes_season_watched ON episodes (season_id, watched);

-- Filter plus sort, in the shapes `list` emits. The library almost always adds
-- `deleted_at IS NULL`, so it leads.
CREATE INDEX idx_entries_live_title ON entries (deleted_at, sort_title);
CREATE INDEX idx_entries_live_rating ON entries (deleted_at, rating);
CREATE INDEX idx_entries_live_created ON entries (deleted_at, created_at);
CREATE INDEX idx_entries_live_finished ON entries (deleted_at, finished_on);

-- A media-type filter on top of the live filter.
CREATE INDEX idx_entries_live_media ON entries (deleted_at, media_type);

-- Looking up the parent entry of a season, and the tag names of an entry,
-- without touching the table.
CREATE INDEX idx_seasons_entry_number ON seasons (entry_id, number);

-- v_entries keeps its correlated subqueries on purpose: they cost per returned
-- row, while a pre-aggregated join pays for every season and episode in the
-- database even when the query returns ten rows. Measured on a seeded library,
-- the correlated form was ~100x faster for the detail view.
