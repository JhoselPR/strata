-- One row per Store::write that changed something. `seq` orders groups across processes.
CREATE TABLE undo_groups (
    group_id TEXT PRIMARY KEY,
    seq      INTEGER NOT NULL UNIQUE,
    origin   TEXT NOT NULL,
    at       TEXT NOT NULL,
    label    TEXT NOT NULL,
    undone   INTEGER NOT NULL DEFAULT 0,
    undo_of  TEXT NULL
);

-- `old`/`new` hold JSON text; SQL NULL means "no row" (insert's old, delete's new).
CREATE TABLE events (
    id         TEXT PRIMARY KEY,
    group_id   TEXT NOT NULL REFERENCES undo_groups (group_id),
    at         TEXT NOT NULL,
    origin     TEXT NOT NULL,
    table_name TEXT NOT NULL,
    entity_id  TEXT NOT NULL,
    field      TEXT NOT NULL,
    old        TEXT,
    new        TEXT
);
CREATE INDEX events_entity_id ON events (entity_id);
CREATE INDEX events_group_id ON events (group_id);

CREATE TABLE collections (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    symbol     TEXT NOT NULL,
    color      TEXT NOT NULL,
    sort       REAL NOT NULL,
    created_at TEXT NOT NULL
);
