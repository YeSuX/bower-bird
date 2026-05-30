# Bowerbird 产品定义

## 1. 产品一句话

Bowerbird 是个人项目创作者的本地优先桌面上下文操作系统：将散落在本地文件、网页、GitHub 和简历材料中的信息整理成可查询、可版本化、可引用、可授权给 AI 工具调用的 Memory Vault。

## 2. 背景与机会

个人项目资料通常分散在 Markdown、PDF、网页收藏、GitHub issue、README、聊天记录、作品集文案和简历里。AI 编程工具或写作助手可以读取一部分上下文，但它们常见问题是：

- 上下文入口分散，用户不知道 AI 到底读到了什么。
- 记忆缺少来源，回答无法追溯。
- 旧资料和新资料冲突时，系统默认混合使用，用户很难发现。
- 个人项目经常迭代，简历、作品集、README 和 issue 中的描述容易不一致。
- MCP 工具能连接外部 AI，但个人上下文层通常缺少结构化、权限化、可评估的中间层。

Bowerbird 的机会是把“个人资料管理”升级为“AI 可用上下文管理”：既服务人类浏览，也服务 AI 工具调用。核心产品形态应是桌面应用，而不是云端知识库，因为用户需要导入简历、私有笔记、本地 repo 和项目资料；本地优先能把隐私、文件访问、索引和 MCP server 变成产品优势。

## 3. 目标用户

### 核心用户

独立开发者、设计工程师、研究型创作者、求职者、开源维护者。共同特征是有多个长期项目，并希望 AI 工具准确理解自己的项目历史、能力结构和作品集叙事。

### 次级用户

需要整理个人知识资产的顾问、写作者、PM、研究生。MVP 不优先为团队知识库、企业权限体系或协作审批设计。

## 4. 核心 Jobs To Be Done

1. 当我把旧项目、笔记和代码仓库交给 AI 前，我想先整理出可信上下文，这样 AI 不会基于过期或冲突信息胡乱回答。
2. 当我准备作品集或简历时，我想快速查询项目做过什么、何时做、为什么做、结果如何，这样我能稳定输出一致叙事。
3. 当我使用外部 AI 工具时，我想授权它们只读取相关上下文，这样既减少噪声，也控制隐私边界。
4. 当资料之间存在冲突时，我想明确选择 canonical fact，这样系统后续回答有唯一事实来源。

## 5. MVP 成功定义

MVP 要证明三件事：

1. 从杂乱资料进入系统后，能形成可追溯的结构化记忆。
2. 用户能理解某条记忆为什么可信、是否过期、来自哪里。
3. 外部 AI 通过 MCP 调用时，能拿到带来源的高质量上下文。

不追求大规模自动化、多人协作或全格式覆盖。优先做小而可信的闭环。

## 6. 产品形态

Bowerbird 的核心形态是桌面应用。桌面端不是简单包装网页，而是产品信任模型的一部分。

### 6.1 桌面应用负责什么

- 本地文件访问：选择文件夹、扫描 Markdown/PDF、读取本地 Git repo。
- 本地存储：保存 Memory Vault、结构化 JSON、全文索引、向量索引和版本历史。
- 后台任务：解析、切块、抽取、索引、冲突检测、eval run。
- MCP server 管理：启动、停止、授权 client、显示连接状态。
- 权限控制：用户明确选择哪些 source 可以被 MCP 工具读取。
- 本地通知：导入完成、冲突待处理、eval 失败案例。

### 6.2 展示形态

真实产品是桌面应用。作品集展示可以有一个只读 demo vault 或云端演示页，但它只用于让观众快速理解体验；所有核心文案和原型都应强调“资料默认留在本机”。

## 7. MVP 范围

### 7.1 本地资料导入

支持四类入口：

- Markdown：项目笔记、README、作品集草稿、会议记录。
- PDF：简历、作品集 PDF、论文/报告类附件。
- 网页 URL：公开网页、文章、项目说明页。
- Git repo：README、issue 标题/正文/评论、基础元数据。

导入后生成 `SourceDocument`，记录来源类型、路径或 URL、导入时间、内容 hash、解析状态。

### 7.2 自动抽取

从原文抽取以下实体和事实：

- 项目：名称、目标、角色、状态、技术栈、成果。
- 技能：技能名、证据来源、熟练度线索、关联项目。
- 人物：协作者、用户、导师、雇主、维护者。
- 时间线：时间点、事件、项目阶段。
- 决策：决策内容、备选方案、理由、影响。
- 待办：任务、状态、截止时间、来源。

抽取输出是结构化 JSON，不直接覆盖 canonical memory。新事实先进入候选区，等待冲突检测和置信度评估。

### 7.3 Memory Vault

Memory Vault 由三层组成：

- 原文层：保留解析后的文本、chunk、页码/行号/URL fragment。
- 结构层：保存实体、事实、决策、待办、时间线。
- 索引层：全文索引 + 向量索引，用于搜索和 MCP 检索。

