# Bowerbird 技术方案

## 1. 技术目标

Bowerbird 的核心产品形态是本地优先桌面应用。技术方案需要支撑四个目标：

1. 资料默认留在用户本机，用户明确授权后才读取本地目录、PDF、Git repo 或远程 URL。
2. 本地 Memory Vault 能保存原文引用、结构化记忆、版本历史、全文索引和向量索引。
3. 桌面应用能稳定运行后台任务：导入、解析、切块、抽取、冲突检测、索引、eval。
4. 本地 MCP server 能把可信上下文暴露给外部 AI 工具，并带上来源、freshness、confidence 和权限控制。

## 2. 推荐技术栈

### 2.1 MVP 推荐栈

| 层 | 推荐 | 选择理由 |
| --- | --- | --- |
| 桌面壳 | Tauri 2 | 体积小，适合 local-first 工具；Rust 后端适合文件系统、进程和本地服务管理 |
| 前端 | React + TypeScript + Vite | 快速开发桌面 UI，组件生态成熟，后续可复用到 demo 页面 |
| UI 组件 | shadcn/ui + Tailwind CSS | 适合构建偏工具型、密度较高的产品界面 |
| 本地核心服务 | Rust command handlers + background workers | 与 Tauri 集成自然，适合处理本地文件、SQLite、任务队列和 MCP lifecycle |
| 本地数据库 | SQLite | 单文件、可迁移、可靠，适合个人 vault |
| 全文检索 | SQLite FTS5 | 与 SQLite 同库，适合 Markdown/PDF 文本检索 |
| 向量索引 | LanceDB local 或 sqlite-vec | MVP 可本地持久化向量；二选一，优先选择集成成本低的一种 |
| Git 读取 | git CLI / git2 | MVP 先读取本地 repo README 和 issue export；后续再做 GitHub API connector |
| PDF 解析 | pdfium / poppler sidecar 或 Node/Rust PDF parser | MVP 需要稳定抽取文字和页码 locator |
| LLM 抽取 | OpenAI API provider abstraction | 先接云端模型，保留本地模型 provider 接口 |
| MCP server | Rust 或 TypeScript MCP SDK sidecar | 本地启动，支持工具调用、权限过滤和调用日志 |
| Eval | 本地 eval runner + JSON report | 固定问题集可重复运行，结果写入 vault |

### 2.2 为什么不是纯 Web App

纯 Web App 在 Bowerbird 的核心场景里有明显劣势：

- 浏览器文件权限不适合长期扫描本地项目目录和 repo。
- 本地 MCP server 生命周期管理不自然。
- 用户需要导入简历、作品集、私有笔记，云端上传会提高信任门槛。
- 后台解析、向量索引、PDF 处理和 Git 扫描更适合本地进程。

因此 MVP 可以使用 Web 技术写 UI，但产品运行形态应是桌面应用。

## 3. 总体架构

```mermaid
flowchart TB
  subgraph Desktop["Tauri Desktop App"]
    UI["React Desktop UI"]
    CMD["Tauri Commands"]
    JOB["Background Job Runner"]
  end

  subgraph Core["Local Core"]
    IMPORT["Import Manager"]
    PARSER["Parser and Chunker"]
    EXTRACT["Extractor"]
    CONFLICT["Conflict Detector"]
    RETRIEVE["Retrieval Engine"]
    EVAL["Eval Runner"]
  end

  subgraph Vault["Memory Vault"]
    SQLITE["SQLite: metadata, memories, versions"]
    FTS["SQLite FTS5: text index"]
    VECTOR["Local vector index"]
    RAW["Original text chunks and source refs"]
  end

  subgraph External["External Interfaces"]
    MCP["Local MCP Server"]
    AI["AI Tools: Cursor, Claude Desktop, ChatGPT-compatible clients"]
    LLM["LLM Provider"]
    WEB["URL Fetcher"]
    GIT["GitHub / Local Git"]
  end

  UI --> CMD
  CMD --> JOB
  JOB --> IMPORT
  IMPORT --> PARSER
  PARSER --> EXTRACT
  EXTRACT --> CONFLICT
  EXTRACT --> SQLITE
  PARSER --> RAW
  SQLITE --> FTS
  SQLITE --> VECTOR
  RETRIEVE --> SQLITE
  RETRIEVE --> FTS
  RETRIEVE --> VECTOR
  MCP --> RETRIEVE
  AI --> MCP
  EXTRACT --> LLM
  IMPORT --> WEB
  IMPORT --> GIT
  EVAL --> RETRIEVE
```

