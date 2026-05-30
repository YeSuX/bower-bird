# Bowerbird 桌面 MVP 原型

## 1. MVP 目标

MVP 要让用户完成一个闭环：

1. 导入一组个人项目资料。
2. 系统解析、切块、抽取结构化记忆。
3. 用户查看搜索结果、知识卡片和来源。
4. 用户处理过期或冲突事实。
5. 外部 AI 通过 MCP 获取带引用的项目上下文。
6. 用户在 Eval 页验证检索质量。

MVP 按桌面应用设计：用户安装 Bowerbird 后，在本机选择资料源，应用在本地维护 Memory Vault、索引和 MCP server。UI 可以用 Web 技术实现，但产品体验是桌面端。

## 2. 信息架构

```text
Bowerbird
├── Sources
│   ├── Import
│   ├── Local permissions
│   ├── Source detail
│   └── Parse logs
├── Search
│   ├── Results
│   ├── Filters
│   └── Source preview
├── Memory Vault
│   ├── Projects
│   ├── Skills
│   ├── People
│   ├── Timeline
│   ├── Decisions
│   └── Todos
├── Conflicts
│   ├── Conflict queue
│   └── Resolver detail
├── MCP
│   ├── Tools
│   ├── Permissions
│   ├── Connected clients
│   └── Usage examples
├── Activity
│   ├── Background jobs
│   └── MCP call logs
└── Eval
    ├── Question set
    ├── Run results
    └── Failure cases
```

## 3. 主导航

左侧导航：

- Sources
- Search
- Vault
- Conflicts
- MCP
- Eval

顶部栏：

- 当前 vault 名称。
- 全局搜索入口。
- 最近导入状态。
- MCP server 状态。
- 后台任务状态。

桌面窗口结构：

- 主窗口：Sources、Search、Vault、Conflicts、MCP、Eval。
- 菜单栏：Open Vault、Import Folder、Start/Stop MCP Server、Export Vault。
- 系统托盘或菜单栏状态：显示后台解析、索引和 MCP 运行状态。
- 首次启动向导：选择 vault 目录、授权资料目录、配置 MCP client。

## 4. 关键流程

### 4.1 导入资料

```mermaid
sequenceDiagram
  participant U as User
  participant UI as Desktop UI
  participant FS as Local File Access
  participant P as Parser
  participant E as Extractor
  participant V as Memory Vault
  U->>UI: Add Markdown, PDF, URL, Git repo
  UI->>FS: Request file or folder permission
  FS->>P: Read selected sources
  P->>P: Normalize and chunk
  P->>E: Send chunks with metadata
  E->>V: Create candidate memories
  V->>V: Index text and embeddings
  V->>UI: Show import result and issues
```

导入结果页面显示：

- 导入成功数量。
- 解析失败数量。
- 新增候选 facts。
- 检测到的冲突。
- 需要用户确认的低置信度 facts。

### 4.2 查询上下文

```mermaid
flowchart TD
  A["User searches: Why did I choose local-first?"] --> B["Hybrid retrieval"]
  B --> C["Rank by semantic match, source trust, freshness"]
  C --> D["Return memories with quotes"]
  D --> E["User opens knowledge card"]
  E --> F["Inspect source, version, conflicts"]
```

搜索结果默认展示：

- Memory statement。
- 类型：project、decision、skill、todo、timeline。
- 命中原因。
- 来源引用。
- Freshness score。
- Confidence。
- 是否 canonical。

### 4.3 处理冲突

```mermaid
flowchart LR
  A["Conflict detected"] --> B["Compare facts"]
  B --> C["Show sources and timestamps"]
  C --> D{"User choice"}
  D --> E["Choose fact A"]
  D --> F["Choose fact B"]
  D --> G["Write merged fact"]
  E --> H["Mark canonical"]
  F --> H
  G --> H
  H --> I["Supersede alternatives"]
```

冲突处理必须让用户看到原文，不只显示 AI 解释。

### 4.4 MCP 调用

外部 AI 调用 `get_project_summary` 时：

1. 桌面应用确认本地 MCP server 正在运行。
2. MCP server 检查 client 权限。
3. 读取项目 canonical memories。
4. 降权 unresolved conflict 和低 freshness memory。
5. 返回摘要、决策、时间线、待办和 citations。
6. 外部 AI 使用返回上下文回答用户。

## 5. 页面低保真原型

### 5.1 首次启动向导

