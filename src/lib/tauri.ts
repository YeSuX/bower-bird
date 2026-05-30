import { invoke } from "@tauri-apps/api/core";

import {
  DEMO_EVAL_QUESTIONS,
  DEMO_SOURCES,
  runDemoEval,
  searchDemoMemories,
} from "@/app/demo-vault";

/**
 * Rust 侧 `AppErrorCode` 的 TypeScript 镜像。
 *
 * Rust 使用 serde 的 SCREAMING_SNAKE_CASE 输出，前端可以直接按这些字符串做分支。
 */
export type AppErrorCode =
  | "VAULT_PATH_NOT_FOUND"
  | "VAULT_PATH_NOT_WRITABLE"
  | "VAULT_ALREADY_EXISTS"
  | "VAULT_MANIFEST_INVALID"
  | "VAULT_BOOTSTRAP_PARTIAL_FAILURE"
  | "CONFIG_READ_FAILED"
  | "CONFIG_WRITE_FAILED"
  | "DIALOG_CANCELED"
  | "DATABASE_OPEN_FAILED"
  | "DATABASE_MIGRATION_FAILED"
  | "DATABASE_SCHEMA_INVALID"
  | "PERMISSION_DENIED"
  | "PERMISSION_READ_FAILED"
  | "PERMISSION_WRITE_FAILED"
  | "SOURCE_PATH_NOT_FOUND"
  | "SOURCE_UNSUPPORTED_TYPE"
  | "SOURCE_URL_INVALID"
  | "SOURCE_REGISTRY_FAILED"
  | "GIT_REPO_INVALID";

/**
 * Rust 侧统一错误结构。
 *
 * 所有 M0 command 的 Err 都应序列化成这个形状，避免前端收到不可解释的字符串错误。
 */
export type AppError = {
  code: AppErrorCode;
  message: string;
  detail?: string | null;
  recovery_hint?: string | null;
};

export type VaultInfo = {
  id: string;
  path: string;
  display_name: string;
  schema_version: number;
  created_at: string;
  updated_at: string;
};

export type AppBootState =
  | {
      status: "needs_onboarding";
      recent_vaults: string[];
    }
  | {
      status: "vault_ready";
      vault: VaultInfo;
    }
  | {
      status: "vault_unavailable";
      last_vault_path: string;
      reason: "missing" | "permission_denied" | "invalid_manifest";
      recent_vaults: string[];
    };

export type PickVaultDirectoryResult = {
  path: string;
};

export type PickSourceFileResult = {
  path: string;
};

export type CreateVaultRequest = {
  path: string;
  display_name?: string | null;
};

export type CreateVaultResult = {
  vault: VaultInfo;
};

export type OpenExistingVaultRequest = {
  path: string;
};

export type OpenExistingVaultResult = {
  vault: VaultInfo;
};

export type SourceType = "markdown" | "pdf" | "url" | "git_repo";

export type SourceStatus =
  | "registered"
  | "changed"
  | "permission_revoked"
  | "failed";

export type SourceRecord = {
  id: string;
  source_type: SourceType;
  uri: string;
  title?: string | null;
  content_hash?: string | null;
  imported_at: string;
  updated_at: string;
  status: SourceStatus;
  metadata_json: string;
};

export type PermissionScopeType = "file" | "directory" | "git_repo";

export type PermissionStatus = "active" | "revoked";

export type PermissionGrant = {
  id: string;
  scope_type: PermissionScopeType;
  path: string;
  status: PermissionStatus;
  granted_at: string;
  revoked_at?: string | null;
};

export type AddLocalSourceKind = "file" | "directory" | "git_repo";

export type AddLocalSourceRequest = {
  path: string;
  source_kind?: AddLocalSourceKind | null;
};

export type AddLocalSourceResult = {
  sources: SourceRecord[];
  permission: PermissionGrant;
};

export type AddUrlSourceRequest = {
  url: string;
};

export type AddUrlSourceResult = {
  source: SourceRecord;
};

export type ListSourcesRequest = {
  status?: SourceStatus | null;
};

export type ListSourcesResult = {
  sources: SourceRecord[];
};

export type RevokePermissionRequest = {
  permission_id: string;
};

export type RevokePermissionResult = {
  permission: PermissionGrant;
};

