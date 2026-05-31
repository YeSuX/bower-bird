# Bowerbird 产品文档

Bowerbird（园丁鸟）是一个面向个人项目创作者的本地优先桌面应用：把个人项目、笔记、GitHub issue、网页收藏、简历、作品集说明等资料整理成可查询、可版本化、可授权给 AI 工具使用的 Memory Vault。

## 文档导航

- [产品定义](./product-definition.md)：定位、用户、问题、MVP 范围、核心数据对象、指标。
- [竞品拆解](./competitive-analysis.md)：从笔记工具、企业搜索、AI 记忆、开发者上下文工具四类产品中提炼差异化机会。
- [MVP 原型](./mvp-prototype.md)：桌面应用信息架构、关键流程、低保真页面、MCP 工具说明、Eval 页设计。
- [用户旅程](./user-journey.md)：从创建本地 vault、导入资料、治理 memory 到 MCP 授权和 Eval 验证的端到端流程。

## 作品集叙事主线

Bowerbird 的展示重点不是“又一个知识库”，而是一个运行在用户本机的个人上下文控制台：资料留在本地，系统负责清洗、切块、抽取、版本化、授权和验证。

核心展示问题：

1. 上下文如何进入系统：本地文件、网页 URL、Git repo README 和 issue。
2. 如何清洗、切块、抽取、版本化：每条记忆保留来源、hash、版本、引用片段。
3. 检索为什么可信：搜索结果展示来源、置信度、更新时间和命中理由。
4. 回答为什么带来源：任何 summary 或 MCP 返回值都必须带引用。
5. 过期/冲突信息如何处理：Freshness score 和 Conflict resolver 把“不确定”显性化。
6. MCP 如何让外部 AI 工具调用：对外暴露 `search_context`、`get_project_summary`、`list_recent_decisions`。
7. Eval 如何证明系统不是玄学：固定问题集持续测试命中率、引用准确率、过期上下文误命中率。

## 产品形态原则

真实产品按桌面应用设计。桌面端负责本地文件访问、后台解析任务、向量索引、Memory Vault 存储和 MCP server 生命周期管理。作品集可以提供一个云端 demo 或录屏来降低观看门槛，但 demo 不是核心产品形态。
