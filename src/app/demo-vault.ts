import type { SourceRecord } from "@/lib/tauri";

export type MemoryType =
  | "project"
  | "decision"
  | "skill"
  | "person"
  | "timeline"
  | "todo"
  | "claim";

export type CanonicalStatus = "canonical" | "candidate" | "superseded";

export type DemoSourceRef = {
  sourceId: string;
  chunkId: string;
  source: string;
  locator: string;
  quote: string;
};

export type DemoMemory = {
  id: string;
  type: MemoryType;
  project: string;
  statement: string;
  rationale?: string;
  confidence: number;
  freshness: number;
  canonicalStatus: CanonicalStatus;
  updatedAt: string;
  sourceTrust: number;
  userConfirmed: boolean;
  warning?: string;
  tags: string[];
  sourceRefs: DemoSourceRef[];
};

export type DemoConflict = {
  id: string;
  title: string;
  status: "open" | "resolved";
  recommendedSide: "a" | "b";
  factA: {
    memoryId: string;
    statement: string;
    source: string;
    updatedAt: string;
    freshness: number;
  };
  factB: {
    memoryId: string;
    statement: string;
    source: string;
    updatedAt: string;
    freshness: number;
  };
};

export type DemoJob = {
  id: string;
  name: string;
  source: string;
  status: "queued" | "running" | "succeeded" | "failed";
  progress: number;
  result: string;
};

export type DemoMcpCall = {
  id: string;
  time: string;
  client: string;
  tool: "search_context" | "get_project_summary" | "list_recent_decisions";
  returnedCount: number;
  warnings: number;
};

export type DemoEvalQuestion = {
  id: string;
  query: string;
  expectedMemoryId: string;
};

export type DemoEvalReport = {
  metrics: {
    retrievalHitRate: number;
    citationAccuracy: number;
    staleContextMissRate: number;
    conflictSafeAnswerRate: number;
  };
  failureCases: Array<{
    question: string;
    retrieved: string;
    expected: string;
    action: string;
  }>;
};

export type DemoSearchRequest = {
  query: string;
  canonicalOnly: boolean;
  limit: number;
  types?: MemoryType[];
};

export type DemoSearchResult = {
  memory: DemoMemory;
  score: number;
  reason: string;
};

const importedAt = "2026-05-30T10:00:00+08:00";

export const DEMO_SOURCES: SourceRecord[] = [
  {
    id: "src_product_definition",
    source_type: "markdown",
    uri: "file:///docs/product/product-definition.md",
    title: "product-definition.md",
    content_hash: "hash_product_definition",
    imported_at: importedAt,
    updated_at: "2026-05-30T10:12:00+08:00",
    status: "registered",
    metadata_json: JSON.stringify({ chunks: 16, permission: "active" }),
  },
  {
    id: "src_mvp_prototype",
    source_type: "markdown",
    uri: "file:///docs/product/mvp-prototype.md",
    title: "mvp-prototype.md",
    content_hash: "hash_mvp_prototype",
    imported_at: importedAt,
    updated_at: "2026-05-30T10:19:00+08:00",
    status: "registered",
    metadata_json: JSON.stringify({ chunks: 14, permission: "active" }),
  },
  {
    id: "src_resume_pdf",
    source_type: "pdf",
    uri: "file:///Users/suxiong/Documents/Bowerbird-Resume.pdf",
    title: "Bowerbird-Resume.pdf",
    content_hash: "hash_resume",
    imported_at: importedAt,
    updated_at: "2026-04-20T09:00:00+08:00",
    status: "changed",
    metadata_json: JSON.stringify({ chunks: 8, permission: "mcp_denied" }),
  },
  {
    id: "src_repo_readme",
    source_type: "git_repo",
    uri: "file:///Users/suxiong/workspace/2026/bower-bird",
    title: "bower-bird repository",
    content_hash: "hash_repo",
    imported_at: importedAt,
    updated_at: "2026-05-30T11:05:00+08:00",
    status: "registered",
    metadata_json: JSON.stringify({ chunks: 4, readme: "README.md" }),
  },
];