每条 memory 必须有：

- `id`
- `type`
- `statement`
- `source_refs`
- `created_at`
- `updated_at`
- `source_updated_at`
- `confidence`
- `freshness_score`
- `canonical_status`
- `supersedes`
- `embedding_ref`

### 7.4 Freshness score

Freshness score 用于显示一条记忆是否可能过期。它不是绝对真值，而是排序和提醒信号。

建议计算：

```text
freshness_score =
  0.45 * source_recency
+ 0.25 * confirmation_count
+ 0.20 * source_trust
+ 0.10 * user_confirmation
- conflict_penalty
```

显示层必须解释分数来源：

- 最后更新时间。
- 最近一次来源更新时间。
- 来源类型和可信度。
- 是否被用户确认。
- 是否存在未解决冲突。

### 7.5 Conflict resolver

冲突检测对象包括：

- 同一项目的当前状态不一致。
- 同一技能或角色描述不一致。
- 同一时间线事件日期不同。
- README、简历和作品集对成果指标描述不同。
- 旧 issue 与新 README 对方向描述不同。

冲突处理流程：

1. 系统展示冲突 facts、来源、更新时间和引用。
2. 用户选择 canonical fact，或手动编辑一个新 fact。
3. 被拒绝的 fact 标记为 `superseded`，但不删除原文。
4. 后续检索默认返回 canonical fact，并可展开历史版本。

### 7.6 MCP server

MVP 暴露三个工具：

| 工具 | 用途 | 关键返回 |
| --- | --- | --- |
| `search_context` | 按 query 检索项目、技能、决策、原文引用 | ranked memories、source refs、freshness、confidence |
| `get_project_summary` | 返回某项目摘要 | overview、timeline、decisions、skills、open todos、citations |
| `list_recent_decisions` | 获取近期决策 | decision、date、project、rationale、source refs |

所有 MCP 返回都必须带来源引用和 freshness 信息。默认不返回未授权来源。

### 7.7 桌面 UI

MVP 页面：

- 资料列表：导入、解析状态、来源类型、更新时间。
- 搜索：关键词/语义搜索、过滤项目/类型/时间、新旧排序。
- 知识卡片：事实、来源、freshness、置信度、版本历史。
- 冲突处理：并排对比 facts，选择 canonical。
- MCP 使用说明：工具列表、参数、示例返回、授权范围。
- Eval 页：固定问题集、检索命中率、引用准确率、过期上下文命中率。

桌面 UI 还需要覆盖三类网页产品不容易自然表达的状态：

- 本地权限：哪些目录、repo、PDF 被授权读取。
- 后台任务：解析、抽取、索引和 eval 的队列状态。
- 本地服务：MCP server 是否运行、端口、已连接 client、最近调用记录。

## 8. 非目标

MVP 不做：

- 多人协作权限。
- 全量浏览器历史或聊天记录接入。
- 企业级 SSO、审计日志和合规控制。
- 自动写简历或作品集的完整生成器。
- 完整 GitHub 双向同步。
- 对所有文件格式的高质量解析。

## 9. 核心数据对象草案

```json
{
  "memory": {
    "id": "mem_01",
    "type": "decision",
    "statement": "Bowerbird MVP chooses local-first storage before hosted sync.",
    "project_id": "proj_bowerbird",
    "source_refs": [
      {
        "source_id": "src_readme_01",
        "chunk_id": "chunk_12",
        "quote": "MVP prioritizes local vault and MCP access.",
        "locator": "README.md#L18-L24"
      }
    ],
    "confidence": 0.82,
    "freshness_score": 0.91,
    "canonical_status": "canonical",
    "created_at": "2026-05-30T10:00:00+08:00",
    "updated_at": "2026-05-30T10:00:00+08:00",
    "supersedes": []
  }
}
```

## 10. 北极星指标与 MVP 指标

### 北极星指标

可信上下文调用次数：外部 AI 或桌面 UI 成功使用带来源、未过期、无未解决冲突的上下文次数。

### MVP 指标

- 导入成功率：成功解析的 source / 用户导入 source。
- 结构化抽取接受率：用户保留或确认的抽取 facts / 抽取 facts。
- 检索命中率：固定问题能命中正确 memory 的比例。
- 引用准确率：回答引用能定位到真实原文证据的比例。
- 过期上下文误命中率：应被降权的旧 fact 被作为首选返回的比例，越低越好。
- 冲突解决完成率：已解决冲突 / 检测到冲突。

## 11. 作品集展示角度

作品集页面应按一条数据流讲清楚产品价值：

```mermaid
flowchart LR
  A["Import: files, URLs, GitHub"] --> B["Parse and chunk"]
  B --> C["Extract entities and facts"]
  C --> D["Versioned Memory Vault"]
  D --> E["Freshness and conflicts"]
  E --> F["Desktop UI and knowledge cards"]
  F --> G["MCP tools for external AI"]
  G --> H["Eval dashboard proves quality"]
```