## 4. 进程与模块边界

### 4.1 桌面主进程

职责：

- 管理窗口、菜单、托盘状态。
- 管理 vault 路径和本地权限。
- 暴露 Tauri commands 给前端。
- 启动后台 job runner。
- 启动/停止 MCP server。

### 4.2 前端 UI

职责：

- 展示 Sources、Search、Vault、Conflicts、MCP、Activity、Eval。
- 提交导入任务和用户确认操作。
- 展示后台任务、MCP 调用日志、source preview 和 knowledge card。
- 不直接访问本地文件，不直接调用 LLM provider。

### 4.3 本地核心服务

职责：

- 资料解析、切块、抽取、索引、冲突检测。
- 检索排序和 freshness 计算。
- 维护 Memory Vault 数据一致性。
- 为 UI 和 MCP server 提供统一查询接口。

### 4.4 MCP server

职责：

- 监听本地 endpoint。
- 校验 client token 和权限 scope。
- 暴露 `search_context`、`get_project_summary`、`list_recent_decisions`。
- 所有返回值附带 citations、freshness、confidence、unresolved conflict warning。
- 记录调用日志，但不保存外部 AI 的完整回答。

## 5. 本地 Vault 设计

### 5.1 文件结构

```text
Bowerbird Vault/
├── bowerbird.sqlite
├── indexes/
│   ├── fts/
│   └── vector/
├── sources/
│   ├── src_*.json
│   └── extracted_text/
├── exports/
│   └── eval-reports/
└── config/
    ├── permissions.json
    ├── providers.json
    └── mcp-clients.json
```

原则：

- SQLite 是主状态源。
- 原始文件不复制进 vault，除非用户选择“archive source snapshot”。
- 解析后的文本和 locator 存在 vault，方便引用和复跑。
- provider key 不明文写入 vault，优先放系统 keychain。

### 5.2 核心表

```sql
CREATE TABLE sources (
  id TEXT PRIMARY KEY,
  type TEXT NOT NULL,
  uri TEXT NOT NULL,
  title TEXT,
  content_hash TEXT,
  source_updated_at TEXT,
  imported_at TEXT NOT NULL,
  parse_status TEXT NOT NULL,
  trust_level REAL NOT NULL DEFAULT 0.5
);

CREATE TABLE chunks (
  id TEXT PRIMARY KEY,
  source_id TEXT NOT NULL REFERENCES sources(id),
  chunk_index INTEGER NOT NULL,
  text TEXT NOT NULL,
  locator TEXT,
  content_hash TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE memories (
  id TEXT PRIMARY KEY,
  type TEXT NOT NULL,
  project_id TEXT,
  statement TEXT NOT NULL,
  confidence REAL NOT NULL,
  freshness_score REAL NOT NULL,
  canonical_status TEXT NOT NULL,
  source_updated_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE memory_sources (
  memory_id TEXT NOT NULL REFERENCES memories(id),
  chunk_id TEXT NOT NULL REFERENCES chunks(id),
  quote TEXT NOT NULL,
  PRIMARY KEY (memory_id, chunk_id)
);

CREATE TABLE memory_versions (
  id TEXT PRIMARY KEY,
  memory_id TEXT NOT NULL REFERENCES memories(id),
  statement TEXT NOT NULL,
  canonical_status TEXT NOT NULL,
  changed_by TEXT NOT NULL,
  changed_at TEXT NOT NULL,
  change_reason TEXT
);

CREATE TABLE conflicts (
  id TEXT PRIMARY KEY,
  conflict_type TEXT NOT NULL,
  status TEXT NOT NULL,
  memory_a_id TEXT NOT NULL REFERENCES memories(id),
  memory_b_id TEXT NOT NULL REFERENCES memories(id),
  resolved_memory_id TEXT REFERENCES memories(id),
  created_at TEXT NOT NULL,
  resolved_at TEXT
);

CREATE TABLE jobs (
  id TEXT PRIMARY KEY,
  type TEXT NOT NULL,
  status TEXT NOT NULL,
  source_id TEXT REFERENCES sources(id),
  progress REAL NOT NULL DEFAULT 0,
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE mcp_call_logs (
  id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  tool_name TEXT NOT NULL,
  query TEXT,
  returned_count INTEGER NOT NULL,
  warning_count INTEGER NOT NULL,
  created_at TEXT NOT NULL
);
```

