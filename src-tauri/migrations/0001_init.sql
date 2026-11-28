-- EveryTracker schema, migration 0001.
--
-- Conventions:
--   * dates that describe the world  (started_on, finished_on, air_date) are LOCAL dates 'YYYY-MM-DD'
--   * timestamps that describe the row (created_at, updated_at, deleted_at) are UTC RFC 3339
--   * rating is an integer 1..=10, NULL means unrated; the grade is derived in v_entries
--   * status is validated per media_type here and again in Rust

CREATE TABLE entries (
    id              INTEGER PRIMARY KEY,
    media_type      TEXT    NOT NULL CHECK (media_type IN ('game', 'book', 'movie', 'show')),
    category        TEXT             CHECK (category IS NULL OR category IN ('anime', 'tv')),
    title           TEXT    NOT NULL CHECK (length(trim(title)) > 0),
    sort_title      TEXT    NOT NULL,
    original_title  TEXT,
    release_year    INTEGER          CHECK (release_year IS NULL OR release_year BETWEEN 1000 AND 2999),
    description     TEXT,
    cover_path      TEXT,
    status          TEXT    NOT NULL,
    rating          INTEGER          CHECK (rating IS NULL OR rating BETWEEN 1 AND 10),
    progress        REAL             CHECK (progress IS NULL OR progress >= 0),
    progress_unit   TEXT             CHECK (progress_unit IS NULL OR progress_unit IN ('pages', 'episodes', 'hours')),
    total_units     REAL             CHECK (total_units IS NULL OR total_units >= 0),
    runtime_minutes INTEGER          CHECK (runtime_minutes IS NULL OR runtime_minutes >= 0),
    started_on      TEXT,
    finished_on     TEXT,
    notes           TEXT,
    deleted_at      TEXT,
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL,

    -- only shows carry an anime/tv category
    CHECK (category IS NULL OR media_type = 'show'),

    -- per-type status allowlist
    CHECK (
        (media_type = 'game'  AND status IN ('not_played', 'played', 'finished', 'dropped')) OR
        (media_type = 'book'  AND status IN ('not_read', 'read', 'finished', 'dropped')) OR
        (media_type = 'movie' AND status IN ('not_watched', 'watched', 'dropped')) OR
        (media_type = 'show'  AND status IN ('not_watched', 'watched', 'dropped'))
    )
);

CREATE INDEX idx_entries_media_type ON entries (media_type);
CREATE INDEX idx_entries_status ON entries (status);
CREATE INDEX idx_entries_sort_title ON entries (sort_title);
CREATE INDEX idx_entries_release_year ON entries (release_year);
CREATE INDEX idx_entries_rating ON entries (rating);
CREATE INDEX idx_entries_finished_on ON entries (finished_on);
CREATE INDEX idx_entries_deleted_at ON entries (deleted_at);

CREATE TABLE seasons (
    id       INTEGER PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    number   INTEGER NOT NULL CHECK (number > 0),
    title    TEXT,
    status   TEXT    NOT NULL CHECK (status IN ('not_watched', 'watched', 'dropped')),
    UNIQUE (entry_id, number)
);

CREATE INDEX idx_seasons_entry ON seasons (entry_id);

CREATE TABLE episodes (
    id        INTEGER PRIMARY KEY,
    season_id INTEGER NOT NULL REFERENCES seasons (id) ON DELETE CASCADE,
    number    INTEGER NOT NULL CHECK (number > 0),
    title     TEXT,
    air_date  TEXT,
    watched   INTEGER NOT NULL DEFAULT 0 CHECK (watched IN (0, 1)),
    UNIQUE (season_id, number)
);

CREATE INDEX idx_episodes_season ON episodes (season_id);

