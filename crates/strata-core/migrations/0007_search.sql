-- Full-text index over tasks, projects, collections (and later notes).
-- Kept in step by the raw write ops in `write.rs`; `kind` is 'task' | 'project' | 'collection' | 'note'.
CREATE VIRTUAL TABLE search_index USING fts5(
    kind UNINDEXED,
    entity_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO search_index (kind, entity_id, title, body)
    SELECT 'task', id, title, description_md FROM tasks;
INSERT INTO search_index (kind, entity_id, title, body)
    SELECT 'project', id, name, description_md FROM projects;
INSERT INTO search_index (kind, entity_id, title, body)
    SELECT 'collection', id, name, '' FROM collections;