### 5.3 JSON memory schema

MCP 和导出使用 JSON schema，避免把内部数据库结构直接暴露给外部工具。

```json
{
  "id": "mem_decision_01",
  "type": "decision",
  "project_id": "proj_bowerbird",
  "statement": "Bowerbird uses a local-first desktop architecture for MVP.",
  "confidence": 0.86,
  "freshness_score": 0.93,
  "canonical_status": "canonical",
  "source_refs": [
    {
      "source_id": "src_product_definition",
      "chunk_id": "chunk_024",
      "locator": "docs/product/product-definition.md#L46",
      "quote": "Bowerbird 的核心形态是桌面应用。"
    }
  ],
  "warnings": []
}
```

## 6. 导入、解析与切块

### 6.1 Source adapters

MVP source adapters：

| Adapter | 输入 | 输出 | locator |
| --- | --- | --- | --- |
| Markdown | `.md`, `.mdx` | Markdown AST + plain text | 文件路径 + heading + line |
| PDF | `.pdf` | 页文本 + page metadata | 文件路径 + page |
| URL | http/https URL | readable article text + title | URL + fragment |
| Local Git repo | repo path | README、commit metadata、issue export | repo path + file line |

GitHub issues 的 MVP 做法：

- 优先支持用户导入 GitHub issue export JSON。
- 后续再接 GitHub API 和 OAuth。
- 原因：MVP 重点是上下文治理，不是连接器完整性。

### 6.2 Chunking 策略

切块目标不是越均匀越好，而是保留引用可解释性。

规则：

- Markdown 按 heading、列表和段落边界切块。
- PDF 按页和段落切块，保留页码。
- URL 按标题层级和段落切块。
- Git issue 按 issue、comment、timestamp 切块。
- chunk 目标长度 500-900 tokens，最大 1200 tokens。
- 每个 chunk 保存 `content_hash`，避免重复抽取。

### 6.3 解析失败处理

失败不能静默：

- `parse_failed`：解析器无法读取。
- `empty_content`：读取成功但无文本。
- `permission_denied`：文件或目录权限不足。
- `network_failed`：URL 获取失败。
- `unsupported_format`：格式不在 MVP 范围内。

UI 在 Source detail 和 Activity 中展示失败原因与重试入口。

## 7. 抽取与 Memory 生成

### 7.1 抽取流程

```mermaid
flowchart LR
  A["Chunk"] --> B["Entity extraction"]
  B --> C["Fact extraction"]
  C --> D["Normalize schema"]
  D --> E["Candidate memories"]
  E --> F["Dedup and merge"]
  F --> G["Conflict detection"]
  G --> H["Canonical queue"]
```

### 7.2 抽取对象

每个 chunk 进入抽取时，要求模型返回结构化 JSON：

- `projects`
- `skills`
- `people`
- `timeline_events`
- `decisions`
- `todos`
- `claims`

抽取约束：

- 不能生成无来源 fact。
- 每个 fact 必须绑定至少一个 chunk。
- 模型置信度只是输入信号，不能等同最终 confidence。
- 同一 chunk 抽取失败可以重试，但要记录模型版本和 prompt version。

### 7.3 Provider abstraction

设计 `LLMProvider` 接口：

```ts
interface LLMProvider {
  id: string;
  extractFacts(input: ExtractionInput): Promise<ExtractionResult>;
  embedTexts(input: string[]): Promise<number[][]>;
}
```

MVP 先接一个云端 provider。后续可增加本地 embedding 或本地抽取模型。

## 8. Freshness、Confidence 与 Conflict

### 8.1 Confidence

Confidence 表示“这条记忆是否有足够证据支持”。建议输入：

- 来源可信度。
- 引用片段明确程度。
- 多来源确认数量。
- 抽取模型置信度。
- 用户确认状态。
- 是否存在冲突。

