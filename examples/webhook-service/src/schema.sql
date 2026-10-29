CREATE TABLE inbox (
    id INTEGER PRIMARY KEY,
    dedup TEXT NOT NULL UNIQUE,
    provider TEXT NOT NULL,
    installation TEXT NOT NULL,
    accepted_at INTEGER NOT NULL,
    payload TEXT NOT NULL CHECK(length(payload) <= 65536),
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','processed','ignored','blocked','failed'))
);
CREATE INDEX inbox_pending ON inbox(status,id);
CREATE TABLE runs (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    installation TEXT NOT NULL,
    approval_id TEXT NOT NULL,
    phase TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    snapshot TEXT NOT NULL CHECK(length(snapshot) <= 65536),
    blocked INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    UNIQUE(provider,installation,approval_id)
);
CREATE INDEX runnable ON runs(blocked,phase,expires_at);
PRAGMA user_version=1;
