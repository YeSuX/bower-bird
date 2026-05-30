# M1 Local Permissions and Source Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 建立用户授权资料入口和 source registry，让 Bowerbird 能记录本地文件、目录、URL 和本地 Git repo，并把可支持资料写入 vault 的 `sources` 表。

**Architecture:** M1 分为两层：`permissions` 负责授权 scope 的持久化和访问判断，`sources::registry` 负责 source 注册、去重、状态和重新扫描。前端 Sources 页面只通过 Tauri commands 读写，不直接访问文件系统或 SQLite。

**Tech Stack:** Tauri 2, Rust, SQLite via M2 `db` module, React + TypeScript + shadcn/ui, Bun tests, Rust unit tests.

---

## 1. 模块目标

M1 解决“哪些资料被用户授权进入系统，以及这些资料如何登记成 source”。

完成后，用户应该能：

1. 添加 Markdown 文件。
2. 添加 PDF 文件。
3. 添加 URL。
4. 添加本地 Git repo。
5. 添加一个目录并扫描其中支持的 source。
6. 在 Sources 页面看到 source 列表、类型、路径、授权状态、导入时间、处理状态。
7. 撤销某个目录或文件授权。
8. 撤销后重新扫描时，被拒绝读取并显示权限提示。

## 2. 范围边界

### M1 包含

- `config/permissions.json` 的结构化读写。
- 本地路径授权 scope：
  - 单文件。
  - 目录。
  - Git repo root。
- URL source 注册。
- Markdown、PDF、本地 Git repo 的 source 识别和注册。
- source 去重：
  - 同一个 URI + content hash 不重复。
  - 同一个 URI 但 content hash 变化时更新 source 记录。
- source 列表 command。
- revoke permission command。
- rescan command 的权限校验。
- Sources 页面空状态、列表状态、错误状态。

### M1 不包含

- PDF 正文解析。
- Markdown chunking。
- Git issue 抓取。
- URL 内容下载。
- 后台 job runner。
- memory 抽取。
- FTS 或 vector index。

M1 只登记 source；后续 M4/M5 负责解析和 chunk。

## 3. 数据流

```mermaid
flowchart TD
  UI["Sources UI"] --> CMD["Tauri Commands"]
  CMD --> PERM["permissions.rs"]
  CMD --> REG["sources/registry.rs"]
  PERM --> PJSON["vault/config/permissions.json"]
  REG --> DB["vault/bowerbird.sqlite sources table"]
  REG --> FS["Local filesystem"]
  REG --> GIT["Local Git repo detection"]
```

关键规则：

- UI 不直接读文件。
- Rust command 必须先校验 permission，再扫描路径。
- source registry 只写 `sources` 表，不写 `chunks`、`memories`。
- URL source 不需要本地权限，但需要 URL 格式校验。

## 4. 文件边界

| 文件 | 动作 | 职责 |
| --- | --- | --- |
| `src-tauri/src/permissions.rs` | 新建 | permission schema、读写 `config/permissions.json`、授权判断、撤销 |
| `src-tauri/src/sources/mod.rs` | 新建 | sources 模块入口 |
| `src-tauri/src/sources/registry.rs` | 新建 | source 识别、去重、注册、重扫 |
| `src-tauri/src/commands.rs` | 修改 | 暴露 Sources commands |
| `src-tauri/src/lib.rs` | 修改 | 暴露 `permissions` 和 `sources` 模块 |
| `src/lib/tauri.ts` | 修改 | 前端 command 类型和 invoke wrapper |
| `src/app/sources-state.ts` | 新建 | Sources 页面纯状态和列表展示模型 |
| `src/app/sources-state.test.ts` | 新建 | Sources UI 状态测试 |
| `src/App.tsx` | 修改 | AppShell 中启用 Sources 页面入口 |
| `docs/technical/task-0-9-test-acceptance.md` | 修改 | 增加 M1 手动验收脚本 |

## 5. 数据模型

### 5.1 `config/permissions.json`

M0 已创建空 `{}`。M1 将其升级为：