### 8.2 Freshness

Freshness 表示“这条记忆是否仍可能是当前事实”。建议输入：

- source updated time。
- memory updated time。
- 同类型 fact 的最近版本。
- 是否被 canonical 取代。
- 用户手动标记 outdated。

### 8.3 Conflict detection

MVP 使用规则 + embedding 近邻的混合方式：

1. 先按 project、type、entity key 聚合同类 memories。
2. 对状态、日期、数字成果、角色描述做规则比对。
3. 对语义相近但内容互斥的 facts 进入 LLM judge。
4. 生成 conflict item，等待用户选择 canonical fact。

冲突不自动解决，系统只给推荐理由。

## 9. 检索方案

### 9.1 Hybrid retrieval

检索分三段：

1. Candidate retrieval：FTS5 + vector topK。
2. Rerank：按 semantic score、keyword score、freshness、confidence、source trust、canonical status 加权。
3. Response shaping：返回 memory、quote、locator、warning，不直接编造摘要。

排序草案：

```text
score =
  0.35 * semantic_score
+ 0.25 * keyword_score
+ 0.15 * freshness_score
+ 0.15 * confidence
+ 0.05 * source_trust
+ 0.05 * canonical_boost
- unresolved_conflict_penalty
- stale_penalty
```

### 9.2 Search UI 返回

UI search 返回：

- statement。
- source quotes。
- freshness 和 confidence。
- 命中原因。
- unresolved conflict warning。
- 版本历史入口。

### 9.3 MCP 返回

MCP search 默认只返回 canonical memory。除非 client 明确请求 `include_non_canonical`，否则不返回被 superseded 的事实。

## 10. MCP Server 设计

### 10.1 Transport

MVP 建议优先支持 stdio transport，兼容桌面 AI 工具常见接入方式；同时保留本地 HTTP transport 的内部设计，方便调试和未来 UI 调用。

产品 UI 可以展示：

- server 状态。
- client 配置示例。
- 已授权 client。
- 最近调用日志。
- token rotate。

### 10.2 Tools

#### `search_context`

参数：

```json
{
  "query": "Why did Bowerbird choose local-first?",
  "project": "Bowerbird",
  "types": ["decision", "project"],
  "limit": 5,
  "canonical_only": true
}
```

#### `get_project_summary`

参数：

```json
{
  "project": "Bowerbird",
  "include": ["overview", "timeline", "decisions", "todos", "skills"]
}
```

#### `list_recent_decisions`

参数：

```json
{
  "project": "Bowerbird",
  "since": "2026-05-01",
  "limit": 10
}
```

### 10.3 权限模型

MVP 权限维度：

- client：哪个外部工具。
- source scope：哪些 sources 可读取。
- memory type scope：是否允许读取 resume、person、todo。
- freshness policy：是否允许返回 stale 或 conflict memory。

默认策略：

- 新 client 默认无权限。
- 简历 PDF 默认不授权给 MCP。
- unresolved conflict 默认不作为 summary 依据。
- 每次 MCP 调用写入本地日志。

## 11. Eval 方案

### 11.1 Eval 数据结构

```json
{
  "id": "eval_portfolio_demo",
  "name": "Portfolio demo questions",
  "questions": [
    {
      "id": "q_001",
      "query": "Bowerbird 的 MVP 目标是什么？",
      "expected_memory_ids": ["mem_mvp_goal_01"],
      "expected_source_ids": ["src_product_definition"],
      "stale_memory_ids": []
    }
  ]
}
```

### 11.2 指标

- Retrieval hit rate：topK 是否命中 expected memory。
- Citation accuracy：返回 quote 是否能定位到 source chunk。
- Stale context miss rate：旧 fact 是否被排除或降权。
- Conflict-safe answer rate：unresolved conflict 是否被 warning 或排除。

### 11.3 Eval runner

流程：

1. 读取固定问题集。
2. 调用与 UI/MCP 共用的 retrieval engine。
3. 比对 expected memories、source refs、stale memories。
4. 生成 JSON report。
5. UI 展示总分、失败案例、建议调参方向。

## 12. 安全、隐私与数据治理

### 12.1 本地优先原则

