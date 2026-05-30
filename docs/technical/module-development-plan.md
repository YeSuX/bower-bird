# Bowerbird 模块开发计划与验收标准

## 1. 模块划分原则

Bowerbird 按“本地桌面产品 + 本地上下文内核 + MCP 输出”的结构拆分。模块拆分遵循四个原则：

1. 每个模块都能独立开发、独立测试、独立验收。
2. 数据主线始终清晰：Source -> Chunk -> Memory -> Retrieval -> MCP/Eval。
3. UI 不直接读写文件和数据库，所有本地能力通过 command/service 接口访问。
4. 先做可信闭环，再做体验增强；MVP 优先保证来源、引用、版本和权限。

## 2. 推荐开发顺序

```mermaid
flowchart TD
  M0["M0 App Shell and Vault Bootstrap"] --> M1["M1 Local Permissions and Source Registry"]
  M0 --> M2["M2 Database and Migration"]
  M2 --> M3["M3 Job Runner and Activity Log"]
  M1 --> M4["M4 Import Adapters and Parser"]
  M3 --> M4
  M4 --> M5["M5 Chunk Store and Source Preview"]
  M5 --> M6["M6 Extraction Pipeline"]
  M6 --> M7["M7 Memory Vault and Versioning"]
  M7 --> M8["M8 Freshness and Confidence"]
  M7 --> M9["M9 Retrieval Engine"]
  M8 --> M9
  M7 --> M10["M10 Conflict Resolver"]
  M9 --> M11["M11 MCP Server"]
  M9 --> M12["M12 Eval Runner"]
  M10 --> M11
  M8 --> M12
  M1 --> M13["M13 Security and Secrets"]
```

建议按 M0 到 M13 开发。M13 是横向模块，最晚不能晚于 MCP server 前完成。

## 3. 全局验收口径

所有模块通用验收标准：

- 可运行：模块有明确入口，能在本地开发环境跑通。
- 可测试：核心逻辑有单元测试或集成测试，不只靠手点 UI。
- 可追踪：失败状态能写入 Activity log 或返回结构化错误。
- 可恢复：后台任务失败后可以重试，不破坏 vault 数据。
- 可引用：任何生成的 memory 必须能追溯到 source chunk。
- 可授权：MCP 和外部调用不能绕过 source scope。

建议全局命令：

```bash
bun run lint
bun run test
bun run build
cargo test
```

在具体工程脚手架确定后，上述命令可以替换为仓库实际命令，但每个模块都必须有“自动测试 + 手动验收”两类检验。

## 4. 模块明细

### M0：App Shell and Vault Bootstrap

目标：搭建 Tauri 桌面应用骨架，让用户能创建或打开本地 Bowerbird Vault。

职责：

- 初始化桌面窗口、菜单栏和基础路由。
- 支持首次启动向导。
- 选择 vault 目录。
- 创建 vault 文件结构。
- 保存当前 vault 配置。

建议文件边界：

- `src-tauri/src/app.rs`：应用启动、窗口和菜单。
- `src-tauri/src/vault/bootstrap.rs`：vault 初始化。
- `src-tauri/src/config.rs`：本地配置读取与写入。
- `src/ui/routes/onboarding/*`：首次启动 UI。

输入：

- 用户选择的本地目录。

输出：

- `bowerbird.sqlite`
- `indexes/`
- `sources/`
- `exports/`
- `config/`

依赖：

- 无。

检验标准：

- 首次启动时，如果没有 vault，应用展示 onboarding。
- 用户选择目录后，目录中生成完整 vault 文件结构。
- 关闭再打开应用后，能记住上次使用的 vault。
- 如果目录不可写，UI 显示明确错误，不创建半成品 vault。
- 自动测试覆盖：合法路径初始化、重复初始化、不可写路径错误。

手动验收：

1. 删除本地配置后启动应用。
2. 选择一个空目录作为 vault。
3. 确认应用进入 Sources 页面。
4. 关闭应用后重新打开。
5. 确认仍然打开同一个 vault。

### M1：Local Permissions and Source Registry

