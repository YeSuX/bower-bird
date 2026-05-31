# Bowerbird 用户旅程

## 1. 文档目的

本文梳理 Bowerbird 从首次启动到外部 AI 调用上下文的完整用户旅程。它面向产品设计、原型实现和作品集讲述，重点回答三个问题：

1. 用户为什么进入 Bowerbird。
2. 用户如何把散乱资料变成可信 Memory Vault。
3. 用户如何把经过治理的上下文授权给外部 AI 工具。

## 2. 旅程概览

Bowerbird 的核心旅程不是传统知识库的“写笔记、搜笔记”，而是个人项目上下文供应链：

```mermaid
flowchart LR
  A["Create local vault"] --> B["Import sources"]
  B --> C["Parse and chunk"]
  C --> D["Rule-based extraction"]
  D --> E["AI-assisted extraction"]
  E --> F["Review search and cards"]
  F --> G["AI-assisted review"]
  G --> H["Resolve conflicts"]
  H --> I["Authorize MCP clients"]
  I --> J["AI tools query context"]
  J --> K["Run eval and improve"]
```

用户完成这条链路后，Bowerbird 才真正产生价值：外部 AI 不再依赖用户临时复制粘贴资料，而是通过受控 MCP 工具读取带来源、带新鲜度、带权限边界的项目记忆。

Bowerbird 的 AI 使用方式分两层：

1. 产品内部先用规则工程完成稳定、可复现、可审计的基础处理，例如 source 登记、chunk locator、hash、规则抽取、状态检测和简单冲突发现。
2. 复杂语义任务再交给 AI 协作完成。MVP 中 AI 可以通过终端调用 Codex 操作本地 vault、读取 chunks、生成候选 memories、审阅知识卡片、辅助冲突判断和提出修正建议。

## 3. 目标用户与核心动机

### 3.1 核心用户

- 独立开发者。
- 设计工程师。
- 研究型创作者。
- 求职者。
- 开源维护者。

这些用户通常有多个长期项目，资料散落在本地文件、README、简历、作品集、issue、网页和旧笔记里。他们使用 AI 工具时遇到的主要问题不是“AI 不够聪明”，而是“AI 拿到的上下文不完整、不新、不可信”。

### 3.2 用户动机

1. 准备作品集或简历时，希望稳定复用项目事实、时间线、技术栈和成果描述。
2. 使用 Cursor、Claude Desktop、ChatGPT MCP 等 AI 工具时，希望 AI 能准确理解项目背景。
3. 担心旧简历、旧 README、旧 issue 与当前项目状态冲突。
4. 希望敏感资料留在本机，只授权必要来源给特定 AI client。

## 4. 端到端用户流程图

```mermaid
flowchart TD
  A["首次打开 Bowerbird"] --> B{"是否有可用 vault"}

  B -->|无 vault| C["选择本地目录并创建 vault"]
  B -->|vault 可用| D["进入 App Shell"]
  B -->|vault 不可用| R["恢复页：解释原因并要求重新选择"]

  C --> D
  D --> E["Sources：导入 Markdown / PDF / URL / Git repo"]
  E --> F["授予本地路径权限或登记 URL"]
  F --> G["Parse：读取原文并切块，保留 locator"]
  G --> H["规则工程抽取：生成基础候选 memories"]
  H --> AI1{"是否需要 AI 深度抽取"}
  AI1 -->|是| AI2["终端 Codex 读取 chunks，补充实体、事实、决策、待办和引用"]
  AI1 -->|否| I["进入 review 队列"]
  AI2 --> I

  I --> J["Vault：按项目、决策、技能、人物、时间线、待办查看知识卡片"]
  I --> K["Search：按 query 检索 canonical memories"]

  J --> L{"是否需要 AI 辅助审阅"}
  K --> L
  L -->|是| M["终端 Codex 检查证据链、补充摘要、标注疑点"]
  L -->|否| N{"是否发现冲突、过期或低置信度事实"}
  M --> N

  N -->|有| O["Conflicts：并排查看事实、来源、时间和分数"]
  O --> P{"是否需要 AI 辅助冲突处理"}
  P -->|是| Q["终端 Codex 对比来源并建议 canonical 或 merged fact"]
  P -->|否| R["用户直接选择 canonical"]
  Q --> S["用户确认 canonical 或编辑 merged fact"]
  R --> S
  S --> T["其他候选标记为 superseded"]

  N -->|无| U["MCP：选择 client、scope、token 和策略"]
  T --> U

  U --> V["外部 AI 调用 search_context / get_project_summary / list_recent_decisions"]
  V --> W["返回带 citations、freshness、confidence 的上下文"]
  W --> X["Eval：运行固定问题集，验证检索质量"]
  X --> Y{"是否需要 AI 分析失败案例"}
  Y -->|是| Z["终端 Codex 分析失败原因并建议规则/抽取/冲突修正"]
  Y -->|否| E
  Z --> E
```