export type RescanSourceScopeRequest = {
  permission_id: string;
};

export type RescanSourceScopeResult = {
  sources: SourceRecord[];
};

export type ChunkRecord = {
  id: string;
  source_id: string;
  chunk_index: number;
  text: string;
  token_count?: number | null;
  locator_json: string;
  content_hash: string;
  created_at: string;
};

export type JobRecord = {
  id: string;
  job_type: string;
  status: string;
  payload_json: string;
  error_json?: string | null;
  attempts: number;
  created_at: string;
  updated_at: string;
  started_at?: string | null;
  finished_at?: string | null;
};

export type ParseSourceRequest = {
  source_id: string;
};

export type ParseSourceResult = {
  job: JobRecord;
  chunks: ChunkRecord[];
  preview: string;
};

export type ListSourceChunksRequest = {
  source_id: string;
};

export type ListSourceChunksResult = {
  chunks: ChunkRecord[];
  preview: string;
};

export type MemorySourceRef = {
  source_id: string;
  chunk_id?: string | null;
  quote: string;
  locator_json: string;
};

export type MemoryRecord = {
  id: string;
  memory_type: string;
  canonical_text: string;
  confidence: number;
  freshness_score: number;
  status: string;
  created_at: string;
  updated_at: string;
  metadata_json: string;
  source_refs: MemorySourceRef[];
  version_count: number;
};

export type MemorySearchResult = {
  memory: MemoryRecord;
  score: number;
  reason: string;
};

export type ExtractMemoriesRequest = {
  source_id: string;
};

export type ExtractMemoriesResult = {
  job: JobRecord;
  memories: MemoryRecord[];
};

export type SearchMemoriesRequest = {
  query: string;
  limit: number;
  canonical_only: boolean;
  memory_types: string[];
};

export type SearchMemoriesResult = {
  results: MemorySearchResult[];
};

export type ConflictRecord = {
  id: string;
  conflict_type: string;
  status: string;
  canonical_memory_id?: string | null;
  candidate_memory_ids: string[];
  candidate_memories: MemoryRecord[];
  resolution_note?: string | null;
  created_at: string;
  resolved_at?: string | null;
};

export type DetectConflictsRequest = {
  memory_type: string;
};

export type DetectConflictsResult = {
  conflicts: ConflictRecord[];
};

export type ResolveConflictRequest = {
  conflict_id: string;
  canonical_memory_id: string;
  resolution_note?: string | null;
};

export type ResolveConflictResult = {
  conflict: ConflictRecord;
  superseded_memory_ids: string[];
};

export type McpClientStatus = "active" | "disabled";

export type McpClientConfig = {
  id: string;
  display_name: string;
  status: McpClientStatus;
  token_hash?: string | null;
  source_ids: string[];
  memory_types: string[];
  allow_stale: boolean;
  allow_conflicts: boolean;
  created_at: string;
  updated_at: string;
  last_rotated_at?: string | null;
};

export type ListMcpClientsResult = {
  clients: McpClientConfig[];
};

export type RotateMcpClientTokenRequest = {
  client_id: string;
  display_name?: string | null;
};

export type RotateMcpClientTokenResult = {
  client: McpClientConfig;
  token: string;
};

export type UpdateMcpClientScopeRequest = {
  client_id: string;
  source_ids: string[];
  memory_types: string[];
  allow_stale: boolean;
  allow_conflicts: boolean;
};

export type UpdateMcpClientScopeResult = {
  client: McpClientConfig;
};

export type RevokeMcpSourceScopeRequest = {
  client_id: string;
  source_id: string;
};

export type VaultExportManifest = {
  schema_version: number;
  generated_at: string;
  source_count: number;
  chunk_count: number;
  memory_count: number;
  conflict_count: number;
  job_count: number;
  mcp_call_count: number;
  mcp_clients: unknown;
  provider_settings: unknown;
};

export type VaultExportResult = {
  path: string;
  manifest: VaultExportManifest;
};

export type EvalQuestion = {
  id: string;
  query: string;
  expected_memory_ids: string[];
  expected_source_ids: string[];
  stale_memory_ids: string[];
  conflict_memory_ids?: string[];
  include_non_canonical?: boolean;
};