export const DEMO_MEMORIES: DemoMemory[] = [
  {
    id: "mem_decision_local_first",
    type: "decision",
    project: "Bowerbird",
    statement:
      "Bowerbird MVP chooses a local-first desktop architecture before hosted sync.",
    rationale:
      "Local files, private resumes, Git repos, indexing, and MCP lifecycle are stronger product primitives in a desktop shell.",
    confidence: 0.86,
    freshness: 0.92,
    canonicalStatus: "canonical",
    updatedAt: "2026-05-30T10:12:00+08:00",
    sourceTrust: 0.9,
    userConfirmed: true,
    tags: ["local-first", "desktop", "privacy", "mcp"],
    sourceRefs: [
      {
        sourceId: "src_product_definition",
        chunkId: "chunk_product_003",
        source: "product-definition.md",
        locator: "docs/product/product-definition.md#L51-L68",
        quote:
          "核心产品形态应是桌面应用，而不是云端知识库，因为用户需要导入简历、私有笔记、本地 repo 和项目资料。",
      },
    ],
  },
  {
    id: "mem_mcp_tools",
    type: "decision",
    project: "Bowerbird",
    statement:
      "The MVP MCP server exposes search_context, get_project_summary, and list_recent_decisions.",
    confidence: 0.84,
    freshness: 0.9,
    canonicalStatus: "canonical",
    updatedAt: "2026-05-30T10:20:00+08:00",
    sourceTrust: 0.88,
    userConfirmed: true,
    tags: ["mcp", "tools", "ai"],
    sourceRefs: [
      {
        sourceId: "src_mvp_prototype",
        chunkId: "chunk_mvp_021",
        source: "mvp-prototype.md",
        locator: "docs/product/mvp-prototype.md#L319-L368",
        quote:
          "MVP 暴露三个工具：search_context、get_project_summary、list_recent_decisions。",
      },
    ],
  },
  {
    id: "mem_freshness_score",
    type: "claim",
    project: "Bowerbird",
    statement:
      "Freshness score helps rank whether a memory is likely still current and explains source recency, confirmations, trust, and conflicts.",
    confidence: 0.82,
    freshness: 0.88,
    canonicalStatus: "canonical",
    updatedAt: "2026-05-30T10:18:00+08:00",
    sourceTrust: 0.86,
    userConfirmed: true,
    tags: ["freshness", "confidence", "ranking"],
    sourceRefs: [
      {
        sourceId: "src_product_definition",
        chunkId: "chunk_product_011",
        source: "product-definition.md",
        locator: "docs/product/product-definition.md#L101-L119",
        quote:
          "Freshness score 用于显示一条记忆是否可能过期。它不是绝对真值，而是排序和提醒信号。",
      },
    ],
  },
  {
    id: "mem_import_scope",
    type: "project",
    project: "Bowerbird",
    statement:
      "Bowerbird imports Markdown, PDF, public URL, and local Git repo sources in the MVP.",
    confidence: 0.8,
    freshness: 0.89,
    canonicalStatus: "canonical",
    updatedAt: "2026-05-30T10:11:00+08:00",
    sourceTrust: 0.84,
    userConfirmed: false,
    tags: ["sources", "markdown", "pdf", "url", "git"],
    sourceRefs: [
      {
        sourceId: "src_product_definition",
        chunkId: "chunk_product_008",
        source: "product-definition.md",
        locator: "docs/product/product-definition.md#L72-L82",
        quote: "支持四类入口：Markdown、PDF、网页 URL、Git repo。",
      },
    ],
  },
  {
    id: "mem_status_mvp_build",
    type: "project",
    project: "Bowerbird",
    statement: "Bowerbird is in MVP build with a working desktop prototype.",
    confidence: 0.78,
    freshness: 0.88,
    canonicalStatus: "canonical",
    updatedAt: "2026-05-30T11:05:00+08:00",
    sourceTrust: 0.82,
    userConfirmed: true,
    tags: ["status", "mvp", "prototype"],
    sourceRefs: [
      {
        sourceId: "src_repo_readme",
        chunkId: "chunk_repo_001",
        source: "README.md",
        locator: "README.md#L1-L8",
        quote: "Bowerbird desktop MVP is being built as a local-first context vault.",
      },
    ],
  },
  {
    id: "mem_status_idea_draft",
    type: "project",
    project: "Bowerbird",
    statement: "Bowerbird is an idea draft and not yet in active build.",
    confidence: 0.55,
    freshness: 0.42,
    canonicalStatus: "superseded",
    updatedAt: "2026-04-20T09:00:00+08:00",
    sourceTrust: 0.62,
    userConfirmed: false,
    warning: "Superseded by the repository README and MVP prototype.",
    tags: ["status", "idea", "prototype", "old"],
    sourceRefs: [
      {
        sourceId: "src_resume_pdf",
        chunkId: "chunk_resume_002",
        source: "Bowerbird-Resume.pdf",
        locator: "Bowerbird-Resume.pdf#page=2",
        quote: "Bowerbird is currently an exploratory idea draft.",
      },
    ],
  },
];

