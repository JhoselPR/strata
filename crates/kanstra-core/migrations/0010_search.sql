-- Stable FTS rowid per indexed entity: reindexing deletes and inserts by rowid
-- instead of scanning the UNINDEXED kind/entity_id columns. INTEGER PRIMARY KEY,
-- so VACUUM (and VACUUM INTO backups) keep the ids.
CREATE TABLE search_rowid (
    id        INTEGER PRIMARY KEY,
    kind      TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    UNIQUE (kind, entity_id)
);

-- Rebuild the whole index through the mapping. A project's body is now its
-- context: description, then each link's title and url, then each fact's key and
-- value, one per line (as `search::search_doc` builds it).
DELETE FROM search_index;

INSERT INTO search_rowid (kind, entity_id) SELECT 'task', id FROM tasks;
INSERT INTO search_rowid (kind, entity_id) SELECT 'project', id FROM projects;
INSERT INTO search_rowid (kind, entity_id) SELECT 'collection', id FROM collections;
INSERT INTO search_rowid (kind, entity_id) SELECT 'note', id FROM notes;

INSERT INTO search_index (rowid, kind, entity_id, title, body)
    SELECT m.id, 'task', t.id, t.title, t.description_md
    FROM tasks t JOIN search_rowid m ON m.kind = 'task' AND m.entity_id = t.id;
INSERT INTO search_index (rowid, kind, entity_id, title, body)
    SELECT m.id, 'project', p.id, p.name,
           p.description_md
           || COALESCE((SELECT group_concat(
                            char(10) || COALESCE(json_extract(l.value, '$.title'), '')
                            || char(10) || COALESCE(json_extract(l.value, '$.url'), ''), '')
                        FROM json_each(p.links) l), '')
           || COALESCE((SELECT group_concat(
                            char(10) || COALESCE(json_extract(f.value, '$.key'), '')
                            || char(10) || COALESCE(json_extract(f.value, '$.value'), ''), '')
                        FROM json_each(p.facts) f), '')
    FROM projects p JOIN search_rowid m ON m.kind = 'project' AND m.entity_id = p.id;
INSERT INTO search_index (rowid, kind, entity_id, title, body)
    SELECT m.id, 'collection', c.id, c.name, ''
    FROM collections c JOIN search_rowid m ON m.kind = 'collection' AND m.entity_id = c.id;
INSERT INTO search_index (rowid, kind, entity_id, title, body)
    SELECT m.id, 'note', n.id, n.title, n.body_md
    FROM notes n JOIN search_rowid m ON m.kind = 'note' AND m.entity_id = n.id;
