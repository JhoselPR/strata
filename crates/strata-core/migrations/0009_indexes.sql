-- Partial indexes for the undo bookkeeping that runs on every write, so it never
-- scans the whole (ever-growing) undo_groups table. Each WHERE matches its query
-- literally (SQLite only uses a partial index whose WHERE the query implies).
-- Undo target: the user's newest not-undone action.
CREATE INDEX undo_groups_undo_target ON undo_groups (seq)
    WHERE origin = 'user' AND kind = 'action' AND undone = 0;
-- Redo target and the redo reset (`SET redoable = 0 WHERE redoable = 1`).
CREATE INDEX undo_groups_redoable ON undo_groups (seq) WHERE redoable = 1;