export type EvalQuestionSet = {
  id: string;
  name: string;
  questions: EvalQuestion[];
};

export type EvalMetrics = {
  retrieval_hit_rate: number;
  citation_accuracy: number;
  stale_context_miss_rate: number;
  conflict_safe_answer_rate: number;
};

export type EvalFailureCase = {
  question_id: string;
  query: string;
  expected_memory_ids: string[];
  expected_source_ids: string[];
  returned_memory_ids: string[];
  reason: string;
  action: string;
};

export type EvalQuestionResult = {
  question_id: string;
  query: string;
  returned_memory_ids: string[];
  returned_source_ids: string[];
  retrieval_hit: boolean;
  citation_accurate: boolean;
  stale_context_missed: boolean;
  conflict_safe: boolean;
};

export type EvalReport = {
  id: string;
  question_set_id: string;
  question_set_name: string;
  generated_at: string;
  metrics: EvalMetrics;
  question_results: EvalQuestionResult[];
  failure_cases: EvalFailureCase[];
  path: string;
};

export type RunEvalRequest = {
  question_set?: EvalQuestionSet | null;
};

export function getAppBootState(): Promise<AppBootState> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      status: "vault_ready",
      vault: demoVault,
    });
  }

  return invoke<AppBootState>("get_app_boot_state");
}

export function pickVaultDirectory(): Promise<PickVaultDirectoryResult | null> {
  if (!isTauriRuntime()) {
    return Promise.resolve(null);
  }

  return invoke<PickVaultDirectoryResult | null>("pick_vault_directory");
}

export function pickSourceFile(): Promise<PickSourceFileResult | null> {
  if (!isTauriRuntime()) {
    return Promise.resolve(null);
  }

  return invoke<PickSourceFileResult | null>("pick_source_file");
}

export function createVault(
  request: CreateVaultRequest,
): Promise<CreateVaultResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      vault: {
        ...demoVault,
        path: request.path,
        display_name: request.display_name ?? demoVault.display_name,
      },
    });
  }

  return invoke<CreateVaultResult>("create_vault", { request });
}

export function openExistingVault(
  request: OpenExistingVaultRequest,
): Promise<OpenExistingVaultResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      vault: {
        ...demoVault,
        path: request.path,
      },
    });
  }

  return invoke<OpenExistingVaultResult>("open_existing_vault", { request });
}

export function getCurrentVault(): Promise<VaultInfo> {
  if (!isTauriRuntime()) {
    return Promise.resolve(demoVault);
  }

  return invoke<VaultInfo>("get_current_vault");
}

export function addLocalSource(
  request: AddLocalSourceRequest,
): Promise<AddLocalSourceResult> {
  if (!isTauriRuntime()) {
    const source = DEMO_SOURCES[0];

    if (!source) {
      return Promise.reject(browserPreviewError);
    }

    return Promise.resolve({
      sources: [source],
      permission: {
        id: "perm_browser_preview",
        scope_type:
          request.source_kind === "git_repo"
            ? "git_repo"
            : request.source_kind === "directory"
              ? "directory"
              : "file",
        path: request.path,
        status: "active",
        granted_at: demoVault.updated_at,
      },
    });
  }

  return invoke<AddLocalSourceResult>("add_local_source", { request });
}

export function addUrlSource(
  request: AddUrlSourceRequest,
): Promise<AddUrlSourceResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      source: {
        id: "src_browser_url",
        source_type: "url",
        uri: request.url,
        title: request.url,
        content_hash: "hash_browser_url",
        imported_at: demoVault.updated_at,
        updated_at: demoVault.updated_at,
        status: "registered",
        metadata_json: JSON.stringify({ chunks: 3, permission: "active" }),
      },
    });
  }

  return invoke<AddUrlSourceResult>("add_url_source", { request });
}

export function listSources(
  request?: ListSourcesRequest,
): Promise<ListSourcesResult> {
  if (!isTauriRuntime()) {
    const sources = request?.status
      ? DEMO_SOURCES.filter((source) => source.status === request.status)
      : DEMO_SOURCES;

    return Promise.resolve({ sources });
  }

  return invoke<ListSourcesResult>("list_sources", { request: request ?? null });
}

