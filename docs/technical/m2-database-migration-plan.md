# M2 Database and Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 建立 Bowerbird vault 内的本地 SQLite 数据模型、schema migration runner 和统一数据库访问入口。

**Architecture:** M2 只负责本地数据库基础设施，不实现导入、抽取、检索和 MCP 业务逻辑。Rust 侧通过 `src-tauri/src/db` 暴露数据库入口，migration SQL 放在 `src-tauri/migrations`，vault 生命周期在创建或打开有效 vault 后自动初始化数据库。

**Tech Stack:** Tauri 2, Rust, SQLite, `rusqlite`, Bun, existing Rust unit tests.

---

## 1. 范围边界

### M2 包含

- 创建并维护 vault 内的 `bowerbird.sqlite`。
- 提供 migration runner。
- 创建核心表：
  - `sources`
  - `chunks`
  - `memories`
  - `memory_sources`
  - `memory_versions`
  - `conflicts`
  - `jobs`
  - `mcp_call_logs`
- 维护 schema version。
- 在创建 vault 或打开已有 vault 时自动执行 migration。
- 自动测试覆盖空库迁移、重复迁移、失败回滚。

### M2 不包含

- 真实 source 导入。
- chunking pipeline。
- memory 抽取。
- conflict resolver UI。
- job runner 执行器。
- MCP server。
- 向量索引和全文检索实现。

这些能力从 M3 之后继续接入，M2 只保证数据库底座可信。

## 2. 文件边界

| 文件 | 动作 | 职责 |
| --- | --- | --- |
| `src-tauri/Cargo.toml` | 修改 | 添加 SQLite 依赖 |
| `src-tauri/src/lib.rs` | 修改 | 暴露 `db` 模块 |
| `src-tauri/src/errors.rs` | 修改 | 增加数据库打开和 migration 失败错误码 |
| `src-tauri/src/db/mod.rs` | 新建 | 数据库入口、连接创建、schema version 查询、vault DB 初始化 |
| `src-tauri/src/db/migrations.rs` | 新建 | migration 定义、runner、事务回滚、migration 元数据 |
| `src-tauri/migrations/0001_initial.sql` | 新建 | 初始 schema |
| `src-tauri/src/commands.rs` | 修改 | 在 create/open/current boot path 中初始化 DB |
| `src-tauri/src/db/mod.rs` tests | 新增 | 空库迁移、重复迁移、schema version 查询 |
| `src-tauri/src/db/migrations.rs` tests | 新增 | 损坏 migration 回滚 |
| `docs/technical/task-0-9-test-acceptance.md` | 修改 | 增加 M2 手动验收脚本 |

## 3. 数据库约定

### 3.1 SQLite 文件路径

输入是 vault 根目录路径。数据库路径固定为：

```text
<vault>/bowerbird.sqlite
```

M0 已创建空 `bowerbird.sqlite` 文件，M2 的 migration runner 负责把它迁移成可用数据库。

### 3.2 Schema version

使用 SQLite `PRAGMA user_version` 保存当前 schema version。

同时创建 `schema_migrations` 表记录 migration 历史：

```sql
CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  checksum TEXT NOT NULL,
  applied_at TEXT NOT NULL
);
```

验收查询：

```sql
PRAGMA user_version;
SELECT version, name, checksum, applied_at FROM schema_migrations ORDER BY version;
```

### 3.3 Migration 原子性

每个 migration 必须在事务中执行：

1. `BEGIN IMMEDIATE`
2. 执行 SQL
3. 写入 `schema_migrations`
4. 更新 `PRAGMA user_version`
5. `COMMIT`

任何一步失败都必须 `ROLLBACK`，应用不能继续写入半迁移数据库。

## 4. 初始 Schema

`0001_initial.sql` 负责创建 M2 核心表。字段以 MVP 可扩展为准，先保证引用、版本、任务、冲突和 MCP 日志有稳定落点。

### 4.1 `sources`

```sql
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
```

### 4.2 `chunks`

```sql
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
```

### 4.3 `memories`

```sql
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
```

### 4.4 `memory_sources`

```sql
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
```

### 4.5 `memory_versions`

```sql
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
```

### 4.6 `conflicts`

```sql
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
```

### 4.7 `jobs`

```sql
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
```

### 4.8 `mcp_call_logs`

```sql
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
```

### 4.9 索引

```sql
CREATE INDEX idx_sources_status ON sources(status);
CREATE INDEX idx_chunks_source_id ON chunks(source_id);
CREATE INDEX idx_memories_type_status ON memories(memory_type, status);
CREATE INDEX idx_memory_sources_source_id ON memory_sources(source_id);
CREATE INDEX idx_conflicts_status ON conflicts(status);
CREATE INDEX idx_jobs_status_type ON jobs(status, job_type);
CREATE INDEX idx_mcp_call_logs_tool_called_at ON mcp_call_logs(tool_name, called_at);
```

## 5. 任务拆分

### Task M2.1：添加 SQLite 依赖和 db 模块骨架