## 5. 旅程阶段拆解

### 5.1 阶段一：首次启动与创建 vault

**用户目标**：建立一个本地可信空间，明确资料默认保存在本机。

**触发场景**：

- 用户第一次安装 Bowerbird。
- 用户希望为自己的项目资料创建独立 vault。
- 上次打开的 vault 不可用，需要恢复或重新选择。

**关键动作**：

1. 应用检查最近打开的 vault 和 manifest。
2. 如果没有可用 vault，引导用户选择本地目录。
3. 系统初始化 manifest、SQLite 数据库、索引目录和配置。
4. 创建成功后进入 App Shell。

**产品反馈**：

- 明确显示 vault 路径。
- 显示 schema version 和 vault ready 状态。
- 出错时解释是路径丢失、权限不足还是 manifest 无效。

**用户心理**：确认“这是我的本地资料库，不是上传到云端的黑盒”。

### 5.2 阶段二：导入资料源

**用户目标**：把散落的项目证据统一登记进系统。

**支持来源**：

- Markdown：项目笔记、README、作品集草稿、会议记录。
- PDF：简历、作品集 PDF、论文或报告。
- URL：公开网页、文章、项目说明页。
- Git repo：本地仓库 README 和基础元数据。

**关键动作**：

1. 用户在 Sources 页选择文件、目录、Git repo 或输入 URL。
2. 本地文件和目录触发系统权限授权。
3. 系统生成 source record，记录类型、URI、标题、hash、导入时间、更新时间和状态。
4. Source 列表展示导入状态、chunk 数量、更新时间和 MCP scope 状态。

**产品反馈**：

- 导入成功数量。
- 解析失败数量。
- 权限状态。
- source 是否 changed、failed 或 permission revoked。

**失败状态**：

- 文件不存在。
- 目录未授权。
- Git repo 无效。
- URL 格式错误。
- source 类型暂不支持。

### 5.3 阶段三：解析、切块与抽取

**用户目标**：把原文转成可追溯的结构化记忆。

**关键动作**：

1. 用户点击 Parse。
2. 系统读取 source 原文，按格式解析为 chunks。
3. 每个 chunk 保存 locator，例如行号、页码、URL 或 README 路径。
4. 用户点击 Extract。
5. 系统先用规则工程从 chunks 中抽取基础 memory，例如标题、状态、显式日期、TODO、决策关键词、链接和可定位 quote。
6. 如果规则抽取不足，用户可以触发 AI 深度抽取。AI 通过终端使用 Codex 读取本地 chunks 和 source refs，补充 project、decision、claim、todo、skill、timeline 等候选 memories。
7. AI 生成的内容必须回写为候选 memory，而不是直接覆盖 canonical memory。
8. 每条 memory 关联 source refs、quote、confidence、freshness score、生成方式和版本记录。

**产品反馈**：

- Preview 展示 chunk 文本和 locator。
- Extracted memories 展示类型、状态和 confidence。
- 标明 memory 来自规则抽取、AI 抽取还是用户编辑。
- Activity 展示后台 job 状态、失败原因和重试入口。

**设计原则**：

规则工程是可信底座，AI 是语义增强层。抽取结果不应该被包装成“AI 已经全懂了”。用户必须能看到每条记忆来自哪段原文、由什么方式生成，以及为什么它当前可信。

**AI 适用点**：

- 从长文档中提炼项目目标、角色、成果和技术栈。
- 从 README、issue、作品集草稿中抽取隐含决策和理由。
- 将分散 chunks 合并为更完整的候选 memory。
- 给候选 memory 补充更好的 statement 文案，但必须保留 quote 和 locator。
- 发现规则抽取漏掉的低频实体、时间线事件和开放问题。

### 5.4 阶段四：搜索与知识卡片审阅

**用户目标**：查询项目上下文，并判断结果是否可信。

**典型问题**：

