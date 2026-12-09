CREATE TABLE projects (
    id             TEXT PRIMARY KEY,
    collection_id  TEXT NOT NULL REFERENCES collections (id),
    name           TEXT NOT NULL,
    key            TEXT NOT NULL,
    symbol         TEXT NOT NULL,
    sort           REAL NOT NULL,
    pinned         BOOLEAN NOT NULL DEFAULT 0,
    archived_at    TEXT,
    description_md TEXT NOT NULL DEFAULT '',
    links          TEXT NOT NULL DEFAULT '[]',
    facts          TEXT NOT NULL DEFAULT '[]',
    theme          TEXT NOT NULL DEFAULT 'null',
    next_number    INTEGER NOT NULL DEFAULT 1,
    created_at     TEXT NOT NULL
);
-- Keys are stored uppercase; the index also guards against case variants.
CREATE UNIQUE INDEX projects_key ON projects (key COLLATE NOCASE);
CREATE INDEX projects_collection_id ON projects (collection_id);

-- `scope` is 'general' or a project id (no foreign key: General is not a row).
CREATE TABLE phases (
    id     TEXT PRIMARY KEY,
    scope  TEXT NOT NULL,
    name   TEXT NOT NULL,
    color  TEXT NOT NULL,
    sort   REAL NOT NULL,
    done   BOOLEAN NOT NULL DEFAULT 0,
    hidden BOOLEAN NOT NULL DEFAULT 0,
    rules  TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX phases_scope ON phases (scope, sort);
