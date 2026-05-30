CREATE TABLE sources (
  id TEXT PRIMARY KEY,
  source_type TEXT NOT NULL,
  uri TEXT NOT NULL,
  title TEXT,
  content_hash TEXT,
  imported_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  status TEXT NOT NULL,
  metadata_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE chunks (
  id TEXT PRIMARY KEY,
  source_id TEXT NOT NULL,
  chunk_index INTEGER NOT NULL,
  text TEXT NOT NULL,
  token_count INTEGER,
  locator_json TEXT NOT NULL DEFAULT '{}',
  content_hash TEXT NOT NULL,
  created_at TEXT NOT NULL,
  FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE,
  UNIQUE (source_id, chunk_index)
);

CREATE TABLE memories (
  id TEXT PRIMARY KEY,
  memory_type TEXT NOT NULL,
  canonical_text TEXT NOT NULL,
  confidence REAL NOT NULL DEFAULT 0,
  freshness_score REAL NOT NULL DEFAULT 0,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  metadata_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE memory_sources (
  memory_id TEXT NOT NULL,
  source_id TEXT NOT NULL,
  chunk_id TEXT,
  quote TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (memory_id, source_id, chunk_id),
  FOREIGN KEY (memory_id) REFERENCES memories(id) ON DELETE CASCADE,
  FOREIGN KEY (source_id) REFERENCES sources(id) ON DELETE CASCADE,
  FOREIGN KEY (chunk_id) REFERENCES chunks(id) ON DELETE SET NULL
);

CREATE TABLE memory_versions (
  id TEXT PRIMARY KEY,
  memory_id TEXT NOT NULL,
  version INTEGER NOT NULL,
  canonical_text TEXT NOT NULL,
  change_reason TEXT,
  created_at TEXT NOT NULL,
  created_by TEXT NOT NULL,
  metadata_json TEXT NOT NULL DEFAULT '{}',
  FOREIGN KEY (memory_id) REFERENCES memories(id) ON DELETE CASCADE,
  UNIQUE (memory_id, version)
);

CREATE TABLE conflicts (
  id TEXT PRIMARY KEY,
  conflict_type TEXT NOT NULL,
  status TEXT NOT NULL,
  canonical_memory_id TEXT,
  candidate_memory_ids_json TEXT NOT NULL,
  resolution_note TEXT,
  created_at TEXT NOT NULL,
  resolved_at TEXT,
  FOREIGN KEY (canonical_memory_id) REFERENCES memories(id) ON DELETE SET NULL
);

CREATE TABLE jobs (
  id TEXT PRIMARY KEY,
  job_type TEXT NOT NULL,
  status TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  error_json TEXT,
  attempts INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  started_at TEXT,
  finished_at TEXT
);

CREATE TABLE mcp_call_logs (
  id TEXT PRIMARY KEY,
  tool_name TEXT NOT NULL,
  request_json TEXT NOT NULL,
  response_json TEXT,
  status TEXT NOT NULL,
  error_json TEXT,
  called_at TEXT NOT NULL,
  duration_ms INTEGER
);

CREATE INDEX idx_sources_status ON sources(status);
CREATE INDEX idx_chunks_source_id ON chunks(source_id);
CREATE INDEX idx_memories_type_status ON memories(memory_type, status);
CREATE INDEX idx_memory_sources_source_id ON memory_sources(source_id);
CREATE INDEX idx_conflicts_status ON conflicts(status);
CREATE INDEX idx_jobs_status_type ON jobs(status, job_type);
CREATE INDEX idx_mcp_call_logs_tool_called_at ON mcp_call_logs(tool_name, called_at);
