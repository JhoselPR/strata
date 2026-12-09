-- `kind`: 'action' (a normal write), 'undo' or 'redo'. Undo and redo writes set
-- `undo_of` to the group they revert or re-apply, and are never undo targets.
-- `redoable`: 1 while an undone group may still be redone; a fresh user action
-- clears it on every group, so the redo stack survives restarts but not new work.
ALTER TABLE undo_groups ADD COLUMN kind TEXT NOT NULL DEFAULT 'action';
ALTER TABLE undo_groups ADD COLUMN redoable INTEGER NOT NULL DEFAULT 0;
CREATE INDEX undo_groups_undo_of ON undo_groups (undo_of);