```text
┌──────────────────────────────────────────────────────────────┐
│ Welcome to Bowerbird                                         │
├──────────────────────────────────────────────────────────────┤
│ Step 1 of 3 · Choose a local vault                           │
│                                                              │
│ Memory Vault location                                        │
│ [ ~/Bowerbird Vault                                      ]    │
│ [Choose folder]                                              │
│                                                              │
│ What will be stored here                                     │
│ - Structured JSON memories                                   │
│ - Full-text and vector indexes                               │
│ - Source references and version history                      │
│                                                              │
│ Nothing is uploaded by default.                              │
│                                                              │
│ [Continue]                                                   │
└──────────────────────────────────────────────────────────────┘
```

```text
┌──────────────────────────────────────────────────────────────┐
│ Welcome to Bowerbird                                         │
├──────────────────────────────────────────────────────────────┤
│ Step 2 of 3 · Authorize sources                              │
│                                                              │
│ [Add project folder] [Add PDF] [Add URL] [Connect GitHub]    │
│                                                              │
│ Authorized local paths                                       │
│ ┌──────────────────────────────┬──────────────┬────────────┐ │
│ │ ~/Projects/bower-bird        │ Read allowed │ Rescan     │ │
│ │ ~/Documents/portfolio        │ Read allowed │ Rescan     │ │
│ └──────────────────────────────┴──────────────┴────────────┘ │
│                                                              │
│ [Back] [Continue]                                            │
└──────────────────────────────────────────────────────────────┘
```

```text
┌──────────────────────────────────────────────────────────────┐
│ Welcome to Bowerbird                                         │
├──────────────────────────────────────────────────────────────┤
│ Step 3 of 3 · Start local MCP                                │
│                                                              │
│ Local endpoint                                               │
│ http://127.0.0.1:7331/mcp                                    │
│                                                              │
│ Authorized clients                                           │
│ ☐ Claude Desktop  ☐ Cursor  ☐ Other MCP client               │
│                                                              │
│ [Start MCP server] [Skip for now]                            │
└──────────────────────────────────────────────────────────────┘
```

### 5.2 Sources 页面

```text
┌──────────────────────────────────────────────────────────────┐
│ Bowerbird / Sources                         MCP: Running     │
├───────────────┬──────────────────────────────────────────────┤
│ Sources       │  Import local sources                        │
│ Search        │  [ Markdown ] [ PDF ] [ URL ] [ Git repo ]   │
│ Vault         │                                              │
│ Conflicts  3  │  Recent sources                              │
│ MCP           │  ┌────────────┬──────────┬────────┬────────┐ │
│ Eval          │  │ Name       │ Type     │ Status │ Updated│ │
│               │  ├────────────┼──────────┼────────┼────────┤ │
│               │  │ README.md  │ Markdown │ Parsed │ Today  │ │
│               │  │ Resume.pdf │ PDF      │ Parsed │ Today  │ │
│               │  │ Repo issue │ GitHub   │ Queued │ 1h ago │ │
│               │  └────────────┴──────────┴────────┴────────┘ │
│               │                                              │
│               │  Import summary                              │
│               │  42 chunks · 18 candidate memories · 3 conflicts│
│               │                                              │
│               │  Permissions                                 │
│               │  ~/Projects allowed · ~/Downloads not allowed │
└───────────────┴──────────────────────────────────────────────┘
```

核心交互：

- 点击 source 查看 chunks、抽取 facts、解析日志。
- 点击文件夹权限查看已授权目录、撤销访问或重新扫描。
- 失败 source 显示失败原因和重试入口。
- 解析完成后引导用户处理候选 facts 和 conflicts。

### 5.3 Search 页面

```text
┌──────────────────────────────────────────────────────────────┐
│ Search                                                       │
├──────────────────────────────────────────────────────────────┤
│ [ Why did Bowerbird choose MCP?                         ]    │
│ Filters: Project ▾  Type ▾  Freshness ▾  Canonical only ☑    │
│                                                              │
│ Result 1                                                     │
│ Decision · Bowerbird · Freshness 92 · Confidence 86          │
│ "MCP is chosen so external AI tools can query context..."    │
│ Source: docs/product/product-definition.md · updated Today   │
│ [Open card] [Open source]                                    │
│                                                              │
│ Result 2                                                     │
│ Project fact · Bowerbird · Freshness 78 · Confidence 73      │
│ "The desktop UI includes MCP usage instructions..."          │
│ Source: README.md · updated Yesterday                        │
└──────────────────────────────────────────────────────────────┘
```

核心交互：

- 搜索结果可以按 freshness、confidence、source type 排序。
- 引用点击后打开 source preview 并定位到 chunk。
- unresolved conflict 的结果显示警示，不作为默认摘要依据。

### 5.4 Knowledge Card