目标：管理用户授权的本地目录、文件、URL 和 Git repo，并形成 source registry。

职责：

- 记录授权路径和 source scope。
- 支持添加 Markdown、PDF、URL、本地 Git repo。
- 展示 source 列表和授权状态。
- 支持撤销授权和重新扫描。

建议文件边界：

- `src-tauri/src/permissions.rs`：本地路径授权记录。
- `src-tauri/src/sources/registry.rs`：source 注册、去重和状态管理。
- `src/ui/routes/sources/*`：Sources 页面。

输入：

- 用户选择的文件、目录、URL、repo path。

输出：

- `sources` 表记录。
- `config/permissions.json`。

依赖：

- M0。
- M2。

检验标准：

- 同一个文件重复导入不会生成重复 source，除非 content hash 变化。
- 撤销目录授权后，新扫描不能读取该目录。
- URL source 保存原始 URL 和导入时间。
- 本地 repo source 能识别 repo root 和 README 路径。
- 自动测试覆盖：source 去重、撤销权限、无权限路径、URL 格式错误。

手动验收：

1. 添加一个 Markdown 文件，列表出现 source。
2. 添加同一个文件，列表不重复。
3. 添加一个项目目录，列表出现目录下可支持 source。
4. 撤销该目录权限后点击重新扫描。
5. 确认扫描被拒绝并显示权限提示。

### M2：Database and Migration

目标：建立本地 SQLite 数据模型和 schema migration。

职责：

- 创建核心表：sources、chunks、memories、memory_sources、memory_versions、conflicts、jobs、mcp_call_logs。
- 提供 migration runner。
- 提供数据库连接池或统一访问入口。
- 维护 schema version。

建议文件边界：

- `src-tauri/src/db/mod.rs`：数据库入口。
- `src-tauri/src/db/migrations.rs`：migration runner。
- `src-tauri/migrations/*.sql`：schema 变更。

输入：

- vault 中的 SQLite 路径。

输出：

- 可迁移的 SQLite 数据库。

依赖：

- M0。

检验标准：

- 新 vault 第一次打开时自动创建所有表。
- 已有 vault 重复打开不会重复执行 migration。
- schema version 可查询。
- migration 失败时应用不会继续写入不完整数据库。
- 自动测试覆盖：空库迁移、重复迁移、损坏 migration 回滚。

手动验收：

1. 创建新 vault。
2. 使用 SQLite client 打开 `bowerbird.sqlite`。
3. 确认核心表存在。
4. 重启应用。
5. 确认 migration 没有重复报错。

### M3：Job Runner and Activity Log

目标：建立后台任务系统，支撑导入、解析、抽取、索引和 eval。

职责：

- 创建 job。
- 执行 job。
- 更新进度和状态。
- 支持失败、重试、取消。
- 在 Activity 页面展示任务记录。

建议文件边界：

- `src-tauri/src/jobs/mod.rs`：job trait 和 runner。
- `src-tauri/src/jobs/store.rs`：job 状态持久化。
- `src/ui/routes/activity/*`：Activity 页面。

输入：

- import、parse、extract、index、eval 等任务请求。

输出：

- `jobs` 表状态。
- Activity UI。

依赖：

- M2。

检验标准：

- job 状态只允许按 queued -> running -> succeeded/failed/canceled 转移。
- 失败 job 保存错误信息。
- 用户可以重试 failed job。
- 取消 running job 后不会继续写入后续数据。
- 自动测试覆盖：状态流转、失败记录、重试、取消。

手动验收：

1. 创建一个导入任务。
2. 在 Activity 页面看到 queued/running/succeeded。
3. 制造一个失败任务。
4. 确认错误可见。
5. 点击 retry 后任务重新执行。

### M4：Import Adapters and Parser

目标：把 Markdown、PDF、URL、本地 Git repo 转成统一的解析文本。

职责：

- Markdown adapter：提取正文、heading、line locator。
- PDF adapter：提取文本、页码 locator。
- URL adapter：抓取网页正文、title、URL locator。
- Local Git adapter：读取 README 和基础 repo metadata。
- 输出统一 `ParsedDocument`。