```json
{
  "schema_version": 1,
  "grants": [
    {
      "id": "perm_...",
      "scope_type": "directory",
      "path": "/Users/me/projects",
      "status": "active",
      "granted_at": "unix:...",
      "revoked_at": null
    }
  ]
}
```

字段说明：

| 字段 | 作用 |
| --- | --- |
| `schema_version` | permissions 文件结构版本 |
| `grants[].id` | 授权记录 ID |
| `grants[].scope_type` | `file`、`directory`、`git_repo` |
| `grants[].path` | 规范化后的本地绝对路径 |
| `grants[].status` | `active` 或 `revoked` |
| `grants[].granted_at` | 授权时间 |
| `grants[].revoked_at` | 撤销时间 |

### 5.2 `sources` 表使用方式

M2 已创建 `sources` 表。M1 使用字段如下：

| 字段 | M1 写入策略 |
| --- | --- |
| `id` | `source_` + hash 或 timestamp 生成 |
| `source_type` | `markdown`、`pdf`、`url`、`git_repo` |
| `uri` | 文件路径、URL、repo root |
| `title` | 文件名、URL host/path、repo folder name |
| `content_hash` | 文件内容 hash；URL 可先用 URL 字符串 hash；repo 用 README hash |
| `imported_at` | 首次注册时间 |
| `updated_at` | 最近注册或内容变化时间 |
| `status` | `registered`、`changed`、`permission_revoked`、`failed` |
| `metadata_json` | source scope、README 路径、文件扩展名、错误信息 |

### 5.3 source 去重规则

1. 查询 `sources` 中是否存在相同 `uri`。
2. 不存在：插入新 source，状态为 `registered`。
3. 存在且 `content_hash` 相同：返回已有 source，不插入。
4. 存在但 `content_hash` 不同：更新同一条 source 的 `content_hash`、`updated_at`、`status = changed`。

不要为同一 URI 创建多条 source。历史版本由后续 M7 处理。

## 6. Commands 设计

### 6.1 `add_local_source`

输入：

```ts
type AddLocalSourceRequest = {
  path: string;
  source_kind?: "file" | "directory" | "git_repo" | null;
};
```

输出：

```ts
type AddLocalSourceResult = {
  sources: SourceRecord[];
  permission: PermissionGrant;
};
```

行为：

- 文件：识别 Markdown/PDF 并注册一个 source。
- 目录：写入目录授权，扫描一级或递归策略见 M1.3。
- Git repo：识别 repo root 和 README，注册 repo source。

### 6.2 `add_url_source`

输入：

```ts
type AddUrlSourceRequest = {
  url: string;
};
```

输出：

```ts
type AddUrlSourceResult = {
  source: SourceRecord;
};
```

行为：

- 校验 URL 必须是 `http` 或 `https`。
- 写入 `sources` 表，`source_type = url`。
- `metadata_json` 保存原始 URL 和 normalized URL。

### 6.3 `list_sources`

输入：

```ts
type ListSourcesRequest = {
  status?: string | null;
};
```

输出：

```ts
type ListSourcesResult = {
  sources: SourceRecord[];
};
```

### 6.4 `revoke_permission`

输入：

```ts
type RevokePermissionRequest = {
  permission_id: string;
};
```

输出：

```ts
type RevokePermissionResult = {
  permission: PermissionGrant;
};
```

行为：

- 将 permission 标记为 `revoked`。
- 不删除 source 历史。
- 与该 scope 相关的 source 可标记为 `permission_revoked`。

### 6.5 `rescan_source_scope`

输入：

```ts
type RescanSourceScopeRequest = {
  permission_id: string;
};
```

输出：

```ts
type RescanSourceScopeResult = {
  sources: SourceRecord[];
};
```

行为：

- 如果 permission 已撤销，返回 `PERMISSION_DENIED`。
- 如果 path 不存在，返回 `SOURCE_PATH_NOT_FOUND`。
- 如果 active，则重新扫描并按去重规则 upsert source。

## 7. 错误码设计

在 `AppErrorCode` 中增加：