```text
┌──────────────────────────────────────────────────────────────┐
│ Decision                                                     │
│ Bowerbird MVP chooses local-first storage before hosted sync. │
│                                                              │
│ Status: Canonical                                            │
│ Freshness: 91                                                │
│ Confidence: 82                                               │
│ Last updated: 2026-05-30                                     │
│                                                              │
│ Evidence                                                     │
│ 1. README.md#L18-L24                                         │
│    "MVP prioritizes local vault and MCP access."              │
│ 2. issue #12                                                 │
│    "Hosted sync is deferred until the vault model is stable." │
│                                                              │
│ Related memories                                             │
│ - Decision: expose search_context via MCP                    │
│ - Todo: define vault export format                           │
│                                                              │
│ [Mark outdated] [Edit canonical fact] [View versions]        │
└──────────────────────────────────────────────────────────────┘
```

### 5.5 Conflict Resolver

```text
┌──────────────────────────────────────────────────────────────┐
│ Conflict: Project status differs across sources              │
├───────────────────────────────┬──────────────────────────────┤
│ Fact A                        │ Fact B                       │
│ "Bowerbird is an idea draft." │ "Bowerbird MVP is in build." │
│ Source: notes/idea.md         │ Source: README.md            │
│ Updated: 2026-04-20           │ Updated: 2026-05-30          │
│ Freshness: 42                 │ Freshness: 88                │
│                               │                              │
│ [Choose A]                    │ [Choose B]                   │
├───────────────────────────────┴──────────────────────────────┤
│ Or write canonical fact                                      │
│ [ Bowerbird is in MVP definition and prototype stage.       ] │
│ [Save canonical]                                             │
└──────────────────────────────────────────────────────────────┘
```

核心交互：

- 默认推荐更新、更可信的来源，但不自动确认。
- 用户可手写 canonical fact。
- 被取代 fact 进入版本历史，保留可追溯性。

### 5.6 MCP 页面

```text
┌──────────────────────────────────────────────────────────────┐
│ MCP Server                                                   │
├──────────────────────────────────────────────────────────────┤
│ Status: Running locally on http://127.0.0.1:7331/mcp         │
│ Authorized clients: Claude Desktop, Cursor                   │
│ Recent calls: 12 today · Last call 2m ago                    │
│                                                              │
│ Tools                                                        │
│ ┌──────────────────────┬───────────────────────────────────┐ │
│ │ search_context       │ Search cited memories              │ │
│ │ get_project_summary  │ Project overview with decisions    │ │
│ │ list_recent_decisions│ Recent canonical decisions         │ │
│ └──────────────────────┴───────────────────────────────────┘ │
│                                                              │
│ Example                                                      │
│ get_project_summary({ "project": "Bowerbird" })              │
│                                                              │
│ Permission scope                                             │
│ ☑ Markdown sources  ☑ GitHub issues  ☐ Resume PDF            │
│                                                              │
│ Controls                                                     │
│ [Stop server] [Rotate local token] [Open client config]      │
└──────────────────────────────────────────────────────────────┘
```

核心交互：

- 用户可以启动/停止本地 MCP server。
- 用户可以为不同 client 设置可访问的 source scope。
- 最近调用记录展示 query、工具名、返回 memories 数量和是否包含 freshness warning。

### 5.7 Activity 页面

```text
┌──────────────────────────────────────────────────────────────┐
│ Activity                                                     │
├──────────────────────────────────────────────────────────────┤
│ Background jobs                                              │
│ ┌───────────────┬──────────────┬────────────┬──────────────┐ │
│ │ Job           │ Source       │ Status     │ Result       │ │
│ ├───────────────┼──────────────┼────────────┼──────────────┤ │
│ │ Parse PDF     │ Resume.pdf   │ Done       │ 8 chunks     │ │
│ │ Extract facts │ README.md    │ Running    │ 12 memories  │ │
│ │ Build index   │ Vault        │ Queued     │ -            │ │
│ └───────────────┴──────────────┴────────────┴──────────────┘ │
│                                                              │
│ MCP call log                                                 │
│ 14:21 get_project_summary · Cursor · 9 memories · 0 warnings │
│ 14:17 search_context · Claude Desktop · 5 memories · 1 stale │
└──────────────────────────────────────────────────────────────┘
```

核心交互：

- 用户能看到本地后台任务是否卡住、失败或等待重试。
- MCP 调用记录帮助用户理解外部 AI 读过哪些上下文。
- 失败任务可展开查看错误原因和重跑入口。

### 5.8 Eval 页面

```text
┌──────────────────────────────────────────────────────────────┐
│ Eval                                                         │
├──────────────────────────────────────────────────────────────┤
│ Question set: Portfolio demo questions                       │
│ [Run eval]                                                   │
│                                                              │
│ Metrics                                                      │
│ Retrieval hit rate          87%                              │
│ Citation accuracy           93%                              │
│ Stale context miss rate      6%                              │
│ Conflict-safe answer rate   91%                              │
│                                                              │
│ Failure cases                                                 │
│ 1. "What is the current project status?"                     │
│    Retrieved outdated idea note above README.                │
│    Action: increase recency weight for status facts.         │
└──────────────────────────────────────────────────────────────┘
```

