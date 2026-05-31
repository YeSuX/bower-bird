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

### 8.2 AI 参与的产品状态

AI 不是一条独立流程，而是嵌入每个高认知负担节点的协作层。为了避免用户把 AI 输出误认为系统事实，所有 AI 参与都应落到明确状态里：

| AI 输出状态 | 含义 | 可以出现的位置 | 后续动作 |
| --- | --- | --- | --- |
| suggestion | AI 给出的解释、风险提示或下一步建议，不写入 memory | Search、Knowledge Card、MCP、Eval | 用户采纳、忽略或转为任务 |
| candidate | AI 基于 source refs 生成的候选 memory 或候选修正 | Extract、Vault | 用户接受、编辑或拒绝 |
| draft resolution | AI 起草的冲突合并事实或 supersede 理由 | Conflicts | 用户确认后写入 canonical / superseded |
| review note | AI 对证据链、检索结果或 eval failure 的审阅记录 | Search、Vault、Eval、Activity | 写入 job log，作为后续改进依据 |
| blocked | AI 无法给出可信输出，因为缺少来源、权限或证据不足 | Extract、Conflicts、MCP | 提示用户补充 source、授权或人工判断 |

每个 AI 结果都需要展示三件事：

1. **输入范围**：AI 读了哪些 sources、chunks、memories 或 eval cases。
2. **证据强度**：输出是否有 quote、locator、freshness 和 confidence 支撑。
3. **用户控制点**：用户下一步是接受、编辑、拒绝、重新运行，还是补充来源。

### 8.3 AI 参与的默认文案

产品中不建议使用笼统的“Ask AI”入口。AI 行动应该和用户任务绑定，按钮和状态文案可以按以下方式命名：

| 场景 | 推荐入口 | 结果状态文案 |
| --- | --- | --- |
| 导入后信息太长 | AI 深度抽取 | 生成候选 memories，等待你审阅 |
| 搜索结果不确定 | AI 检查结果 | 发现可能遗漏或弱引用的 memory |
| 知识卡片证据弱 | AI 审阅证据链 | 这条 statement 缺少直接 quote |
| 冲突难以判断 | AI 建议 canonical | 已起草合并事实，需你确认 |
| MCP scope 风险不清楚 | AI 检查授权范围 | 发现该 client 可读取敏感 source |
| Eval 失败 | AI 分析失败案例 | 建议补充 source、调整抽取或处理冲突 |

## 9. 体验风险与改进方向

这一节不只记录风险，也定义下一轮原型需要补齐的体验闭环。每个风险都应被拆成用户感知、AI 参与、产品改进和验收信号，避免停留在“以后优化”的描述。

### 9.1 风险：首次启动后用户不知道下一步

**用户感知**：创建 vault 后直接进入 App Shell，用户知道本地空间已经创建，但不知道应该先导入资料、先配置 MCP，还是先运行示例问题。

**AI 参与**：AI 不应该在空 vault 阶段主动生成内容。它可以作为 onboarding 辅助，基于用户选择的目标推荐下一步，例如“准备作品集”“让 Cursor 读取项目背景”“清理旧简历冲突”。

**改进方向**：

1. 增加 onboarding checklist：创建 vault、导入第一个 source、完成 parse/extract、审阅第一条 memory、配置第一个 MCP client、运行一次 eval。
2. 在空状态中展示按目标分组的导入建议，而不是只显示空列表。
3. 每一步完成后给出唯一的下一步主行动，减少用户在 Sources、Vault、MCP、Eval 之间来回猜。

**验收信号**：新用户可以在 10 分钟内从空 vault 得到第一条带引用的 canonical memory，并知道如何把它授权给外部 AI。

### 9.2 风险：导入后任务链条太手动

**用户感知**：用户导入资料后还要理解 Parse、Extract、Review、Conflict detection 的顺序。显式按钮适合调试，但普通用户会把它理解成“系统还没开始处理”。

**AI 参与**：AI 深度抽取只在规则抽取完成后触发，并且默认生成 candidate，不自动写入 canonical。AI 可以解释“为什么建议继续深度抽取”，例如规则只抽到标题和日期、没有发现决策或成果。

**改进方向**：

1. 导入成功后自动排队 parse、规则抽取和基础冲突检测。
2. 在 Activity 中展示完整 job chain：registered -> parsed -> rule extracted -> AI candidates ready -> review needed。
3. Source detail 中保留手动重跑入口，用于调试或修复失败 source。
4. 当 AI 抽取失败或证据不足时，把失败原因写成用户可操作的提示，例如“这个 PDF 没有可读取文本，请换用 OCR 版本”。

**验收信号**：用户导入资料后不需要记住处理顺序，也能看到每个 source 当前卡在哪一步，以及是否值得运行 AI 深度抽取。

### 9.3 风险：AI 候选记忆可能制造不信任

**用户感知**：如果 AI 生成的候选 memory 看起来像正式事实，用户会担心系统在替自己做判断；如果 AI 候选太多，又会造成审阅负担。

**AI 参与**：AI 负责补充语义候选、合并分散证据和改写 statement，但每条候选必须带来源、quote、locator、confidence 和生成原因。没有直接证据的输出只能作为 suggestion，不能进入 review 队列。

**改进方向**：

1. Candidate card 明确显示生成方式：rule、AI、user edit。
2. AI 候选默认按“证据强”“可能有价值”“需要补来源”分组，而不是按生成时间平铺。
3. 接受候选时必须写入 memory version；编辑候选时保留原始 AI draft 作为版本记录。
4. 批量接受只允许用于证据强、低风险类型，例如显式链接、显式 TODO 和标题类事实。

