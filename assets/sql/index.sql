CREATE TABLE IF NOT EXISTS source (
    path TEXT PRIMARY KEY,
    content_sha TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS symbol (
    path TEXT NOT NULL REFERENCES source(path) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    first_line INTEGER NOT NULL,
    last_line INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS symbol_by_name ON symbol (name, path, first_line);
CREATE VIRTUAL TABLE IF NOT EXISTS source_fts USING fts5(path UNINDEXED, body);
CREATE TABLE IF NOT EXISTS call_site (
    path TEXT NOT NULL REFERENCES source(path) ON DELETE CASCADE,
    name TEXT NOT NULL,
    source_line INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS call_site_by_name ON call_site (name, path, source_line);