## 6. MVP 用户故事与验收标准

| 用户故事 | 验收标准 |
| --- | --- |
| 作为用户，我可以导入 Markdown、PDF、URL 和 Git repo 资料 | 每种来源至少有一个成功导入 demo；失败时显示原因 |
| 作为用户，我可以选择本地 vault 目录和授权资料目录 | 桌面应用展示已授权路径，并允许撤销或重新扫描 |
| 作为用户，我可以看到系统抽取出的项目、技能、人物、时间线、决策、待办 | 抽取结果按类型进入 Vault，并保留 source refs |
| 作为用户，我可以搜索“为什么做这个决策” | 搜索结果返回相关 decision，展示引用和 freshness |
| 作为用户，我可以处理两个冲突事实 | Conflict resolver 能保存 canonical fact，并标记 superseded |
| 作为外部 AI 工具，我可以通过 MCP 获取项目摘要 | `get_project_summary` 返回摘要、引用、freshness 和 open todos |
| 作为用户，我可以看到 MCP server 运行状态和最近调用 | MCP 页显示本地地址、已授权 client、最近调用记录 |
| 作为用户，我可以运行固定 eval 问题集 | Eval 页展示命中率、引用准确率、过期误命中和失败案例 |

## 7. MCP 工具接口草案

### 7.1 `search_context`

请求：

```json
{
  "query": "Why did Bowerbird choose local-first?",
  "project": "Bowerbird",
  "types": ["decision", "project"],
  "limit": 5,
  "canonical_only": true
}
```

返回：

```json
{
  "results": [
    {
      "memory_id": "mem_decision_01",
      "type": "decision",
      "statement": "Bowerbird MVP chooses local-first storage before hosted sync.",
      "freshness_score": 0.91,
      "confidence": 0.82,
      "citations": [
        {
          "source": "README.md",
          "locator": "L18-L24",
          "quote": "MVP prioritizes local vault and MCP access."
        }
      ]
    }
  ]
}
```

### 7.2 `get_project_summary`

请求：

```json
{
  "project": "Bowerbird",
  "include": ["overview", "timeline", "decisions", "todos", "skills"]
}
```

返回字段：

- `overview`
- `current_status`
- `timeline`
- `key_decisions`
- `skills`
- `open_todos`
- `citations`
- `freshness_warnings`
- `unresolved_conflicts`

### 7.3 `list_recent_decisions`

请求：

```json
{
  "project": "Bowerbird",
  "since": "2026-05-01",
  "limit": 10
}
```

返回字段：

- `decision`
- `date`
- `project`
- `rationale`
- `impact`
- `citations`

## 8. Eval 问题集示例

| 问题 | 期望命中 | 评估点 |
| --- | --- | --- |
| Bowerbird 的 MVP 目标是什么？ | product definition / MVP docs | 项目摘要命中 |
| 为什么需要 Freshness score？ | freshness section | 理由与定义命中 |
| MCP server 暴露哪些工具？ | MCP section | 工具列表准确 |
| 当 README 和简历冲突时怎么办？ | conflict resolver section | 冲突处理流程准确 |
| 哪些资料类型可以导入？ | import section | 来源类型完整 |
| 当前项目状态是什么？ | canonical project fact | 过期上下文降权 |

## 9. MVP 展示脚本

1. 从空 vault 开始，导入 README、简历 PDF、一个项目网页和 GitHub issues。
2. 展示 parser 将文档切块，并保留 locator。
3. 展示 extractor 生成项目、技能、决策、待办。
4. 搜索“这个项目为什么选择 MCP”，打开知识卡片查看引用。
5. 制造一个冲突：旧简历说项目是 prototype，新 README 说已进入 MVP build。
6. 在 Conflict resolver 中选择 canonical fact。
7. 在 MCP 页复制 client 配置，调用 `get_project_summary`。
8. 进入 Eval 页运行固定问题集，展示失败案例和调参方向。

桌面产品展示时，建议先展示安装后的本地 vault 选择和目录授权，再进入导入流程。这样观众能立即理解 Bowerbird 不是上传资料到云端的网页知识库。

## 10. 原型边界

MVP 原型暂不覆盖：

- 多用户协作。
- 手机端复杂交互。
- 富文本笔记编辑器。
- 完整 GitHub issue 写回。
- 云同步和共享链接。
- Web-only 云端版本。

这些能力不影响核心验证：Bowerbird 能否把个人项目资料变成可信、可引用、可评估、可被 AI 调用的上下文。