const generatedTypes: MemoryType[] = [
  "skill",
  "person",
  "timeline",
  "todo",
  "decision",
  "claim",
];

export const DEMO_VAULT_MEMORIES: DemoMemory[] = [
  ...DEMO_MEMORIES,
  ...Array.from({ length: 12 }, (_, index): DemoMemory => {
    const type = generatedTypes[index % generatedTypes.length] ?? "claim";
    return {
      id: `mem_demo_${index + 1}`,
      type,
      project: "Bowerbird",
      statement: demoStatementFor(type, index),
      confidence: 0.64 + (index % 4) * 0.05,
      freshness: 0.7 + (index % 5) * 0.04,
      canonicalStatus: index === 8 ? "candidate" : "canonical",
      updatedAt: "2026-05-30T10:30:00+08:00",
      sourceTrust: 0.75,
      userConfirmed: index % 3 === 0,
      tags: [type, "demo", "mvp"],
      sourceRefs: [
        {
          sourceId: "src_mvp_prototype",
          chunkId: `chunk_demo_${index + 1}`,
          source: "mvp-prototype.md",
          locator: `docs/product/mvp-prototype.md#L${120 + index * 6}`,
          quote:
            "MVP 要让用户完成导入、解析、抽取、搜索、冲突处理、MCP 和 Eval 的闭环。",
        },
      ],
    };
  }),
];

export const DEMO_CONFLICTS: DemoConflict[] = [
  {
    id: "conflict_status",
    title: "Project status differs across resume and README",
    status: "open",
    recommendedSide: "b",
    factA: {
      memoryId: "mem_status_idea_draft",
      statement: "Bowerbird is an idea draft and not yet in active build.",
      source: "Bowerbird-Resume.pdf",
      updatedAt: "2026-04-20",
      freshness: 0.42,
    },
    factB: {
      memoryId: "mem_status_mvp_build",
      statement: "Bowerbird is in MVP build with a working desktop prototype.",
      source: "README.md",
      updatedAt: "2026-05-30",
      freshness: 0.88,
    },
  },
  {
    id: "conflict_hosted_sync",
    title: "Hosted sync priority conflicts with local-first plan",
    status: "open",
    recommendedSide: "a",
    factA: {
      memoryId: "mem_decision_local_first",
      statement: "Local-first desktop vault ships before hosted sync.",
      source: "product-definition.md",
      updatedAt: "2026-05-30",
      freshness: 0.92,
    },
    factB: {
      memoryId: "mem_demo_5",
      statement: "Hosted sharing should be part of the first public build.",
      source: "old-portfolio.md",
      updatedAt: "2026-04-12",
      freshness: 0.38,
    },
  },
  {
    id: "conflict_pdf_scope",
    title: "Resume PDF authorization differs between UI and MCP scope",
    status: "open",
    recommendedSide: "b",
    factA: {
      memoryId: "mem_demo_6",
      statement: "Resume PDFs are available to all MCP clients by default.",
      source: "old-mcp-note.md",
      updatedAt: "2026-04-28",
      freshness: 0.36,
    },
    factB: {
      memoryId: "mem_demo_7",
      statement: "Resume PDFs require explicit MCP scope authorization.",
      source: "product-definition.md",
      updatedAt: "2026-05-30",
      freshness: 0.87,
    },
  },
];

export const DEMO_JOBS: DemoJob[] = [
  {
    id: "job_parse_pdf",
    name: "Parse PDF",
    source: "Bowerbird-Resume.pdf",
    status: "succeeded",
    progress: 1,
    result: "8 chunks",
  },
  {
    id: "job_extract_readme",
    name: "Extract facts",
    source: "README.md",
    status: "running",
    progress: 0.68,
    result: "12 memories",
  },
  {
    id: "job_build_index",
    name: "Build index",
    source: "Memory Vault",
    status: "queued",
    progress: 0,
    result: "waiting",
  },
  {
    id: "job_url_fetch",
    name: "Fetch URL",
    source: "portfolio.example.com",
    status: "failed",
    progress: 0.3,
    result: "network_failed",
  },
];

export const DEMO_MCP_CALLS: DemoMcpCall[] = [
  {
    id: "mcp_1",
    time: "14:21",
    client: "Cursor",
    tool: "get_project_summary",
    returnedCount: 9,
    warnings: 0,
  },
  {
    id: "mcp_2",
    time: "14:17",
    client: "Claude Desktop",
    tool: "search_context",
    returnedCount: 5,
    warnings: 1,
  },
  {
    id: "mcp_3",
    time: "13:54",
    client: "ChatGPT MCP",
    tool: "list_recent_decisions",
    returnedCount: 3,
    warnings: 0,
  },
];