- 默认不上传 source 原文。
- LLM 抽取前展示 provider 设置和数据发送说明。
- 用户可关闭云端抽取，只保留本地解析和搜索。
- vault 可以导出和删除。

### 12.2 Secrets

- API key 存系统 keychain，不写入 SQLite 或 JSON config。
- MCP client token 可 rotate。
- 调用日志不记录完整 source 原文。

### 12.3 授权与撤销

- 本地目录授权可撤销。
- 撤销后停止扫描该路径。
- 用户可选择是否删除已抽取 memories。
- MCP scope 变更立即生效。

## 13. 错误处理与可观测性

### 13.1 Activity log

记录：

- import job。
- parse job。
- extraction job。
- index job。
- eval job。
- MCP calls。

### 13.2 可恢复任务

后台任务应支持：

- retry。
- cancel。
- resume。
- per-source error。
- progress update。

### 13.3 版本与迁移

- SQLite schema 使用 migration。
- Prompt、extractor、embedding model 版本写入 metadata。
- 当 embedding model 变化时，标记索引需要 rebuild。

## 14. MVP 实施计划

### Phase 0：工程骨架

- 初始化 Tauri + React + TypeScript。
- 建立 SQLite migration。
- 建立 vault config。
- 建立 job table 和 Activity 页面。

交付标准：桌面应用可启动，可选择 vault，本地 SQLite 可读写。

### Phase 1：Sources 与解析

- Markdown adapter。
- PDF adapter。
- URL adapter。
- Local Git README adapter。
- chunks 存储和 source preview。

交付标准：可导入四类 MVP source，并看到 chunks 和 parse status。

### Phase 2：抽取与 Memory Vault

- LLM provider abstraction。
- extraction prompt versioning。
- memories、memory_sources、memory_versions。
- knowledge card。

交付标准：可从 source chunks 生成项目、技能、决策、待办等候选 memories。

### Phase 3：检索与 Freshness

- FTS5 index。
- vector index。
- hybrid retrieval。
- freshness/confidence scoring。
- Search 页面。

交付标准：搜索能返回带 quote、locator、freshness、confidence 的 results。

### Phase 4：Conflict resolver

- conflict detection rules。
- conflict queue。
- canonical fact selection。
- superseded version history。

交付标准：用户能处理冲突，检索默认返回 canonical fact。

### Phase 5：MCP server

- `search_context`。
- `get_project_summary`。
- `list_recent_decisions`。
- client scope。
- call logs。

交付标准：Cursor/Claude Desktop 等 MCP client 可调用本地上下文，并返回引用。

### Phase 6：Eval

- eval question set。
- eval runner。
- metrics calculation。
- failure case UI。

交付标准：用户可运行固定问题集，并看到检索命中率、引用准确率、过期误命中率。

## 15. 技术风险与应对

| 风险 | 影响 | MVP 应对 |
| --- | --- | --- |
| PDF 解析不稳定 | 引用页码不准 | MVP 限定文本型 PDF，扫描 PDF 标记 unsupported |
| LLM 抽取幻觉 | memory 可信度下降 | 要求每条 fact 绑定 chunk quote；低置信度进入候选区 |
| 向量索引集成复杂 | 检索延期 | 先用 FTS5 + simple embedding store，vector index 可替换 |
| MCP client 兼容差异 | 外部调用失败 | 优先 stdio，提供配置模板和 call log |
| 用户隐私担忧 | 产品信任下降 | 默认本地存储，明确展示 provider 数据发送边界 |
| 冲突检测误报 | 用户负担增加 | MVP 只检测高价值冲突：状态、日期、指标、角色 |

## 16. 开源与依赖参考

以下资料用于校准本方案的关键技术方向：

- Tauri 2 官方文档：桌面应用、权限和插件能力。参考：[Tauri Documentation](https://v2.tauri.app/)
- Model Context Protocol 官方文档：MCP server、tools 和 transport。参考：[Model Context Protocol](https://modelcontextprotocol.io/)
- SQLite FTS5 官方文档：本地全文索引。参考：[SQLite FTS5](https://www.sqlite.org/fts5.html)
- LanceDB 官方文档：本地向量数据库选项。参考：[LanceDB Documentation](https://lancedb.github.io/lancedb/)