- 为什么这个项目选择 local-first？
- 当前项目状态是什么？
- MVP 暴露了哪些 MCP 工具？
- 哪些资料类型可以导入？
- README 和简历冲突时怎么办？

**关键动作**：

1. 用户在 Search 输入自然语言问题。
2. 系统检索 memories，默认只返回 canonical。
3. 结果按关键词命中、freshness、confidence 和 canonical status 排序。
4. 用户打开结果或进入 Vault 查看知识卡片。
5. 知识卡片展示 statement、evidence、versions、freshness、confidence 和 source trust。
6. 如果用户不确定搜索结果是否完整，可以让终端 Codex 审阅当前结果、关联 source refs，并建议需要补充或降权的 memory。

**产品反馈**：

- Memory statement。
- 类型标签。
- 是否 canonical。
- 引用片段和 locator。
- Freshness score。
- Confidence。
- 命中理由。

**用户判断标准**：

用户不只需要看到“答案是什么”，还要看到“系统为什么相信这个答案”。

**AI 适用点**：

- 解释搜索结果为什么命中或为什么漏掉目标 memory。
- 对知识卡片做证据链审阅，检查 statement 是否被 quote 充分支持。
- 帮用户把过长或不清晰的 statement 改写成更稳定的 canonical 候选。
- 在多个相关 memories 之间生成项目摘要、时间线摘要和决策摘要。
- 标注可能过期、来源弱或应该进入冲突队列的事实。

### 5.5 阶段五：冲突治理

**用户目标**：避免外部 AI 使用过期或互相矛盾的事实。

**冲突来源**：

- 旧简历说项目仍是 idea draft，新 README 说已经进入 MVP build。
- 旧作品集强调 hosted sync，新产品定义强调 local-first。
- 某个 PDF 默认可给 MCP 读取，但当前策略要求显式授权。

**关键动作**：

1. 用户进入 Conflicts 页。
2. 系统展示 open conflicts。
3. 用户查看候选 facts、source refs、更新时间和 freshness。
4. 用户可以让终端 Codex 对比候选 facts、来源时间、quote 支撑强度和 freshness，生成 canonical 建议或 merged fact 草稿。
5. 用户选择推荐事实、手动选择另一条事实，或编辑 AI 生成的 merged canonical fact。
6. 系统把 canonical memory 标记为 canonical，把其他候选标记为 superseded。
7. 后续 Search 和 MCP 默认返回 canonical fact。

**产品反馈**：

- Open / resolved 状态。
- 候选数量。
- 推荐 canonical fact。
- superseded memory ids。
- resolution note。

**设计原则**：

冲突处理必须让用户看到原文证据，不只显示 AI 总结。AI 可以提出建议，但 canonical 决策必须由用户确认。Bowerbird 的信任来自可审计，而不是自动合并。

**AI 适用点**：

- 对比两个事实是否真的冲突，还是粒度不同。
- 判断哪个来源更新、更权威、更接近项目当前状态。
- 起草 merged canonical fact。
- 解释为什么某条事实应该 supersede 另一条。
- 根据冲突结果建议更新简历、README 或作品集中的旧描述。

### 5.6 阶段六：MCP 授权与外部 AI 调用

**用户目标**：把治理后的上下文授权给外部 AI 工具，而不是把整个资料库暴露出去。

**关键动作**：

1. 用户进入 MCP 页。
2. 启动或停止本地 MCP server。
3. 为 Cursor、Claude Desktop 或其他 client rotate token。
4. 勾选允许该 client 访问的 sources。
5. 设置是否允许 stale memories 和 unresolved conflicts。
6. 把 client config 配置到外部 AI 工具。
7. 外部 AI 调用 MCP tool 获取上下文。

**MVP 工具**：

- `search_context`：按 query 检索带引用 memories。
- `get_project_summary`：返回项目 overview、决策、待办和 citations。
- `list_recent_decisions`：返回近期 canonical decisions。

**产品反馈**：

- MCP server 状态。
- 本地 endpoint。
- authorized clients 数量。
- scoped sources 数量。
- token 一次性展示。
- tool 参数示例。
- MCP call log。

**权限原则**：

默认不返回未授权来源。外部 AI 只能看到该 client scope 内的 memory。

### 5.7 阶段七：Eval 验证与迭代

**用户目标**：验证当前 vault 是否能稳定回答关键问题。

**关键动作**：