建议文件边界：

- `src-tauri/src/import/adapters/markdown.rs`
- `src-tauri/src/import/adapters/pdf.rs`
- `src-tauri/src/import/adapters/url.rs`
- `src-tauri/src/import/adapters/git.rs`
- `src-tauri/src/import/parser.rs`

输入：

- `SourceDocument`。

输出：

- `ParsedDocument`，包含 title、plain text、metadata、locator hints。

依赖：

- M1。
- M3。

检验标准：

- Markdown 能保留 heading 和行号。
- PDF 能保留页码；扫描 PDF 显示 unsupported 或 empty_content。
- URL 抓取失败写入 network_failed。
- Git repo 至少能读取 README。
- 解析失败不会创建 chunks。
- 自动测试覆盖：四类 adapter 的成功和失败路径。

手动验收：

1. 导入一个 Markdown，确认 source detail 有文本和行号。
2. 导入一个文本 PDF，确认能看到页码。
3. 导入一个公开 URL，确认有标题和正文。
4. 导入一个本地 repo，确认 README 被读取。
5. 导入不支持文件，确认失败原因准确。

### M5：Chunk Store and Source Preview

目标：将解析文本切块并持久化，支持 source preview 和后续引用。

职责：

- 按文档结构切块。
- 保存 chunk text、chunk_index、locator、content_hash。
- 为 UI 提供 source preview。
- 避免重复 chunk。

建议文件边界：

- `src-tauri/src/chunking/mod.rs`
- `src-tauri/src/chunking/markdown.rs`
- `src-tauri/src/chunking/generic.rs`
- `src/ui/components/source-preview/*`

输入：

- `ParsedDocument`。

输出：

- `chunks` 表记录。

依赖：

- M2。
- M4。

检验标准：

- chunk 长度主要落在 500-900 tokens，最大不超过 1200 tokens。
- chunk 保留 locator。
- 同一 source 未变化时重复解析不重复创建 chunks。
- Source preview 能定位并显示 chunk。
- 自动测试覆盖：heading 边界切块、最大长度、content hash 去重、locator 保存。

手动验收：

1. 导入一个多 heading Markdown。
2. 打开 Source detail。
3. 确认 chunks 按段落或 heading 分开。
4. 点击某个 chunk。
5. 确认能看到原文片段和 locator。

### M6：Extraction Pipeline

目标：从 chunks 中抽取项目、技能、人物、时间线、决策、待办和 claims。

职责：

- LLM provider abstraction。
- prompt versioning。
- fact extraction。
- JSON schema validation。
- 抽取失败重试。

建议文件边界：

- `src-tauri/src/llm/provider.rs`
- `src-tauri/src/extraction/pipeline.rs`
- `src-tauri/src/extraction/schema.rs`
- `src-tauri/src/extraction/prompts.rs`

输入：

- chunks。

输出：

- candidate facts。
- extraction metadata。

依赖：

- M3。
- M5。
- M13。

检验标准：

- 每个 fact 必须绑定至少一个 chunk id。
- schema validation 失败时不写入 memory。
- 低置信度 fact 标记为 candidate。
- prompt version 和 model version 被记录。
- 自动测试覆盖：schema 校验、无引用 fact 拒绝、provider 错误、重试。

手动验收：

1. 对一个 README 运行抽取。
2. 确认生成 project、decision、todo 等候选 facts。
3. 打开 fact，确认能看到引用 chunk。
4. 断开 provider 或使用错误 key。
5. 确认任务失败并显示可理解错误。

### M7：Memory Vault and Versioning

目标：把候选 facts 转成可版本化、可追溯的 memories。

职责：

- 创建 memory。
- 绑定 memory_sources。
- 维护 canonical_status。
- 保存 memory_versions。
- 支持用户编辑 canonical fact。

建议文件边界：

- `src-tauri/src/memory/store.rs`
- `src-tauri/src/memory/versioning.rs`
- `src/ui/components/knowledge-card/*`

输入：

- candidate facts。
- 用户确认或编辑操作。

输出：

