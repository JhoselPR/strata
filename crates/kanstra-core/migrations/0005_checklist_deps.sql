CREATE TABLE checklist_items (
    id      TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks (id),
    text    TEXT NOT NULL,
    done    BOOLEAN NOT NULL DEFAULT 0,
    sort    REAL NOT NULL
);
CREATE INDEX checklist_items_task ON checklist_items (task_id, sort);

-- `kind` is 'person', 'external' or 'task'. Whether a task dependency is
-- resolved is computed from the target's phase, never stored.
CREATE TABLE dependencies (
    id              TEXT PRIMARY KEY,
    task_id         TEXT NOT NULL REFERENCES tasks (id),
    kind            TEXT NOT NULL,
    person_id       TEXT REFERENCES people (id),
    note            TEXT NOT NULL DEFAULT '',
    text            TEXT,
    target_task_id  TEXT REFERENCES tasks (id),
    resolved_manual BOOLEAN NOT NULL DEFAULT 0,
    sort            REAL NOT NULL
);
CREATE INDEX dependencies_task ON dependencies (task_id, sort);
CREATE INDEX dependencies_target ON dependencies (target_task_id);