export function revokePermission(
  request: RevokePermissionRequest,
): Promise<RevokePermissionResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      permission: {
        id: request.permission_id,
        scope_type: "file",
        path: "/browser-preview",
        status: "revoked",
        granted_at: demoVault.updated_at,
        revoked_at: demoVault.updated_at,
      },
    });
  }

  return invoke<RevokePermissionResult>("revoke_permission", { request });
}

export function rescanSourceScope(
  request: RescanSourceScopeRequest,
): Promise<RescanSourceScopeResult> {
  if (!isTauriRuntime()) {
    void request;
    return Promise.resolve({ sources: DEMO_SOURCES });
  }

  return invoke<RescanSourceScopeResult>("rescan_source_scope", { request });
}

export function parseSource(
  request: ParseSourceRequest,
): Promise<ParseSourceResult> {
  if (!isTauriRuntime()) {
    const chunks = demoChunksForSource(request.source_id);
    return Promise.resolve({
      job: demoJob("succeeded", request.source_id),
      chunks,
      preview: chunks.map((chunk) => chunk.text).join("\n\n"),
    });
  }

  return invoke<ParseSourceResult>("parse_source", { request });
}

export function listSourceChunks(
  request: ListSourceChunksRequest,
): Promise<ListSourceChunksResult> {
  if (!isTauriRuntime()) {
    const chunks = demoChunksForSource(request.source_id);
    return Promise.resolve({
      chunks,
      preview: chunks.map((chunk) => chunk.text).join("\n\n"),
    });
  }

  return invoke<ListSourceChunksResult>("list_source_chunks", { request });
}

export function extractMemories(
  request: ExtractMemoriesRequest,
): Promise<ExtractMemoriesResult> {
  if (!isTauriRuntime()) {
    const memories = demoMemoryRecords();
    return Promise.resolve({
      job: demoJob("succeeded", request.source_id),
      memories,
    });
  }

  return invoke<ExtractMemoriesResult>("extract_memories", { request });
}

export function searchMemories(
  request: SearchMemoriesRequest,
): Promise<SearchMemoriesResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      results: searchDemoMemories({
        query: request.query,
        canonicalOnly: request.canonical_only,
        limit: request.limit,
      }).map((result) => ({
        score: result.score,
        reason: result.reason,
        memory: {
          id: result.memory.id,
          memory_type: result.memory.type,
          canonical_text: result.memory.statement,
          confidence: result.memory.confidence,
          freshness_score: result.memory.freshness,
          status: result.memory.canonicalStatus,
          created_at: result.memory.updatedAt,
          updated_at: result.memory.updatedAt,
          metadata_json: JSON.stringify({
            project_id: result.memory.project,
            tags: result.memory.tags,
          }),
          source_refs: result.memory.sourceRefs.map((sourceRef) => ({
            source_id: sourceRef.sourceId,
            chunk_id: sourceRef.chunkId,
            quote: sourceRef.quote,
            locator_json: JSON.stringify({
              source: sourceRef.source,
              locator: sourceRef.locator,
            }),
          })),
          version_count: result.memory.canonicalStatus === "canonical" ? 2 : 1,
        },
      })),
    });
  }

  return invoke<SearchMemoriesResult>("search_memories_command", { request });
}

export function detectConflicts(
  request: DetectConflictsRequest,
): Promise<DetectConflictsResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      conflicts: demoConflictRecords(),
    });
  }

  return invoke<DetectConflictsResult>("detect_conflicts_command", { request });
}

export function resolveConflict(
  request: ResolveConflictRequest,
): Promise<ResolveConflictResult> {
  if (!isTauriRuntime()) {
    const conflict = demoConflictRecords().find((item) => item.id === request.conflict_id);

    if (!conflict) {
      return Promise.reject(browserPreviewError);
    }

    return Promise.resolve({
      conflict: {
        ...conflict,
        status: "resolved",
        canonical_memory_id: request.canonical_memory_id,
        resolution_note: request.resolution_note,
        resolved_at: demoVault.updated_at,
      },
      superseded_memory_ids: conflict.candidate_memory_ids.filter(
        (memoryId) => memoryId !== request.canonical_memory_id,
      ),
    });
  }

  return invoke<ResolveConflictResult>("resolve_conflict_command", { request });
}

