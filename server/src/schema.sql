PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS users (
 id TEXT PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
 name TEXT NOT NULL, role TEXT NOT NULL CHECK(role IN ('admin','analyst','technical','supervisor')),
 password_hash TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
);
CREATE TABLE IF NOT EXISTS sessions (
 token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id), expires_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS checklists (
 kind TEXT PRIMARY KEY CHECK(kind IN ('alta','renovacion','baja')),
 version INTEGER NOT NULL, items TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS requests (
 id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE, beneficiary TEXT NOT NULL, requester TEXT NOT NULL,
 department TEXT NOT NULL, kind TEXT NOT NULL, channel TEXT NOT NULL, received_at TEXT NOT NULL,
 document_ref TEXT NOT NULL, status TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1,
 assigned_to TEXT REFERENCES users(id), ticket_ref TEXT, review_version INTEGER,
 pending_reason TEXT, next_action TEXT, next_at TEXT, next_owner TEXT,
 final_result TEXT, evidence_ref TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS requests_status ON requests(status, received_at);
CREATE INDEX IF NOT EXISTS requests_assigned ON requests(assigned_to);
CREATE TABLE IF NOT EXISTS events (
 sequence INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
 request_id TEXT NOT NULL REFERENCES requests(id), actor_id TEXT NOT NULL REFERENCES users(id),
 actor_name TEXT NOT NULL, actor_role TEXT NOT NULL, action TEXT NOT NULL,
 previous_status TEXT, new_status TEXT NOT NULL, note TEXT NOT NULL,
 details TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS events_request ON events(request_id, sequence);
CREATE TRIGGER IF NOT EXISTS events_no_update BEFORE UPDATE ON events BEGIN SELECT RAISE(ABORT,'Historial de solo anexado'); END;
CREATE TRIGGER IF NOT EXISTS events_no_delete BEFORE DELETE ON events BEGIN SELECT RAISE(ABORT,'Historial de solo anexado'); END;
CREATE TABLE IF NOT EXISTS audit (
 sequence INTEGER PRIMARY KEY AUTOINCREMENT, actor_id TEXT, actor_name TEXT NOT NULL,
 action TEXT NOT NULL, target TEXT NOT NULL, details TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT,'Auditoria de solo anexado'); END;
CREATE TRIGGER IF NOT EXISTS audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT,'Auditoria de solo anexado'); END;
PRAGMA user_version = 1;