**验收信号**：用户能一眼区分 AI 建议和 canonical fact，并能解释为什么某条 AI 候选值得接受或拒绝。

### 9.4 风险：搜索结果缺少“为什么可信”的解释

**用户感知**：Search 如果只返回 statement 和分数，会退化成普通笔记搜索。用户真正需要判断的是外部 AI 能不能拿这些结果回答问题。

**AI 参与**：AI 可以审阅搜索结果完整性，解释命中原因、指出遗漏 memory、标注弱引用，并建议 query rewrite 或补充 source。AI 不应该替代检索排序，也不应该隐藏原始 ranking。

**改进方向**：

1. 搜索结果默认展示 citation、locator、freshness、confidence、canonical status 和命中理由。
2. 增加“AI 检查结果”入口，只分析当前 query 和返回结果，不扩大读取范围。
3. AI 审阅结果写入 review note，并明确标注“建议补充 source”“建议降权”“建议进入 conflict queue”。
4. 对外部 MCP 返回的上下文使用同一套解释字段，保证 UI 搜索和 AI tool 调用口径一致。

**验收信号**：用户看到搜索结果后，可以判断答案是否足够给外部 AI 使用，而不是只能重新打开原文自己核对。

### 9.5 风险：冲突治理没有保存闭环

**用户感知**：用户看到 merged canonical fact 输入框时，会自然期待它保存为新的 canonical memory。如果手写合并或 AI 草稿只停留在界面上，用户会怀疑冲突是否真正解决。

**AI 参与**：AI 可以对比候选事实、来源时间、quote 支撑强度和 freshness，起草 merged canonical fact，并解释 supersede 关系。AI 不能自动 resolve conflict。

**改进方向**：

1. Resolver 支持三种明确动作：选择已有 fact、保存手写 merged fact、保存 AI draft 后再编辑。
2. 保存 merged fact 时继承相关 source refs，并要求用户确认哪些 quote 支撑最终 statement。
3. resolved conflict 写入 resolution note，记录用户选择、AI 建议、superseded memory ids 和时间。
4. Search 和 MCP 默认排除 unresolved conflict，并对被 superseded 的 facts 返回替代提示。

**验收信号**：冲突解决后，用户可以在 Vault 看到新的 canonical memory、版本记录、source refs 和 superseded 链路。

### 9.6 风险：MCP 授权范围不透明

**用户感知**：用户配置外部 AI client 时，最担心的不是 token 怎么填，而是“这个 AI 到底能读什么”。如果 scope 只是 source checkbox，风险感知不够具体。

**AI 参与**：AI 可以帮助解释授权范围和潜在敏感内容，例如提示某个 client scope 包含简历 PDF、私有 repo 或未解决冲突。AI 只能基于当前 scope 做风险解释，不能扩大权限。

**改进方向**：

1. MCP 页提供 client scope preview：这个 client 可读取的 projects、sources、memory types、stale policy 和 conflict policy。
2. rotate token 后只展示一次 token，并明确下一步配置入口和撤销方式。
3. 增加 MCP call log，让用户看到外部 AI 何时调用了哪个 tool、query 是什么、返回了哪些 memory ids。
4. 对高风险 scope 提供“AI 检查授权范围”，输出 suggestion，而不是自动改权限。

**验收信号**：用户授权 Cursor、Claude Desktop 或 ChatGPT MCP 前，能清楚知道该 client 可以读哪些上下文、不能读哪些上下文，以及如何撤销。

### 9.7 风险：Eval 像开发者调试页

**用户感知**：Eval 是 Bowerbird 的差异化能力，但指标名如果只面向工程实现，普通用户会不知道它和自己的 AI 使用有什么关系。

**AI 参与**：AI 可以分析失败案例，把指标失败翻译成可执行修复建议，例如补充 source、重新抽取、降低旧 memory 权重、处理冲突或调整 MCP scope。

**改进方向**：

1. Eval 首页用一句话解释目标：验证外部 AI 现在能否可靠理解这个 vault。
2. 每个指标都绑定用户含义：命中率代表能否找到事实，引用准确率代表能否证明事实，冲突安全率代表不会输出被否定的旧事实。
3. Failure case 直接链接到相关 source、memory、conflict 或 query。
4. 增加“AI 分析失败案例”，输出按优先级排序的修复建议，并允许用户把建议转为 Activity task。

**验收信号**：用户不需要懂检索评测，也能从 eval report 知道下一步应该补资料、改 memory、处理冲突还是收窄授权范围。

### 9.8 风险：AI 入口过多导致失控感

**用户感知**：如果每个页面都出现泛化 AI 按钮，用户会觉得 Bowerbird 又变成一个黑盒 AI 工具，削弱 local-first、可审计和用户确认的产品心智。

**AI 参与**：AI 入口必须是任务型、可撤销、可追踪的协作动作。每次 AI 运行都要说明输入范围、输出类型、写入位置和用户确认点。

**改进方向**：

1. 统一 AI action 组件：动作名、输入范围、预计输出、权限提示、运行状态和结果审阅。
2. 禁用泛化入口文案，例如“Ask AI”“Auto fix everything”。
3. 所有 AI 输出落到 suggestion、candidate、draft resolution 或 review note，不直接改变 canonical 状态。
4. Activity 中保留 AI job log，用户可以查看、重跑或删除 AI 结果。

**验收信号**：AI 让用户更快完成抽取、审阅、冲突和 eval 修复，但用户始终知道 AI 读了什么、写了什么、哪些内容还需要自己确认。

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