```rust
PermissionDenied,
PermissionReadFailed,
PermissionWriteFailed,
SourcePathNotFound,
SourceUnsupportedType,
SourceUrlInvalid,
SourceRegistryFailed,
GitRepoInvalid,
```

前端同步增加：

```ts
| "PERMISSION_DENIED"
| "PERMISSION_READ_FAILED"
| "PERMISSION_WRITE_FAILED"
| "SOURCE_PATH_NOT_FOUND"
| "SOURCE_UNSUPPORTED_TYPE"
| "SOURCE_URL_INVALID"
| "SOURCE_REGISTRY_FAILED"
| "GIT_REPO_INVALID"
```

## 8. 任务拆分

### Task M1.1：permissions 文件模型和读写

**交付：**

- `permissions.rs` 可读取空 `{}` 并升级为默认结构。
- 支持新增授权、撤销授权、判断路径是否被 active grant 覆盖。

**Files:**

- Create: `src-tauri/src/permissions.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/errors.rs`

**测试：**

- 空 permissions 返回空 grants。
- add directory grant 后能判断子路径有权限。
- revoke 后子路径不再有权限。

**验收命令：**

```bash
cd src-tauri
cargo test permissions
```

### Task M1.2：source registry 基础模型

**交付：**

- Rust `SourceRecord` 与 `sources` 表字段对应。
- 支持查询 source 列表。
- 支持按 URI upsert source。

**Files:**

- Create: `src-tauri/src/sources/mod.rs`
- Create: `src-tauri/src/sources/registry.rs`
- Modify: `src-tauri/src/lib.rs`

**测试：**

- 插入新 source 后可查询。
- 相同 URI + 相同 hash 不重复。
- 相同 URI + 不同 hash 更新原 source。

**验收命令：**

```bash
cd src-tauri
cargo test sources::registry
```

### Task M1.3：本地文件和目录扫描

**交付：**

- 支持 Markdown 和 PDF 文件注册。
- 支持目录扫描支持类型文件。
- 无权限路径拒绝扫描。

**扫描规则：**

- 支持扩展名：`.md`、`.markdown`、`.pdf`。
- 跳过隐藏目录：以 `.` 开头。
- 跳过 `node_modules`、`target`、`.git`。
- MVP 递归深度建议限制为 5，避免误扫过大目录。

**测试：**

- 添加 Markdown 文件，生成 source。
- 添加同一个 Markdown 文件，不重复。
- 修改文件内容后再次添加，更新 hash。
- 撤销目录授权后 rescan 返回 `PERMISSION_DENIED`。

### Task M1.4：URL source 注册

**交付：**

- 支持 `http` / `https` URL。
- 保存原始 URL、normalized URL、导入时间。
- 错误 URL 返回 `SOURCE_URL_INVALID`。

**测试：**

- `https://example.com/a` 可注册。
- 重复 URL 不重复。
- `ftp://example.com` 返回 URL 格式错误。
- `not-a-url` 返回 URL 格式错误。

### Task M1.5：本地 Git repo source 注册

**交付：**

- 识别 repo root。
- 识别 README 路径。
- 注册 `source_type = git_repo`。

**识别规则：**

- 目录中存在 `.git` 则为 repo root。
- README 优先级：
  1. `README.md`
  2. `README.markdown`
  3. `README`
- README hash 作为 repo source 的 `content_hash`。

**测试：**

- 有 `.git` 和 `README.md` 的目录可注册。
- 缺少 `.git` 返回 `GIT_REPO_INVALID`。
- 缺少 README 返回 `GIT_REPO_INVALID`。

### Task M1.6：Tauri commands 接入

**交付：**

- commands 可以被前端 invoke。
- 所有错误转换为统一 `AppError`。

**Commands:**

- `add_local_source`
- `add_url_source`
- `list_sources`
- `revoke_permission`
- `rescan_source_scope`

**Files:**

- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/app.rs`
- Modify: `src/lib/tauri.ts`

**测试：**

- command helper 层覆盖 add/list/revoke/rescan。
- 不要求直接构造 Tauri `AppHandle` 做集成测试，业务逻辑通过 store/registry 函数测。

### Task M1.7：Sources 页面空态、列表和错误状态

**交付：**

- AppShell 左侧 `资料` 导航启用。
- 主内容显示 Sources 页面。
- 支持 source 列表、授权状态、错误提示。

**Files:**

- Create: `src/app/sources-state.ts`
- Create: `src/app/sources-state.test.ts`
- Modify: `src/App.tsx`

**UI 状态：**

- empty：没有 source。
- loading：正在调用 command。
- ready：显示 source 列表。
- error：显示 `AppError.message` 和 `recovery_hint`。

**验收：**

- 页面不会出现未处理错误。
- source item 显示 title、type、uri、status、updated_at。
- coming soon 导航不误导用户进入未实现页面。

### Task M1.8：手动验收文档

**交付：**

- 将 M1 手动验收脚本写入 `docs/technical/task-0-9-test-acceptance.md`。

**脚本：**

1. 添加一个 Markdown 文件，列表出现 source。
2. 添加同一个文件，列表不重复。
3. 添加一个项目目录，列表出现目录下可支持 source。
4. 撤销该目录权限后点击重新扫描。
5. 确认扫描被拒绝并显示权限提示。
6. 添加 URL，确认保存原始 URL 和导入时间。
7. 添加本地 Git repo，确认识别 repo root 和 README 路径。

## 9. 自动测试清单

Rust：

```bash
cd src-tauri
cargo test permissions
cargo test sources
cargo test commands::tests
cargo test
```

Frontend：

```bash
bun run test
bun run build
```

必须覆盖：

- source 去重。
- content hash 变化更新。
- 撤销权限后拒绝扫描。
- 无权限路径拒绝读取。
- URL 格式错误。
- Git repo root 和 README 识别。

## 10. 手动验收清单

- [ ] 添加 Markdown 文件后 Sources 列表出现 source。
- [ ] 再次添加同一个文件，列表不重复。
- [ ] 修改 Markdown 内容后再次添加，source 更新时间或 hash 变化。
- [ ] 添加 PDF 文件后 Sources 列表出现 PDF source。
- [ ] 添加 URL 后，source 保存原始 URL 和导入时间。
- [ ] 添加本地 Git repo 后，source metadata 包含 repo root 和 README path。
- [ ] 添加项目目录后，目录下支持的 Markdown/PDF source 被注册。
- [ ] 撤销该目录权限后重新扫描，扫描被拒绝并显示权限提示。
- [ ] `config/permissions.json` 中对应 grant 状态变为 `revoked`。
- [ ] `sources` 表没有重复 URI source。

## 11. 推荐提交顺序

1. `feat: add local permission store`
2. `feat: add source registry upsert`
3. `feat: scan local files into sources`
4. `feat: register url and git repo sources`
5. `feat: add source commands`
6. `feat: add sources page`
7. `test: document m1 source acceptance`

每个提交前执行：

```bash
bun run test
bun run build
cd src-tauri && cargo test
```

## 12. 风险和取舍

- **目录扫描范围：** MVP 限制递归深度和跳过大目录，避免误扫用户整个 home。
- **URL 内容：** M1 只登记 URL，不抓取正文，避免引入网络解析复杂度。
- **Git repo：** M1 只识别本地 repo root 和 README，不读 issue。
- **权限模型：** 先用 `permissions.json` 管本地 scope，后续 M13 再做更细粒度授权和 MCP scope。
- **去重策略：** 以 URI 为主键语义，hash 变化更新同一 source；历史版本后续交给 memory/source versioning。

## 13. 最终验收

- [ ] 同一个文件重复导入不会生成重复 source，除非 content hash 变化时更新原 source。
- [ ] 撤销目录授权后，新扫描不能读取该目录。
- [ ] URL source 保存原始 URL 和导入时间。
- [ ] 本地 repo source 能识别 repo root 和 README 路径。
- [ ] Sources 页面展示 source 列表和授权状态。
- [ ] 自动测试覆盖 source 去重、撤销权限、无权限路径、URL 格式错误。
- [ ] 手动验收脚本完整跑通。