- `memories`
- `memory_sources`
- `memory_versions`

依赖：

- M2。
- M6。

检验标准：

- memory 没有 source_refs 时不能保存。
- 用户编辑 canonical fact 会创建新 version。
- superseded memory 不被删除。
- knowledge card 展示 statement、sources、versions。
- 自动测试覆盖：创建 memory、无引用拒绝、编辑版本、supersede。

手动验收：

1. 从候选 fact 创建 memory。
2. 打开 knowledge card。
3. 编辑 canonical statement。
4. 查看 versions。
5. 确认旧版本仍可见。

### M8：Freshness and Confidence

目标：为 memories 计算 freshness_score 和 confidence，并解释分数来源。

职责：

- source_recency 计算。
- confirmation_count 计算。
- source_trust 计算。
- user_confirmation 加权。
- conflict_penalty 和 stale_penalty。
- 为 UI/MCP 提供 score explanation。

建议文件边界：

- `src-tauri/src/scoring/freshness.rs`
- `src-tauri/src/scoring/confidence.rs`
- `src-tauri/src/scoring/explanation.rs`

输入：

- memory。
- source metadata。
- conflict 状态。
- 用户确认状态。

输出：

- `freshness_score`
- `confidence`
- score explanation。

依赖：

- M7。

检验标准：

- 新来源、新确认、多来源确认会提高分数。
- superseded 或 unresolved conflict 会降低分数。
- 分数范围稳定在 0 到 1。
- UI 展示更新时间、来源可信度、确认状态和冲突状态。
- 自动测试覆盖：新旧来源、多来源、冲突惩罚、边界值。

手动验收：

1. 创建两条同类 memory，一条来自旧 source，一条来自新 source。
2. 确认新 source freshness 更高。
3. 给其中一条制造 unresolved conflict。
4. 确认分数下降且 UI 有解释。

### M9：Retrieval Engine

目标：提供 UI 和 MCP 共用的可信检索能力。

职责：

- FTS5 全文检索。
- 向量检索。
- hybrid retrieval。
- rerank。
- 返回 citations、warnings、score details。

建议文件边界：

- `src-tauri/src/retrieval/fts.rs`
- `src-tauri/src/retrieval/vector.rs`
- `src-tauri/src/retrieval/rerank.rs`
- `src-tauri/src/retrieval/service.rs`
- `src/ui/routes/search/*`

输入：

- query。
- filters。
- permission scope。

输出：

- ranked memories with citations。

依赖：

- M5。
- M7。
- M8。

检验标准：

- 搜索结果必须包含 quote 和 locator。
- 默认不返回 superseded memory。
- unresolved conflict 结果带 warning。
- freshness 和 confidence 参与排序。
- 自动测试覆盖：关键词命中、语义命中、canonical only、权限过滤、stale 降权。

手动验收：

1. 搜索一个 README 中明确存在的问题。
2. 确认 top result 引用正确 chunk。
3. 把相关 memory 标记 superseded。
4. 再次搜索，确认默认不返回它。
5. 开启 include_non_canonical 后确认可以看到历史事实。

### M10：Conflict Resolver

目标：检测高价值冲突，并让用户选择 canonical fact。

职责：

- 识别状态、日期、数字成果、角色描述冲突。
- 创建 conflict item。
- 展示并排对比。
- 保存用户选择或手写 canonical fact。
- 标记 alternatives 为 superseded。

建议文件边界：

- `src-tauri/src/conflicts/detector.rs`
- `src-tauri/src/conflicts/resolver.rs`
- `src/ui/routes/conflicts/*`

输入：

- memories。
- source metadata。

输出：

- `conflicts`
- canonical memory 更新。
- superseded versions。

依赖：

- M7。
- M8。

检验标准：

- 两条同项目状态 memory 冲突时创建 conflict。
- 用户选择 canonical 后 conflict 变为 resolved。
- 被拒绝 fact 不删除，只标记 superseded。
- 检索默认返回 canonical fact。
- 自动测试覆盖：状态冲突、日期冲突、解决流程、手写 canonical。