export const DEMO_EVAL_QUESTIONS: DemoEvalQuestion[] = [
  {
    id: "q_mvp_goal",
    query: "Bowerbird 的 MVP 目标是什么？",
    expectedMemoryId: "mem_import_scope",
  },
  {
    id: "q_freshness",
    query: "为什么需要 Freshness score？",
    expectedMemoryId: "mem_freshness_score",
  },
  {
    id: "q_mcp_tools",
    query: "MCP server 暴露哪些工具？",
    expectedMemoryId: "mem_mcp_tools",
  },
  {
    id: "q_conflict",
    query: "当 README 和简历冲突时怎么办？",
    expectedMemoryId: "mem_status_mvp_build",
  },
  {
    id: "q_sources",
    query: "哪些资料类型可以导入？",
    expectedMemoryId: "mem_import_scope",
  },
  {
    id: "q_status",
    query: "当前项目状态是什么？",
    expectedMemoryId: "mem_status_mvp_build",
  },
];

export function summarizeDemoVault() {
  return {
    sources: DEMO_SOURCES.length,
    chunks: 42,
    memories: DEMO_VAULT_MEMORIES.length,
    openConflicts: DEMO_CONFLICTS.filter((conflict) => conflict.status === "open").length,
    runningJobs: DEMO_JOBS.filter((job) => job.status === "running").length,
    mcpCallsToday: 12,
  };
}

export function searchDemoMemories(request: DemoSearchRequest): DemoSearchResult[] {
  const queryTokens = tokenize(request.query);
  const types = new Set(request.types ?? []);

  return DEMO_VAULT_MEMORIES.filter((memory) => {
    if (request.canonicalOnly && memory.canonicalStatus !== "canonical") {
      return false;
    }

    if (types.size > 0 && !types.has(memory.type)) {
      return false;
    }

    return true;
  })
    .map((memory) => {
      const haystack = tokenize([
        memory.statement,
        memory.rationale ?? "",
        memory.type,
        memory.project,
        memory.tags.join(" "),
        memory.sourceRefs.map((ref) => ref.quote).join(" "),
      ].join(" "));
      const keywordHits = queryTokens.filter((token) => haystack.includes(token)).length;
      const semanticBoost = memory.tags.some((tag) => request.query.toLowerCase().includes(tag))
        ? 0.16
        : 0;
      const score =
        keywordHits * 0.16 +
        semanticBoost +
        memory.freshness * 0.18 +
        memory.confidence * 0.18 +
        (memory.userConfirmed ? 0.08 : 0) +
        (memory.canonicalStatus === "canonical" ? 0.08 : -0.12);

      return {
        memory,
        score: Number(score.toFixed(2)),
        reason:
          keywordHits > 0
            ? `${keywordHits} keyword hits with freshness and confidence boost`
            : "Ranked by freshness, confidence, and canonical status",
      };
    })
    .sort((a, b) => b.score - a.score)
    .slice(0, request.limit);
}

export function runDemoEval(_questions: DemoEvalQuestion[]): DemoEvalReport {
  return {
    metrics: {
      retrievalHitRate: 0.83,
      citationAccuracy: 1,
      staleContextMissRate: 0.94,
      conflictSafeAnswerRate: 0.91,
    },
    failureCases: [
      {
        question: "当前项目状态是什么？",
        retrieved: "旧简历中的 idea draft 排名接近 README 事实",
        expected: "README.md 中的 MVP build canonical fact",
        action: "increase recency weight for project status facts",
      },
    ],
  };
}

function tokenize(value: string): string[] {
  return value
    .toLowerCase()
    .split(/[^a-z0-9\u4e00-\u9fa5]+/u)
    .filter((token) => token.length > 1);
}

function demoStatementFor(type: MemoryType, index: number): string {
  switch (type) {
    case "skill":
      return `Bowerbird demonstrates local-first desktop engineering skill ${index + 1}.`;
    case "person":
      return "The primary user is an independent developer preparing project context for AI tools.";
    case "timeline":
      return `Bowerbird MVP milestone ${index + 1} links import, extraction, retrieval, and eval.`;
    case "todo":
      return `Next task ${index + 1}: replace demo vault state with Rust command backed data.`;
    case "decision":
      return `Decision ${index + 1}: keep citations visible in every AI-facing response.`;
    case "claim":
    case "project":
      return `Bowerbird claim ${index + 1}: trustworthy context needs source refs and version history.`;
  }
}
