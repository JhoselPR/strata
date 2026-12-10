-- Markdown notes of a space (`scope` is 'general' or a project id).
CREATE TABLE notes (
    id         TEXT PRIMARY KEY,
    scope      TEXT NOT NULL,
    title      TEXT NOT NULL,
    body_md    TEXT NOT NULL DEFAULT '',
    sort       REAL NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX notes_scope ON notes (scope, sort);