export function listMcpClients(): Promise<ListMcpClientsResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({ clients: demoMcpClients() });
  }

  return invoke<ListMcpClientsResult>("list_mcp_clients");
}

export function rotateMcpClientToken(
  request: RotateMcpClientTokenRequest,
): Promise<RotateMcpClientTokenResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      client: {
        ...demoMcpClients()[0],
        id: request.client_id,
        display_name: request.display_name ?? "Cursor",
        last_rotated_at: demoVault.updated_at,
      },
      token: "bb_mcp_browser_preview_token",
    });
  }

  return invoke<RotateMcpClientTokenResult>("rotate_mcp_client_token", { request });
}

export function updateMcpClientScope(
  request: UpdateMcpClientScopeRequest,
): Promise<UpdateMcpClientScopeResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      client: {
        ...demoMcpClients()[0],
        id: request.client_id,
        source_ids: request.source_ids,
        memory_types: request.memory_types,
        allow_stale: request.allow_stale,
        allow_conflicts: request.allow_conflicts,
      },
    });
  }

  return invoke<UpdateMcpClientScopeResult>("update_mcp_client_scope", { request });
}

export function revokeMcpSourceScope(
  request: RevokeMcpSourceScopeRequest,
): Promise<UpdateMcpClientScopeResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      client: {
        ...demoMcpClients()[0],
        id: request.client_id,
        source_ids: demoMcpClients()[0].source_ids.filter(
          (sourceId) => sourceId !== request.source_id,
        ),
      },
    });
  }

  return invoke<UpdateMcpClientScopeResult>("revoke_mcp_source_scope", { request });
}

export function exportVault(): Promise<VaultExportResult> {
  if (!isTauriRuntime()) {
    return Promise.resolve({
      path: "/Users/suxiong/Bowerbird Vault/exports/vault-export-browser.json",
      manifest: {
        schema_version: 1,
        generated_at: demoVault.updated_at,
        source_count: DEMO_SOURCES.length,
        chunk_count: 42,
        memory_count: demoMemoryRecords().length,
        conflict_count: demoConflictRecords().length,
        job_count: 4,
        mcp_call_count: 12,
        mcp_clients: { clients: demoMcpClients().map(({ token_hash: _tokenHash, ...client }) => client) },
        provider_settings: { providers: [] },
      },
    });
  }

  return invoke<VaultExportResult>("export_vault");
}

export function runEval(request?: RunEvalRequest): Promise<EvalReport> {
  if (!isTauriRuntime()) {
    const demoReport = runDemoEval(DEMO_EVAL_QUESTIONS);

    return Promise.resolve({
      id: "eval_browser_preview",
      question_set_id: "eval_portfolio_demo",
      question_set_name: "Portfolio demo questions",
      generated_at: demoVault.updated_at,
      metrics: {
        retrieval_hit_rate: demoReport.metrics.retrievalHitRate,
        citation_accuracy: demoReport.metrics.citationAccuracy,
        stale_context_miss_rate: demoReport.metrics.staleContextMissRate,
        conflict_safe_answer_rate: demoReport.metrics.conflictSafeAnswerRate,
      },
      question_results: DEMO_EVAL_QUESTIONS.map((question) => ({
        question_id: question.id,
        query: question.query,
        returned_memory_ids: [question.expectedMemoryId],
        returned_source_ids: [],
        retrieval_hit: true,
        citation_accurate: true,
        stale_context_missed: true,
        conflict_safe: true,
      })),
      failure_cases: demoReport.failureCases.map((failure, index) => ({
        question_id: `failure_${index}`,
        query: failure.question,
        expected_memory_ids: [failure.expected],
        expected_source_ids: [],
        returned_memory_ids: [failure.retrieved],
        reason: failure.action,
        action: failure.action,
      })),
      path: "/Users/suxiong/Bowerbird Vault/exports/eval-reports/eval-browser.json",
    });
  }

  return invoke<EvalReport>("run_eval", { request: request ?? null });
}

const demoVault: VaultInfo = {
  id: "vault_browser_preview",
  path: "/Users/suxiong/Bowerbird Vault",
  display_name: "Bowerbird Demo Vault",
  schema_version: 1,
  created_at: "2026-05-30T10:00:00+08:00",
  updated_at: "2026-05-30T14:30:00+08:00",
};