CREATE TABLE tags (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL CHECK (length(trim(name)) > 0),
    created_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_tags_name_unique ON tags (name COLLATE NOCASE);

CREATE TABLE entry_tags (
    entry_id INTEGER NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    tag_id   INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (entry_id, tag_id)
);

CREATE INDEX idx_entry_tags_tag ON entry_tags (tag_id);

CREATE TABLE entry_credits (
    id       INTEGER PRIMARY KEY,
    entry_id INTEGER NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    role     TEXT    NOT NULL,
    name     TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    position INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX idx_entry_credits_entry ON entry_credits (entry_id);

-- Provider identity. One row per (entry, source, external id); the unique index on
-- (source, external_id) is what makes import deduplication possible.
CREATE TABLE external_ids (
    entry_id    INTEGER NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    source      TEXT    NOT NULL,
    external_id TEXT    NOT NULL,
    PRIMARY KEY (entry_id, source, external_id)
);

CREATE UNIQUE INDEX idx_external_ids_unique ON external_ids (source, external_id);

CREATE TABLE metadata_cache (
    source      TEXT NOT NULL,
    external_id TEXT NOT NULL,
    payload     TEXT NOT NULL,
    fetched_at  TEXT NOT NULL,
    expires_at  TEXT,
    PRIMARY KEY (source, external_id)
);

-- User defined fields. Values live in typed shadow columns so filtering and
-- sorting stay indexable instead of parsing strings in application code.
CREATE TABLE custom_fields (
    id           INTEGER PRIMARY KEY,
    key          TEXT    NOT NULL UNIQUE CHECK (length(trim(key)) > 0),
    label        TEXT    NOT NULL CHECK (length(trim(label)) > 0),
    kind         TEXT    NOT NULL CHECK (kind IN ('text', 'number', 'date', 'boolean', 'select', 'url')),
    applies_to   TEXT    NOT NULL DEFAULT '*',
    unit         TEXT,
    options_json TEXT,
    position     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE entry_custom_values (
    entry_id   INTEGER NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    field_id   INTEGER NOT NULL REFERENCES custom_fields (id) ON DELETE CASCADE,
    value_text TEXT,
    value_num  REAL,
    value_date TEXT,
    value_bool INTEGER CHECK (value_bool IS NULL OR value_bool IN (0, 1)),
    PRIMARY KEY (entry_id, field_id)
);

CREATE INDEX idx_entry_custom_values_num ON entry_custom_values (field_id, value_num);
CREATE INDEX idx_entry_custom_values_date ON entry_custom_values (field_id, value_date);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- The single source of truth for the score -> grade mapping and for derived
-- per-entry aggregates. Filters, sorting and the tier list all read this view,
-- so they cannot disagree with each other.
CREATE VIEW v_entries AS
SELECT
    e.id,
    e.media_type,
    e.category,
    e.title,
    e.sort_title,
    e.original_title,
    e.release_year,
    e.description,
    e.cover_path,
    e.status,
    e.rating,
    e.progress,
    e.progress_unit,
    e.total_units,
    e.runtime_minutes,
    e.started_on,
    e.finished_on,
    e.notes,
    e.created_at,
    e.updated_at,
    e.deleted_at,
    CASE
        WHEN e.rating IS NULL THEN NULL
        WHEN e.rating = 10 THEN 'S'
        WHEN e.rating = 9 THEN 'A'
        WHEN e.rating IN (8, 7) THEN 'B'
        WHEN e.rating IN (6, 5, 4) THEN 'C'
        ELSE 'F'
    END AS grade,
    (SELECT COUNT(*) FROM seasons s WHERE s.entry_id = e.id) AS season_count,
    (
        SELECT COUNT(*)
        FROM episodes ep
        JOIN seasons s ON ep.season_id = s.id
        WHERE s.entry_id = e.id
    ) AS episode_count,
    (
        SELECT COUNT(*)
        FROM episodes ep
        JOIN seasons s ON ep.season_id = s.id
        WHERE s.entry_id = e.id AND ep.watched = 1
    ) AS episodes_watched,
    CASE
        WHEN e.total_units IS NOT NULL AND e.total_units > 0 AND e.progress IS NOT NULL
            THEN MIN(1.0, e.progress / e.total_units)
        ELSE NULL
    END AS progress_ratio
FROM entries e;