**交付：**

- `rusqlite` 依赖可编译。
- `db` 模块存在。
- 数据库路径函数可测试。

**文件：**

- 修改：`src-tauri/Cargo.toml`
- 修改：`src-tauri/src/lib.rs`
- 新建：`src-tauri/src/db/mod.rs`

**步骤：**

- [ ] 在 `src-tauri/Cargo.toml` 添加依赖：

  ```toml
  rusqlite = { version = "0.32", features = ["bundled"] }
  ```

- [ ] 在 `src-tauri/src/lib.rs` 暴露模块：

  ```rust
  pub mod db;
  ```

- [ ] 在 `src-tauri/src/db/mod.rs` 添加路径函数和测试：

  ```rust
  use std::path::{Path, PathBuf};

  pub const DATABASE_FILE_NAME: &str = "bowerbird.sqlite";

  pub fn database_path(vault_path: &Path) -> PathBuf {
      vault_path.join(DATABASE_FILE_NAME)
  }

  #[cfg(test)]
  mod tests {
      use std::path::Path;

      use super::{database_path, DATABASE_FILE_NAME};

      #[test]
      fn database_path_points_to_vault_sqlite_file() {
          let path = database_path(Path::new("/tmp/bowerbird-vault"));

          assert!(path.ends_with(DATABASE_FILE_NAME));
          assert_eq!(
              path.to_string_lossy(),
              "/tmp/bowerbird-vault/bowerbird.sqlite"
          );
      }
  }
  ```

- [ ] 运行：

  ```bash
  cd src-tauri
  cargo test db::tests::database_path_points_to_vault_sqlite_file
  ```

**验收：**

- Rust 编译通过。
- `db` 模块可以被 crate 访问。

### Task M2.2：定义数据库错误码

**交付：**

- 所有 DB 错误转换为统一 `AppError`。

**文件：**

- 修改：`src-tauri/src/errors.rs`

**建议错误码：**

```rust
DatabaseOpenFailed,
DatabaseMigrationFailed,
DatabaseSchemaInvalid,
```

**步骤：**

- [ ] 在 `AppErrorCode` 增加数据库错误码，并保持 serde 输出为 SCREAMING_SNAKE_CASE。
- [ ] 为 migration runner 准备 helper：

  ```rust
  AppError::new(
      AppErrorCode::DatabaseMigrationFailed,
      "Database migration failed.",
  )
  .with_detail(error.to_string())
  .with_recovery_hint("Close Bowerbird, back up the vault, then reopen the vault to retry migration.")
  ```

- [ ] 运行：

  ```bash
  cd src-tauri
  cargo test errors
  cargo test
  ```

**验收：**

- 数据库失败不会以裸字符串或 panic 形式暴露。
- 前端后续可以按 `DATABASE_MIGRATION_FAILED` 做错误提示。

### Task M2.3：实现 migration runner

**交付：**

- 空库可以迁移到最新版本。
- 重复执行不会重复应用 migration。
- schema version 可查询。

**文件：**

- 新建：`src-tauri/src/db/migrations.rs`
- 修改：`src-tauri/src/db/mod.rs`

**核心接口：**

```rust
pub struct Migration {
    pub version: i32,
    pub name: &'static str,
    pub sql: &'static str,
}

pub fn run_migrations(connection: &mut rusqlite::Connection) -> Result<(), AppError>;

pub fn schema_version(connection: &rusqlite::Connection) -> Result<i32, AppError>;
```

**步骤：**

- [ ] 写失败测试：空库迁移后 `schema_version == 1`。
- [ ] 写失败测试：重复迁移后 `schema_migrations` 只有一条 version 1。
- [ ] 实现 `schema_migrations` bootstrap。
- [ ] 实现 `PRAGMA user_version` 查询。
- [ ] 实现按 version 升序执行 pending migrations。
- [ ] 每个 migration 用 transaction 包裹。

**验收命令：**

```bash
cd src-tauri
cargo test db::migrations
```

**验收：**

- 空库迁移通过。
- 重复迁移幂等。
- schema version 查询稳定。

### Task M2.4：创建初始 schema SQL

**交付：**

- `0001_initial.sql` 创建 M2 核心表和索引。

**文件：**

- 新建：`src-tauri/migrations/0001_initial.sql`
- 修改：`src-tauri/src/db/migrations.rs`

**步骤：**

- [ ] 创建 `src-tauri/migrations/0001_initial.sql`，包含第 4 节所有表和索引。
- [ ] 在 Rust 中用 `include_str!` 绑定 migration：

  ```rust
  const MIGRATIONS: &[Migration] = &[Migration {
      version: 1,
      name: "initial_schema",
      sql: include_str!("../../migrations/0001_initial.sql"),
  }];
  ```

- [ ] 写测试：迁移后每张核心表都存在。

  测试查询：

  ```sql
  SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1;
  ```

- [ ] 写测试：关键索引存在。

  测试查询：

  ```sql
  SELECT name FROM sqlite_master WHERE type = 'index' AND name = ?1;
  ```