const browserPreviewError: AppError = {
  code: "DIALOG_CANCELED",
  message: "This action is only available in the Tauri desktop runtime.",
  recovery_hint: "Open the desktop app to use native file permissions.",
};

function isTauriRuntime() {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window
  );
}

function demoChunksForSource(sourceId: string): ChunkRecord[] {
  const source = DEMO_SOURCES.find((item) => item.id === sourceId) ?? DEMO_SOURCES[0];
  const sourceLabel = source?.title ?? "demo-source.md";
  const createdAt = demoVault.updated_at;

  return [
    {
      id: `chunk_${sourceId}_0`,
      source_id: sourceId,
      chunk_index: 0,
      text: "Bowerbird 的核心产品形态是本地优先桌面应用，资料默认留在用户本机。",
      token_count: 24,
      locator_json: JSON.stringify({
        kind: "markdown",
        source: sourceLabel,
        heading: "产品一句话",
        start_line: 1,
        end_line: 8,
      }),
      content_hash: "hash_demo_chunk_0",
      created_at: createdAt,
    },
    {
      id: `chunk_${sourceId}_1`,
      source_id: sourceId,
      chunk_index: 1,
      text: "MVP 需要把导入、解析、切块、抽取、搜索、冲突处理、MCP 和 Eval 串成闭环。",
      token_count: 29,
      locator_json: JSON.stringify({
        kind: "markdown",
        source: sourceLabel,
        heading: "MVP 目标",
        start_line: 22,
        end_line: 36,
      }),
      content_hash: "hash_demo_chunk_1",
      created_at: createdAt,
    },
  ];
}

function demoJob(status: string, sourceId: string): JobRecord {
  return {
    id: `job_parse_${sourceId}`,
    job_type: "parse_source",
    status,
    payload_json: JSON.stringify({ source_id: sourceId }),
    error_json: null,
    attempts: 1,
    created_at: demoVault.updated_at,
    updated_at: demoVault.updated_at,
    started_at: demoVault.updated_at,
    finished_at: demoVault.updated_at,
  };
}

function demoMemoryRecords(): MemoryRecord[] {
  return searchDemoMemories({
    query: "Bowerbird local-first MCP",
    canonicalOnly: true,
    limit: 4,
  }).map((result) => ({
    id: result.memory.id,
    memory_type: result.memory.type,
    canonical_text: result.memory.statement,
    confidence: result.memory.confidence,
    freshness_score: result.memory.freshness,
    status: result.memory.canonicalStatus,
    created_at: result.memory.updatedAt,
    updated_at: result.memory.updatedAt,
    metadata_json: JSON.stringify({ project_id: result.memory.project }),
    source_refs: result.memory.sourceRefs.map((sourceRef) => ({
      source_id: sourceRef.sourceId,
      chunk_id: sourceRef.chunkId,
      quote: sourceRef.quote,
      locator_json: JSON.stringify({
        source: sourceRef.source,
        locator: sourceRef.locator,
      }),
    })),
    version_count: 1,
  }));
}

function demoConflictRecords(): ConflictRecord[] {
  const memories = demoMemoryRecords();
  const first = memories[0];
  const second = memories[1];

  if (!first || !second) {
    return [];
  }

  return [
    {
      id: "conflict_browser_preview",
      conflict_type: "claim_status",
      status: "open",
      canonical_memory_id: null,
      candidate_memory_ids: [first.id, second.id],
      candidate_memories: [first, second],
      resolution_note: null,
      created_at: demoVault.updated_at,
      resolved_at: null,
    },
  ];
}

function demoMcpClients(): McpClientConfig[] {
  return [
    {
      id: "cursor",
      display_name: "Cursor",
      status: "active",
      token_hash: "hash_redacted_in_exports",
      source_ids: ["src_product_definition", "src_mvp_prototype", "src_git_repo"],
      memory_types: ["project", "decision", "claim", "todo"],
      allow_stale: false,
      allow_conflicts: false,
      created_at: demoVault.created_at,
      updated_at: demoVault.updated_at,
      last_rotated_at: demoVault.updated_at,
    },
  ];
}