手动验收：

1. 导入两个互相冲突的项目状态来源。
2. Conflicts 页面出现一条冲突。
3. 选择较新的事实为 canonical。
4. 搜索项目状态。
5. 确认只返回 canonical fact，并可展开历史版本。

### M11：MCP Server

目标：让外部 AI 工具通过 MCP 调用本地可信上下文。

职责：

- 启动/停止本地 MCP server。
- 管理 client token 和权限 scope。
- 实现 `search_context`、`get_project_summary`、`list_recent_decisions`。
- 记录 MCP call logs。
- 返回 citations、freshness、confidence、warnings。

建议文件边界：

- `src-tauri/src/mcp/server.rs`
- `src-tauri/src/mcp/tools/search_context.rs`
- `src-tauri/src/mcp/tools/get_project_summary.rs`
- `src-tauri/src/mcp/tools/list_recent_decisions.rs`
- `src-tauri/src/mcp/permissions.rs`
- `src/ui/routes/mcp/*`

输入：

- MCP client tool call。

输出：

- MCP tool response。
- `mcp_call_logs`。

依赖：

- M9。
- M10。
- M13。

检验标准：

- 未授权 client 不能读取任何 memory。
- `search_context` 返回 ranked memories 和 citations。
- `get_project_summary` 不使用 unresolved conflict 作为默认事实。
- `list_recent_decisions` 按日期返回 canonical decisions。
- 每次调用写入 call log。
- 自动测试覆盖：未授权、scope 过滤、三个工具返回格式、call log。

手动验收：

1. 启动 MCP server。
2. 用本地 MCP client 调用 `search_context`。
3. 确认返回引用、freshness、confidence。
4. 移除该 client 的 source 权限。
5. 再次调用，确认结果为空或被拒绝。

### M12：Eval Runner

目标：用固定问题集验证检索命中率、引用准确率、过期上下文误命中率和冲突安全性。

职责：

- 管理 eval question set。
- 调用 retrieval engine。
- 计算指标。
- 生成 report。
- 展示 failure cases。

建议文件边界：

- `src-tauri/src/eval/questions.rs`
- `src-tauri/src/eval/runner.rs`
- `src-tauri/src/eval/metrics.rs`
- `src/ui/routes/eval/*`

输入：

- eval question set。
- current vault。

输出：

- eval report JSON。
- Eval UI metrics。

依赖：

- M9。
- M10。

检验标准：

- 每道题记录 query、expected_memory_ids、expected_source_ids。
- report 包含 retrieval hit rate、citation accuracy、stale context miss rate、conflict-safe answer rate。
- failure case 能展示实际返回、期望返回和失败原因。
- 自动测试覆盖：指标计算、空结果、错误引用、stale 命中、冲突命中。

手动验收：

1. 创建 6 个固定问题。
2. 运行 eval。
3. 查看总指标。
4. 人为制造一个错误 expected memory。
5. 确认 failure case 能指出失败原因。

### M13：Security, Secrets and Export

目标：保证本地优先、密钥安全、权限可撤销、vault 可导出。

职责：

- API key 存系统 keychain。
- provider 设置展示数据发送边界。
- MCP token rotate。
- source scope 撤销。
- vault export。
- 删除 vault 或 source-derived memories。

建议文件边界：

- `src-tauri/src/security/keychain.rs`
- `src-tauri/src/security/redaction.rs`
- `src-tauri/src/export/mod.rs`
- `src/ui/routes/settings/*`

输入：

- provider key。
- client token。
- export request。
- revoke request。

输出：

- keychain item。
- updated permissions。
- exported vault archive。

依赖：

- M0。
- M1。
- M2。

检验标准：

- API key 不出现在 SQLite、JSON config、日志和 export 中。
- MCP token rotate 后旧 token 失效。
- 撤销 source scope 后 MCP 无法读取该 source 的 memories。
- vault export 不包含 keychain secrets。
- 自动测试覆盖：secret redaction、token rotate、scope revoke、export manifest。

手动验收：