1. 用户进入 Eval 页。
2. 运行固定问题集。
3. 系统调用同一套检索引擎。
4. 生成 eval report。
5. 用户查看命中率、引用准确率、过期上下文误命中率和冲突安全率。
6. 用户根据失败案例回到 Sources、Conflicts 或检索权重策略继续改进。

**核心指标**：

- Retrieval hit rate。
- Citation accuracy。
- Stale context miss rate。
- Conflict-safe answer rate。

**设计意义**：

Eval 把“AI 上下文是否可靠”从主观感觉变成可观察指标，是 Bowerbird 区别于普通笔记工具的重要页面。

## 6. 当前实现中的主路径

```mermaid
sequenceDiagram
  participant U as User
  participant UI as React App
  participant T as Tauri Commands
  participant DB as Local Vault DB
  participant C as MCP Client

  U->>UI: Open app
  UI->>T: get_app_boot_state
  T->>DB: Check config and vault manifest
  T-->>UI: needs_onboarding / vault_ready / vault_unavailable

  U->>UI: Create or switch vault
  UI->>T: pick_vault_directory / create_vault / open_existing_vault
  T->>DB: Initialize vault database

  U->>UI: Add source
  UI->>T: add_local_source / add_url_source
  T->>DB: Upsert source and permission

  U->>UI: Parse source
  UI->>T: parse_source
  T->>DB: Replace chunks

  U->>UI: Extract memories
  UI->>T: extract_memories
  T->>DB: Upsert memories, versions and source refs

  U->>UI: Search
  UI->>T: search_memories_command
  T->>DB: Return ranked canonical memories

  U->>UI: Resolve conflict
  UI->>T: resolve_conflict_command
  T->>DB: Mark canonical and superseded memories

  U->>UI: Configure MCP scope
  UI->>T: rotate_mcp_client_token / update_mcp_client_scope
  T->>DB: Save client token hash and source scope

  C->>T: mcp_get_project_summary
  T->>DB: Search authorized memories
  T-->>C: Return cited context
```

## 7. 页面与用户任务映射

| 页面 | 用户任务 | 关键对象 | 主要状态 |
| --- | --- | --- | --- |
| Onboarding | 创建本地 vault | VaultInfo, manifest, app config | loading, needs_onboarding, vault_ready, vault_unavailable |
| Sources | 导入、解析、规则抽取和 AI 深度抽取资料 | SourceRecord, ChunkRecord, JobRecord | registered, changed, failed, permission_revoked |
| Search | 查询上下文，并可让 AI 审阅结果完整性 | MemorySearchResult | loading, ready, failed, canonical only |
| Vault | 审阅和管理知识卡片，并可让 AI 检查证据链 | MemoryRecord, memory_versions, source_refs | canonical, candidate, superseded |
| Conflicts | 选择 canonical fact，并可让 AI 起草 merged fact | ConflictRecord | open, resolved |
| MCP | 授权外部 AI 工具和终端 Codex 使用受控上下文 | McpClientConfig, source scope, token | running, stopped, active, disabled |
| Activity | 观察后台任务和调用记录 | jobs, mcp_call_logs | queued, running, succeeded, failed |
| Eval | 验证检索质量，并可让 AI 分析失败案例 | EvalReport, EvalQuestionSet | idle, running, failed |

## 8. AI 参与边界

Bowerbird 中适合使用 AI 的地方都可以提供 AI 协作入口，但需要遵守明确边界：

1. **规则先行**：凡是可以确定性完成的事情先用规则工程，例如格式识别、文件 hash、locator、显式标题、显式日期、TODO 标记、权限过滤和 canonical 状态过滤。
2. **AI 生成候选，不直接定稿**：AI 可以生成候选 memories、merged fact、摘要和失败分析，但不应绕过用户确认直接覆盖 canonical memory。
3. **AI 必须保留来源**：AI 输出的每条 memory 都必须绑定 source refs、quote 和 locator。没有来源的内容只能作为 note 或 suggestion，不能进入 canonical vault。
4. **Codex 作为本地操作者**：MVP 中 AI 通过终端使用 Codex 操作本地 vault，读取 chunks、运行脚本、生成 JSON 候选和给出修正建议。这样能保持本地优先和可审计。
5. **权限同样适用于 AI**：Codex 或其他 AI client 只能读取用户授权的 source scope。敏感 PDF、简历或私有 repo 需要显式授权。
6. **AI 审阅也要可追踪**：AI 对搜索结果、知识卡片、冲突和 eval failure 的建议应写入 job log 或 review note，方便用户回看。