**验收：**

- 八张核心表存在。
- `schema_migrations` 存在。
- 关键索引存在。

### Task M2.5：实现失败 migration 回滚测试

**交付：**

- migration 失败不会留下半成品 schema。

**文件：**

- 修改：`src-tauri/src/db/migrations.rs`

**测试设计：**

使用测试专用 migrations：

```rust
let migrations = [
    Migration {
        version: 1,
        name: "create_valid_table",
        sql: "CREATE TABLE rollback_probe (id TEXT PRIMARY KEY);",
    },
    Migration {
        version: 2,
        name: "broken_migration",
        sql: "CREATE TABLE broken (id TEXT PRIMARY KEY); INSERT INTO missing_table VALUES (1);",
    },
];
```

**期望：**

- version 1 已提交。
- version 2 回滚。
- `broken` 表不存在。
- `PRAGMA user_version` 仍为 1。

**验收命令：**

```bash
cd src-tauri
cargo test migration_failure_rolls_back_current_migration
```

**验收：**

- 损坏 migration 返回 `DATABASE_MIGRATION_FAILED`。
- 当前失败 migration 不留下半成品表。
- 应用层不会继续执行后续写入。

### Task M2.6：提供统一数据库入口

**交付：**

- vault path 输入可以得到已迁移数据库连接。

**文件：**

- 修改：`src-tauri/src/db/mod.rs`

**核心接口：**

```rust
pub fn open_vault_database(vault_path: &Path) -> Result<rusqlite::Connection, AppError>;

pub fn initialize_vault_database(vault_path: &Path) -> Result<i32, AppError>;

pub fn current_schema_version(vault_path: &Path) -> Result<i32, AppError>;
```

**行为：**

- `open_vault_database` 打开 `<vault>/bowerbird.sqlite`。
- 打开后执行基础 PRAGMA：

  ```sql
  PRAGMA foreign_keys = ON;
  PRAGMA journal_mode = WAL;
  ```

- `initialize_vault_database` 打开连接并执行 migration，返回 schema version。
- `current_schema_version` 查询 `PRAGMA user_version`。

**验收：**

- 新 vault 第一次初始化后 schema version 为 1。
- 已初始化 vault 再次打开仍为 1。
- foreign key 约束开启。

### Task M2.7：接入 vault 生命周期

**交付：**

- 创建 vault 后自动迁移数据库。
- 打开已有 vault 后自动迁移数据库。
- boot state 恢复 vault 时能确保数据库已迁移。

**文件：**

- 修改：`src-tauri/src/commands.rs`

**接入点：**

- `create_vault_with_store`
- `open_existing_vault_with_store`
- `get_app_boot_state_from_store` 中识别到 `VaultReady` 的路径

**步骤：**

- [ ] 在创建 vault 成功后调用：

  ```rust
  crate::db::initialize_vault_database(Path::new(&vault.path))?;
  ```

- [ ] 在打开已有 vault 成功后调用同一函数。
- [ ] 在 boot state 恢复到 `VaultReady` 前调用同一函数。
- [ ] 写测试：create/open 后 schema version 可查询。

**验收：**

- 新 vault 第一次打开自动创建所有表。
- 已有 vault 重复打开不会重复执行 migration。
- migration 失败时 command 返回结构化错误，不记录为当前 vault。

### Task M2.8：补充验收文档

**交付：**

- M2 手动验收脚本写入文档。

**文件：**

- 修改：`docs/technical/task-0-9-test-acceptance.md`

**新增脚本：**

```bash
bun run test
bun run build
cd src-tauri && cargo test
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite '.tables'
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'PRAGMA user_version;'
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'SELECT version, name FROM schema_migrations;'
```

**验收：**

- `.tables` 包含 M2 核心表。
- `PRAGMA user_version;` 返回 `1`。
- `schema_migrations` 包含 `1|initial_schema`。

## 6. 推荐提交顺序

1. `chore: add database module skeleton`
2. `feat: add sqlite migration runner`
3. `feat: add initial vault database schema`
4. `feat: initialize database during vault open`
5. `test: document m2 database acceptance`

每个提交前执行：

```bash
bun run test
bun run build
cd src-tauri && cargo test
```

## 7. 最终验收清单

- [ ] 新 vault 第一次打开时自动创建所有核心表。
- [ ] 已有 vault 重复打开不会重复执行 migration。
- [ ] `PRAGMA user_version` 可查询，返回最新 schema version。
- [ ] `schema_migrations` 可查询，记录已执行 migration。
- [ ] migration 失败时事务回滚，不留下当前失败 migration 的半成品对象。
- [ ] migration 失败时 command 返回统一 `AppError`。
- [ ] 自动测试覆盖空库迁移、重复迁移、损坏 migration 回滚。
- [ ] Git diff 中没有临时 `console.*`、`debugger` 或 Rust `dbg!`。
- [ ] 手动验收脚本文档可完整跑通。
