CREATE TABLE people (
    id    TEXT PRIMARY KEY,
    name  TEXT NOT NULL,
    color TEXT NOT NULL
);

-- `scope` is 'general' or a project id (no foreign key: General is not a row).
CREATE TABLE tasks (
    id           TEXT PRIMARY KEY,
    scope        TEXT NOT NULL,
    number       INTEGER NOT NULL,
    title        TEXT NOT NULL,
    description_md TEXT NOT NULL DEFAULT '',
    phase_id     TEXT NOT NULL REFERENCES phases (id),
    sort         REAL NOT NULL,
    priority     INTEGER NOT NULL DEFAULT 0,
    label_ids    TEXT NOT NULL DEFAULT '[]',
    assignee_id  TEXT REFERENCES people (id),
    start_date   TEXT,
    due_date     TEXT,
    pinned       BOOLEAN NOT NULL DEFAULT 0,
    archived_at  TEXT,
    reminder     TEXT NOT NULL DEFAULT '"Default"',
    snoozed_until TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);
CREATE UNIQUE INDEX tasks_scope_number ON tasks (scope, number);
CREATE INDEX tasks_phase_id ON tasks (phase_id, sort);

CREATE TABLE labels (
    id    TEXT PRIMARY KEY,
    scope TEXT NOT NULL,
    name  TEXT NOT NULL,
    color TEXT NOT NULL
);
CREATE INDEX labels_scope ON labels (scope);