1. 配置一个 provider key。
2. 搜索 vault 文件和日志，确认 key 不以明文出现。
3. 为 MCP client 生成 token。
4. rotate token。
5. 使用旧 token 调用，确认失败。

## 5. 模块交付物清单

| 模块 | 主要交付物 | 最小可演示结果 |
| --- | --- | --- |
| M0 | 桌面壳、vault 初始化 | 应用打开并创建本地 vault |
| M1 | source registry、权限记录 | 添加/撤销本地资料源 |
| M2 | SQLite schema、migration | 新 vault 自动建表 |
| M3 | job runner、Activity | 后台任务可见、可重试 |
| M4 | adapters、parser | 四类 source 解析成文本 |
| M5 | chunk store、preview | source 可切块、可定位引用 |
| M6 | extraction pipeline | chunks 生成候选 facts |
| M7 | memory store、versions | fact 成为可版本化 memory |
| M8 | scoring | memory 显示 freshness/confidence |
| M9 | retrieval | 搜索返回带引用结果 |
| M10 | conflict resolver | 用户选择 canonical fact |
| M11 | MCP server | 外部 AI 调用本地上下文 |
| M12 | eval runner | 固定问题集输出指标 |
| M13 | secrets、scope、export | 密钥不落盘，权限可撤销 |

## 6. 里程碑验收

### Milestone A：本地 Vault 可用

包含模块：M0、M1、M2、M3。

验收标准：

- 应用可启动。
- 用户可创建 vault。
- source 可注册。
- 后台任务状态可见。
- SQLite schema 可迁移。

### Milestone B：资料进入系统

包含模块：M4、M5。

验收标准：

- Markdown、PDF、URL、本地 Git repo 可导入。
- source detail 可查看 chunks。
- 每个 chunk 有 locator 和 content hash。
- 解析失败有明确错误。

### Milestone C：Memory Vault 成型

包含模块：M6、M7、M8。

验收标准：

- 可从 chunks 抽取候选 facts。
- memory 必须带 source refs。
- knowledge card 显示引用、版本、freshness、confidence。
- 用户编辑会创建版本历史。

### Milestone D：可信检索与冲突处理

包含模块：M9、M10。

验收标准：

- 搜索返回带引用、分数和 warning 的结果。
- superseded memory 默认不返回。
- 冲突事实可进入 resolver。
- 用户选择 canonical 后检索结果更新。

### Milestone E：AI 工具可调用

包含模块：M11、M13。

验收标准：

- MCP server 可启动。
- 未授权 client 无法读取 memory。
- 三个 MCP tools 可返回结构化结果。
- call log 可见。
- key 和 token 不明文落盘。

### Milestone F：Eval 证明质量

包含模块：M12。

验收标准：

- 固定问题集可运行。
- report 包含四个核心指标。
- failure case 可定位到错误 source 或错误 memory。
- 调整 freshness 或 rerank 后，指标变化可对比。

## 7. 最小端到端验收脚本

完成 MVP 后，用下面流程验收整个产品闭环：

1. 创建新 vault。
2. 授权一个包含 Markdown README 的项目目录。
3. 导入一个 PDF 简历。
4. 导入一个项目 URL。
5. 导入一个本地 Git repo。
6. 等待 parse、chunk、extract、index jobs 全部成功。
7. 搜索“这个项目为什么选择本地优先”。
8. 确认 top result 有 statement、quote、locator、freshness、confidence。
9. 制造两条项目状态冲突 facts。
10. 在 Conflict resolver 中选择 canonical fact。
11. 启动 MCP server。
12. 用 MCP client 调用 `get_project_summary`。
13. 确认返回结果带 citations，且不使用 superseded fact。
14. 运行 Eval。
15. 确认 report 展示 retrieval hit rate、citation accuracy、stale context miss rate、conflict-safe answer rate。

端到端通过标准：

- 全流程不需要手动改数据库。
- 失败任务能在 Activity 中看到并重试。
- 任意 MCP 返回的事实都能追溯到 source chunk。
- 被撤销权限的 source 不会出现在 MCP 返回中。
- eval failure case 能解释失败原因，而不是只显示分数。
