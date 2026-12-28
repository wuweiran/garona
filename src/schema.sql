CREATE TABLE groups (
    id TEXT PRIMARY KEY NOT NULL,
    body TEXT NOT NULL CHECK(json_valid(body))
);
CREATE TABLE todos (
    id TEXT PRIMARY KEY NOT NULL,
    body TEXT NOT NULL CHECK(json_valid(body)),
    parent_id TEXT GENERATED ALWAYS AS (json_extract(body, '$.parentId'))
        REFERENCES todos(id) DEFERRABLE INITIALLY DEFERRED,
    group_id TEXT GENERATED ALWAYS AS (json_extract(body, '$.groupId'))
        REFERENCES groups(id) DEFERRABLE INITIALLY DEFERRED
);
CREATE TABLE tags (name TEXT PRIMARY KEY NOT NULL);
PRAGMA user_version = 1;