### 8.1 推荐的 AI 协作节点

| 流程节点 | 规则工程负责 | AI / Codex 适合负责 | 用户最终动作 |
| --- | --- | --- | --- |
| Parse | 读取文件、拆 chunk、生成 locator | 发现解析质量问题，建议更好的 chunk 边界 | 确认是否重新解析 |
| Extract | 抽取显式结构和关键词 facts | 深度语义抽取、补充隐含决策、整理候选 memories | 接受、编辑或拒绝候选 |
| Search | 检索、排序、canonical 过滤 | 解释结果、发现遗漏、建议 query 或权重调整 | 决定是否补充 memory |
| Knowledge Card | 展示 evidence、versions、score | 审阅证据链、改写 statement、发现弱引用 | 保存编辑或标记 outdated |
| Conflicts | 检测明显状态冲突 | 对比来源、起草 merged canonical fact、解释 supersede 关系 | 确认 canonical |
| MCP | 权限过滤、token、scope、工具调用 | 帮用户生成 client config、解释 scope 风险 | 授权 client |
| Eval | 计算指标、输出 failure cases | 分析失败原因，建议规则、抽取或冲突修正 | 选择下一步修复 |

## 9. 体验风险与改进方向

### 9.1 首次启动路径还不够连续

产品原型中的首次启动是三步：选择 vault、授权资料源、配置 MCP client。当前主路径更偏“创建 vault 后进入主界面”，后续动作分散在 Sources 和 MCP。后续可以增加 onboarding checklist，让用户知道下一步该导入资料、解析抽取还是配置 MCP。

### 9.2 导入后需要更自动化的后台任务

当前 Parse 和 Extract 作为显式按钮适合 MVP 调试，但普通用户会期待导入后自动排队。建议后续让导入自动触发 parse、规则抽取、AI 深度抽取建议和 conflict detection，并把所有任务集中到 Activity。

### 9.3 Conflict resolver 的手写合并需要闭环

用户看到 merged canonical fact 输入框时，会自然期待它保存为新的 canonical memory。后续需要补齐手写 fact 和 AI 草稿 fact 的保存、版本记录和 source refs 继承策略。

### 9.4 Eval 需要更强的产品解释

Eval 是 Bowerbird 的差异化能力，但对普通用户可能像开发者调试页。建议在 Eval 页中把指标解释为“你的 AI 工具现在能否可靠理解这个 vault”，并把失败案例直接链接回 source、memory、conflict 或 Codex 修复建议。

### 9.5 AI 入口需要避免失控感

如果每个页面都出现 AI 按钮，用户会担心系统不可控。建议把 AI 入口设计为明确任务按钮，例如“AI 深度抽取”“AI 审阅证据链”“AI 建议 canonical”“AI 分析失败案例”，并在结果里始终展示来源和确认动作。

## 10. 作品集讲述脚本

1. 从空 vault 开始，强调资料默认留在本机。
2. 导入 README、产品定义、简历 PDF 和一个 Git repo。
3. 展示 source registry：每个资料都有类型、路径、更新时间和权限状态。
4. 点击 Parse，展示 chunk 和 locator。
5. 点击 Extract，先展示规则抽取出的基础 memories。
6. 触发终端 Codex 深度抽取，展示 AI 如何基于 chunks 补充候选 memories 且保留 source refs。
7. 搜索“为什么选择 local-first”，打开知识卡片查看 quote 和 source ref。
8. 让 Codex 审阅知识卡片证据链，标注是否需要补充或降权。
9. 制造或展示项目状态冲突：旧简历说 idea draft，新 README 说 MVP build。
10. 在 Conflicts 中让 Codex 建议 canonical 或 merged fact，用户确认后保存。
11. 在 MCP 页只授权部分 sources 给 Cursor，并 rotate token。
12. 展示外部 AI 通过 `get_project_summary` 获得带 citations 的上下文。
13. 运行 Eval，展示命中率、失败案例和 Codex 对失败原因的分析。

## 11. 一句话总结

Bowerbird 的用户旅程是：创建本地 vault，导入项目证据，先用规则工程解析抽取成带来源的 memories，再用终端 Codex 做语义增强、知识卡片审阅、冲突建议和 eval 失败分析，用户确认后按 source scope 授权 MCP client，最后用 Eval 验证这套上下文是否可靠。
