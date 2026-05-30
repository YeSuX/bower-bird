use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::{
    chunking::{parse_source_to_chunks, preview_text, ChunkRecord, ChunkStore},
    config::AppConfigStore,
    conflicts::{detect_conflicts, resolve_conflict, ConflictRecord},
    db::initialize_vault_database,
    errors::{AppError, AppErrorCode},
    eval::{
        default_question_set, run_eval as run_eval_report, EvalQuestionSet, EvalReport,
    },
    export::{export_vault_manifest, VaultExportResult},
    jobs::{JobRecord, JobStore},
    memory::{extract_memories_for_source, search_memories, MemoryRecord, MemorySearchResult},
    mcp::{
        get_project_summary as run_mcp_get_project_summary,
        list_recent_decisions as run_mcp_list_recent_decisions,
        search_context as run_mcp_search_context,
        ProjectSummaryToolRequest, ProjectSummaryToolResponse, RecentDecisionsToolRequest,
        RecentDecisionsToolResponse, SearchContextToolRequest, SearchContextToolResponse,
    },
    permissions::{PermissionGrant, PermissionScopeType, PermissionStore},
    security::{McpClientConfig, McpClientScopeUpdate, McpClientStore},
    sources::registry::{
        register_directory_sources, register_file_source, register_git_repo_source,
        register_url_source, rescan_permission_scope, SourceRecord, SourceRegistry,
    },
    vault::{
        bootstrap::{bootstrap_vault, VaultBootstrapRequest, VaultInfo},
        manifest::read_manifest,
    },
};

const APP_CONFIG_FILE_NAME: &str = "app-config.json";

/// 返回当前 Rust crate 的版本号。
///
/// 这是 Task 0.2 的最小 Tauri command，用来验证 command 注册链路：
/// `commands.rs` -> `app.rs` -> `tauri::Builder::invoke_handler`。
#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// 前端启动时需要的 boot state。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AppBootStateResponse {
    NeedsOnboarding {
        recent_vaults: Vec<String>,
    },
    VaultReady {
        vault: VaultInfo,
    },
    VaultUnavailable {
        last_vault_path: String,
        reason: String,
        recent_vaults: Vec<String>,
    },
}

/// 系统目录选择器返回值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickVaultDirectoryResult {
    pub path: String,
}

/// 系统文件选择器返回值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickSourceFileResult {
    pub path: String,
}

/// 创建 vault 的 command 请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateVaultRequest {
    pub path: String,
    pub display_name: Option<String>,
}

/// 创建 vault 的 command 返回。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateVaultResult {
    pub vault: VaultInfo,
}

/// 打开已有 vault 的 command 请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExistingVaultRequest {
    pub path: String,
}

/// 打开已有 vault 的 command 返回。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExistingVaultResult {
    pub vault: VaultInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AddLocalSourceKind {
    File,
    Directory,
    GitRepo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddLocalSourceRequest {
    pub path: String,
    pub source_kind: Option<AddLocalSourceKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddLocalSourceResult {
    pub sources: Vec<SourceRecord>,
    pub permission: PermissionGrant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddUrlSourceRequest {
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddUrlSourceResult {
    pub source: SourceRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSourcesRequest {
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSourcesResult {
    pub sources: Vec<SourceRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokePermissionRequest {
    pub permission_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokePermissionResult {
    pub permission: PermissionGrant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RescanSourceScopeRequest {
    pub permission_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RescanSourceScopeResult {
    pub sources: Vec<SourceRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseSourceRequest {
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseSourceResult {
    pub job: JobRecord,
    pub chunks: Vec<ChunkRecord>,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSourceChunksRequest {
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSourceChunksResult {
    pub chunks: Vec<ChunkRecord>,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractMemoriesRequest {
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractMemoriesResult {
    pub job: JobRecord,
    pub memories: Vec<MemoryRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchMemoriesRequest {
    pub query: String,
    pub limit: usize,
    pub canonical_only: bool,
    pub memory_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchMemoriesResult {
    pub results: Vec<MemorySearchResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectConflictsRequest {
    pub memory_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectConflictsResult {
    pub conflicts: Vec<ConflictRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveConflictRequest {
    pub conflict_id: String,
    pub canonical_memory_id: String,
    pub resolution_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolveConflictResult {
    pub conflict: ConflictRecord,
    pub superseded_memory_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListMcpClientsResult {
    pub clients: Vec<McpClientConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotateMcpClientTokenRequest {
    pub client_id: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RotateMcpClientTokenResult {
    pub client: McpClientConfig,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateMcpClientScopeRequest {
    pub client_id: String,
    pub source_ids: Vec<String>,
    pub memory_types: Vec<String>,
    pub allow_stale: bool,
    pub allow_conflicts: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateMcpClientScopeResult {
    pub client: McpClientConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokeMcpSourceScopeRequest {
    pub client_id: String,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunEvalRequest {
    pub question_set: Option<EvalQuestionSet>,
}

/// 获取 app boot state。
#[tauri::command]
pub fn get_app_boot_state(app: AppHandle) -> Result<AppBootStateResponse, AppError> {
    let store = app_config_store(&app)?;
    get_app_boot_state_from_store(&store)
}

/// 打开系统目录选择器。
///
/// 用户取消选择时返回 `Ok(None)`，不把取消当成错误。
#[tauri::command]
pub async fn pick_vault_directory(
    app: AppHandle,
) -> Result<Option<PickVaultDirectoryResult>, AppError> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };

    let path = folder.into_path().map_err(|error| {
        AppError::new(
            AppErrorCode::DialogCanceled,
            "Selected folder could not be converted to a local path.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a local folder on this device.")
    })?;

    Ok(Some(PickVaultDirectoryResult {
        path: path.to_string_lossy().to_string(),
    }))
}

/// 打开系统文件选择器，用于导入 Markdown 或 PDF。
#[tauri::command]
pub async fn pick_source_file(app: AppHandle) -> Result<Option<PickSourceFileResult>, AppError> {
    let Some(file) = app.dialog().file().blocking_pick_file() else {
        return Ok(None);
    };

    let path = file.into_path().map_err(|error| {
        AppError::new(
            AppErrorCode::DialogCanceled,
            "Selected file could not be converted to a local path.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Choose a local Markdown or PDF file on this device.")
    })?;

    Ok(Some(PickSourceFileResult {
        path: path.to_string_lossy().to_string(),
    }))
}

/// 创建新 vault。
#[tauri::command]
pub fn create_vault(
    app: AppHandle,
    request: CreateVaultRequest,
) -> Result<CreateVaultResult, AppError> {
    let store = app_config_store(&app)?;
    create_vault_with_store(request, &store, generate_vault_id(), current_timestamp())
}

/// 打开已有 vault。
#[tauri::command]
pub fn open_existing_vault(
    app: AppHandle,
    request: OpenExistingVaultRequest,
) -> Result<OpenExistingVaultResult, AppError> {
    let store = app_config_store(&app)?;
    open_existing_vault_with_store(request, &store, current_timestamp())
}

/// 获取当前 vault。
#[tauri::command]
pub fn get_current_vault(app: AppHandle) -> Result<VaultInfo, AppError> {
    let store = app_config_store(&app)?;
    get_current_vault_from_store(&store)
}

/// 添加本地文件、目录或 Git repo source。
#[tauri::command]
pub fn add_local_source(
    app: AppHandle,
    request: AddLocalSourceRequest,
) -> Result<AddLocalSourceResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    add_local_source_to_vault(&vault_path, request, current_timestamp())
}

/// 添加 URL source。
#[tauri::command]
pub fn add_url_source(
    app: AppHandle,
    request: AddUrlSourceRequest,
) -> Result<AddUrlSourceResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let source = register_url_source(&vault_path, &request.url, &current_timestamp())?;

    Ok(AddUrlSourceResult { source })
}

/// 查询当前 vault 的 source 列表。
#[tauri::command]
pub fn list_sources(
    app: AppHandle,
    request: Option<ListSourcesRequest>,
) -> Result<ListSourcesResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let status = request.and_then(|request| request.status);
    let sources = SourceRegistry::open(&vault_path)?.list_sources(status.as_deref())?;

    Ok(ListSourcesResult { sources })
}

/// 撤销一条本地路径授权，并把覆盖范围内的 source 标记为权限已撤销。
#[tauri::command]
pub fn revoke_permission(
    app: AppHandle,
    request: RevokePermissionRequest,
) -> Result<RevokePermissionResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let permission =
        PermissionStore::new(&vault_path).revoke(&request.permission_id, current_timestamp())?;
    SourceRegistry::open(&vault_path)?.mark_sources_permission_revoked(&permission.path)?;

    Ok(RevokePermissionResult { permission })
}

/// 重新扫描某条仍然有效的本地授权。
#[tauri::command]
pub fn rescan_source_scope(
    app: AppHandle,
    request: RescanSourceScopeRequest,
) -> Result<RescanSourceScopeResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let sources =
        rescan_permission_scope(&vault_path, &request.permission_id, &current_timestamp())?;

    Ok(RescanSourceScopeResult { sources })
}

/// 解析一个 source 并把结果切块保存到当前 vault。
#[tauri::command]
pub fn parse_source(
    app: AppHandle,
    request: ParseSourceRequest,
) -> Result<ParseSourceResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    parse_source_in_vault(&vault_path, request, current_timestamp())
}

/// 查询某个 source 已保存的 chunks，用于 source preview。
#[tauri::command]
pub fn list_source_chunks(
    app: AppHandle,
    request: ListSourceChunksRequest,
) -> Result<ListSourceChunksResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    list_source_chunks_in_vault(&vault_path, request)
}

#[tauri::command]
pub fn extract_memories(
    app: AppHandle,
    request: ExtractMemoriesRequest,
) -> Result<ExtractMemoriesResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    extract_memories_in_vault(&vault_path, request, current_timestamp())
}

#[tauri::command]
pub fn search_memories_command(
    app: AppHandle,
    request: SearchMemoriesRequest,
) -> Result<SearchMemoriesResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    search_memories_in_vault(&vault_path, request)
}

#[tauri::command]
pub fn detect_conflicts_command(
    app: AppHandle,
    request: DetectConflictsRequest,
) -> Result<DetectConflictsResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    detect_conflicts_in_vault(&vault_path, request, current_timestamp())
}

#[tauri::command]
pub fn resolve_conflict_command(
    app: AppHandle,
    request: ResolveConflictRequest,
) -> Result<ResolveConflictResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    resolve_conflict_in_vault(&vault_path, request, current_timestamp())
}

#[tauri::command]
pub fn list_mcp_clients(app: AppHandle) -> Result<ListMcpClientsResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let clients = McpClientStore::new(vault_path).load()?.clients;

    Ok(ListMcpClientsResult { clients })
}

#[tauri::command]
pub fn rotate_mcp_client_token(
    app: AppHandle,
    request: RotateMcpClientTokenRequest,
) -> Result<RotateMcpClientTokenResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let result = McpClientStore::new(vault_path).rotate_token(
        &request.client_id,
        request.display_name.as_deref(),
        &current_timestamp(),
    )?;

    Ok(RotateMcpClientTokenResult {
        client: result.client,
        token: result.token,
    })
}

#[tauri::command]
pub fn update_mcp_client_scope(
    app: AppHandle,
    request: UpdateMcpClientScopeRequest,
) -> Result<UpdateMcpClientScopeResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let client = McpClientStore::new(vault_path).update_scope(
        McpClientScopeUpdate {
            client_id: request.client_id,
            source_ids: request.source_ids,
            memory_types: request.memory_types,
            allow_stale: request.allow_stale,
            allow_conflicts: request.allow_conflicts,
        },
        &current_timestamp(),
    )?;

    Ok(UpdateMcpClientScopeResult { client })
}

#[tauri::command]
pub fn revoke_mcp_source_scope(
    app: AppHandle,
    request: RevokeMcpSourceScopeRequest,
) -> Result<UpdateMcpClientScopeResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let client = McpClientStore::new(vault_path).revoke_source_scope(
        &request.client_id,
        &request.source_id,
        &current_timestamp(),
    )?;

    Ok(UpdateMcpClientScopeResult { client })
}

#[tauri::command]
pub fn export_vault(app: AppHandle) -> Result<VaultExportResult, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    export_vault_manifest(&vault_path, &current_timestamp())
}

#[tauri::command]
pub fn mcp_search_context(
    app: AppHandle,
    request: SearchContextToolRequest,
) -> Result<SearchContextToolResponse, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    run_mcp_search_context(&vault_path, request, &current_timestamp())
}

#[tauri::command]
pub fn mcp_get_project_summary(
    app: AppHandle,
    request: ProjectSummaryToolRequest,
) -> Result<ProjectSummaryToolResponse, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    run_mcp_get_project_summary(&vault_path, request, &current_timestamp())
}

#[tauri::command]
pub fn mcp_list_recent_decisions(
    app: AppHandle,
    request: RecentDecisionsToolRequest,
) -> Result<RecentDecisionsToolResponse, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    run_mcp_list_recent_decisions(&vault_path, request, &current_timestamp())
}

#[tauri::command]
pub fn run_eval(app: AppHandle, request: Option<RunEvalRequest>) -> Result<EvalReport, AppError> {
    let store = app_config_store(&app)?;
    let vault_path = current_vault_path_from_store(&store)?;
    let question_set = request
        .and_then(|request| request.question_set)
        .unwrap_or_else(default_question_set);
    run_eval_report(&vault_path, question_set, &current_timestamp())
}

pub fn get_app_boot_state_from_store(
    store: &AppConfigStore,
) -> Result<AppBootStateResponse, AppError> {
    let config = store.load()?;

    let Some(last_vault_path) = config.last_opened_vault_path.clone() else {
        return Ok(AppBootStateResponse::NeedsOnboarding {
            recent_vaults: config.recent_vaults,
        });
    };

    match vault_info_from_path(Path::new(&last_vault_path)) {
        Ok(vault) => {
            initialize_vault_database(&vault.path)?;
            Ok(AppBootStateResponse::VaultReady { vault })
        }
        Err(error) => Ok(AppBootStateResponse::VaultUnavailable {
            last_vault_path,
            reason: boot_unavailable_reason(&error).to_string(),
            recent_vaults: config.recent_vaults,
        }),
    }
}

pub fn create_vault_with_store(
    request: CreateVaultRequest,
    store: &AppConfigStore,
    vault_id: String,
    created_at: String,
) -> Result<CreateVaultResult, AppError> {
    let mut bootstrap_request =
        VaultBootstrapRequest::new(PathBuf::from(&request.path), vault_id, created_at);

    if let Some(display_name) = request.display_name {
        bootstrap_request.display_name = display_name;
    }

    let vault = bootstrap_vault(&bootstrap_request)?;
    initialize_vault_database(&vault.path)?;
    store.record_opened_vault(&vault.path, vault.updated_at.clone())?;

    Ok(CreateVaultResult { vault })
}

pub fn open_existing_vault_with_store(
    request: OpenExistingVaultRequest,
    store: &AppConfigStore,
    opened_at: String,
) -> Result<OpenExistingVaultResult, AppError> {
    let vault_path = PathBuf::from(request.path);
    let vault = vault_info_from_path(&vault_path)?;
    initialize_vault_database(&vault.path)?;
    store.record_opened_vault(&vault_path, opened_at)?;

    Ok(OpenExistingVaultResult { vault })
}

pub fn get_current_vault_from_store(store: &AppConfigStore) -> Result<VaultInfo, AppError> {
    let config = store.load()?;
    let Some(last_vault_path) = config.last_opened_vault_path else {
        return Err(AppError::new(
            AppErrorCode::VaultPathNotFound,
            "No current vault is recorded in app config.",
        )
        .with_recovery_hint("Create or open a vault first."));
    };

    let vault = vault_info_from_path(Path::new(&last_vault_path))?;
    initialize_vault_database(&vault.path)?;

    Ok(vault)
}

pub fn add_local_source_to_vault(
    vault_path: &Path,
    request: AddLocalSourceRequest,
    now: String,
) -> Result<AddLocalSourceResult, AppError> {
    let source_path = PathBuf::from(&request.path);
    let kind = infer_local_source_kind(&source_path, request.source_kind)?;
    let permission_store = PermissionStore::new(vault_path);
    let permission = permission_store.grant(
        permission_scope_for_source_kind(&kind),
        &source_path,
        now.clone(),
    )?;

    let sources = match kind {
        AddLocalSourceKind::File => vec![register_file_source(vault_path, &source_path, &now)?],
        AddLocalSourceKind::Directory => {
            register_directory_sources(vault_path, &source_path, &now)?
        }
        AddLocalSourceKind::GitRepo => {
            vec![register_git_repo_source(vault_path, &source_path, &now)?]
        }
    };

    Ok(AddLocalSourceResult {
        sources,
        permission,
    })
}

pub fn parse_source_in_vault(
    vault_path: &Path,
    request: ParseSourceRequest,
    now: String,
) -> Result<ParseSourceResult, AppError> {
    let payload_json = serde_json::json!({ "source_id": request.source_id }).to_string();
    let job_store = JobStore::open(vault_path)?;
    let job = job_store.create_queued("parse_source", &payload_json, &now)?;
    let job = job_store.mark_running(&job.id, &now)?;

    match parse_source_to_chunks(vault_path, &request.source_id, &now) {
        Ok(chunks) => {
            let job = job_store.mark_succeeded(&job.id, &now)?;
            let preview = preview_text(&chunks);
            Ok(ParseSourceResult {
                job,
                chunks,
                preview,
            })
        }
        Err(error) => {
            let error_json = serde_json::json!({
                "code": format!("{:?}", error.code),
                "message": error.message,
                "detail": error.detail
            })
            .to_string();
            let _ = job_store.mark_failed(&job.id, &error_json, &now);
            Err(error)
        }
    }
}

pub fn list_source_chunks_in_vault(
    vault_path: &Path,
    request: ListSourceChunksRequest,
) -> Result<ListSourceChunksResult, AppError> {
    let chunks = ChunkStore::open(vault_path)?.list_source_chunks(&request.source_id)?;
    let preview = preview_text(&chunks);

    Ok(ListSourceChunksResult { chunks, preview })
}

pub fn extract_memories_in_vault(
    vault_path: &Path,
    request: ExtractMemoriesRequest,
    now: String,
) -> Result<ExtractMemoriesResult, AppError> {
    let payload_json = serde_json::json!({ "source_id": request.source_id }).to_string();
    let job_store = JobStore::open(vault_path)?;
    let job = job_store.create_queued("extract_memories", &payload_json, &now)?;
    let job = job_store.mark_running(&job.id, &now)?;

    match extract_memories_for_source(vault_path, &request.source_id, &now) {
        Ok(memories) => {
            let job = job_store.mark_succeeded(&job.id, &now)?;
            Ok(ExtractMemoriesResult { job, memories })
        }
        Err(error) => {
            let error_json = serde_json::json!({
                "code": format!("{:?}", error.code),
                "message": error.message,
                "detail": error.detail
            })
            .to_string();
            let _ = job_store.mark_failed(&job.id, &error_json, &now);
            Err(error)
        }
    }
}

pub fn search_memories_in_vault(
    vault_path: &Path,
    request: SearchMemoriesRequest,
) -> Result<SearchMemoriesResult, AppError> {
    let limit = if request.limit == 0 {
        10
    } else {
        request.limit.min(50)
    };
    let results = search_memories(
        vault_path,
        &request.query,
        limit,
        request.canonical_only,
        &request.memory_types,
    )?;

    Ok(SearchMemoriesResult { results })
}

pub fn detect_conflicts_in_vault(
    vault_path: &Path,
    request: DetectConflictsRequest,
    now: String,
) -> Result<DetectConflictsResult, AppError> {
    let conflicts = detect_conflicts(vault_path, &request.memory_type, &now)?;
    Ok(DetectConflictsResult { conflicts })
}

pub fn resolve_conflict_in_vault(
    vault_path: &Path,
    request: ResolveConflictRequest,
    now: String,
) -> Result<ResolveConflictResult, AppError> {
    let outcome = resolve_conflict(
        vault_path,
        &request.conflict_id,
        &request.canonical_memory_id,
        request.resolution_note,
        &now,
    )?;

    Ok(ResolveConflictResult {
        conflict: outcome.conflict,
        superseded_memory_ids: outcome.superseded_memory_ids,
    })
}

fn app_config_store(app: &AppHandle) -> Result<AppConfigStore, AppError> {
    let config_dir = app.path().app_config_dir().map_err(|error| {
        AppError::new(
            AppErrorCode::ConfigReadFailed,
            "App config directory could not be resolved.",
        )
        .with_detail(error.to_string())
        .with_recovery_hint("Check that the application can access its local config directory.")
    })?;

    Ok(AppConfigStore::new(config_dir.join(APP_CONFIG_FILE_NAME)))
}

fn current_vault_path_from_store(store: &AppConfigStore) -> Result<PathBuf, AppError> {
    Ok(get_current_vault_from_store(store)?.path)
}

fn vault_info_from_path(vault_path: &Path) -> Result<VaultInfo, AppError> {
    let manifest = read_manifest(vault_path)?;
    Ok(VaultInfo::from_manifest(vault_path.to_path_buf(), manifest))
}

fn infer_local_source_kind(
    path: &Path,
    requested_kind: Option<AddLocalSourceKind>,
) -> Result<AddLocalSourceKind, AppError> {
    if let Some(kind) = requested_kind {
        return Ok(kind);
    }

    if !path.exists() {
        return Err(AppError::new(
            AppErrorCode::SourcePathNotFound,
            "Source path does not exist.",
        )
        .with_detail(path.to_string_lossy().to_string())
        .with_recovery_hint("Choose an existing local file, directory, or Git repo."));
    }

    if path.is_dir() && path.join(".git").exists() {
        return Ok(AddLocalSourceKind::GitRepo);
    }

    if path.is_dir() {
        return Ok(AddLocalSourceKind::Directory);
    }

    Ok(AddLocalSourceKind::File)
}

fn permission_scope_for_source_kind(kind: &AddLocalSourceKind) -> PermissionScopeType {
    match kind {
        AddLocalSourceKind::File => PermissionScopeType::File,
        AddLocalSourceKind::Directory => PermissionScopeType::Directory,
        AddLocalSourceKind::GitRepo => PermissionScopeType::GitRepo,
    }
}

fn boot_unavailable_reason(error: &AppError) -> &'static str {
    match error.code {
        AppErrorCode::VaultPathNotFound => "missing",
        AppErrorCode::VaultPathNotWritable => "permission_denied",
        AppErrorCode::VaultManifestInvalid => "invalid_manifest",
        _ => "missing",
    }
}

fn generate_vault_id() -> String {
    format!("vault_{}", timestamp_nanos())
}

fn current_timestamp() -> String {
    format!("unix:{}", timestamp_nanos())
}

fn timestamp_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after UNIX_EPOCH")
        .as_nanos()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::{
        commands::{
            create_vault_with_store, detect_conflicts_in_vault, extract_memories_in_vault,
            get_app_boot_state_from_store, get_current_vault_from_store,
            open_existing_vault_with_store, parse_source_in_vault, resolve_conflict_in_vault,
            search_memories_in_vault, AppBootStateResponse, CreateVaultRequest,
            DetectConflictsRequest, ExtractMemoriesRequest, OpenExistingVaultRequest,
            ParseSourceRequest, ResolveConflictRequest, SearchMemoriesRequest,
        },
        config::AppConfigStore,
        db::current_schema_version,
        errors::AppErrorCode,
        permissions::{PermissionScopeType, PermissionStore},
        sources::registry::{register_file_source, register_git_repo_source, register_url_source},
        vault::manifest::VaultManifest,
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-command-{name}-{nanos}"))
    }

    fn store_at(name: &str) -> AppConfigStore {
        AppConfigStore::new(unique_temp_path(name).join("app-config.json"))
    }

    #[test]
    fn boot_state_without_config_returns_needs_onboarding() {
        let store = store_at("missing-config");

        let state = get_app_boot_state_from_store(&store)
            .expect("missing config should be a recoverable boot state");

        assert_eq!(
            state,
            AppBootStateResponse::NeedsOnboarding {
                recent_vaults: Vec::new()
            }
        );
    }

    #[test]
    fn create_vault_writes_config_and_returns_vault_info() {
        let store = store_at("create-vault");
        let vault_path = unique_temp_path("new-vault");

        let result = create_vault_with_store(
            CreateVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
                display_name: Some("My Vault".to_string()),
            },
            &store,
            "vault_command_test".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        )
        .expect("create_vault should bootstrap and persist config");

        assert_eq!(result.vault.id, "vault_command_test");
        assert_eq!(result.vault.display_name, "My Vault");
        assert_eq!(
            store
                .load()
                .expect("config should be readable")
                .last_opened_vault_path,
            Some(vault_path.to_string_lossy().to_string())
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn open_existing_vault_records_it_as_current() {
        let store = store_at("open-vault");
        let vault_path = unique_temp_path("existing-vault");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        let manifest = VaultManifest::new(
            "vault_existing".to_string(),
            "Existing Vault".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        );
        fs::write(
            vault_path.join("bowerbird-vault.json"),
            serde_json::to_string_pretty(&manifest).expect("manifest should serialize"),
        )
        .expect("test should write manifest");

        let result = open_existing_vault_with_store(
            OpenExistingVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
            },
            &store,
            "2026-05-30T00:01:00Z".to_string(),
        )
        .expect("open_existing_vault should read manifest and persist config");

        assert_eq!(result.vault.id, "vault_existing");
        assert_eq!(
            store
                .load()
                .expect("config should be readable")
                .last_opened_vault_path,
            Some(vault_path.to_string_lossy().to_string())
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn boot_state_migrates_last_opened_vault_database() {
        let store = store_at("boot-migrates-db");
        let vault_path = unique_temp_path("boot-migrates-db-dir");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        let manifest = VaultManifest::new(
            "vault_boot_migrates_db".to_string(),
            "Boot Migrates DB".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        );
        fs::write(
            vault_path.join("bowerbird-vault.json"),
            serde_json::to_string_pretty(&manifest).expect("manifest should serialize"),
        )
        .expect("test should write manifest");
        store
            .record_opened_vault(&vault_path, "2026-05-30T00:00:00Z")
            .expect("test should write config");

        let state = get_app_boot_state_from_store(&store)
            .expect("valid last vault should boot successfully");

        assert_eq!(
            state,
            AppBootStateResponse::VaultReady {
                vault: crate::vault::bootstrap::VaultInfo::from_manifest(
                    vault_path.clone(),
                    manifest
                )
            }
        );
        assert_eq!(
            current_schema_version(&vault_path).expect("schema version should be readable"),
            1
        );

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn current_vault_uses_last_opened_config_path() {
        let store = store_at("current-vault");
        let vault_path = unique_temp_path("current-vault-dir");
        create_vault_with_store(
            CreateVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
                display_name: None,
            },
            &store,
            "vault_current".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        )
        .expect("create_vault should persist config");

        let result = get_current_vault_from_store(&store)
            .expect("current vault should load from app config");

        assert_eq!(result.id, "vault_current");

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn boot_state_reports_unavailable_when_last_vault_manifest_is_missing() {
        let store = store_at("missing-vault");
        let missing_vault = unique_temp_path("missing-vault-dir");
        store
            .record_opened_vault(&missing_vault, "2026-05-30T00:00:00Z")
            .expect("test should write last opened path");

        let state = get_app_boot_state_from_store(&store)
            .expect("missing vault should be represented as boot state");

        assert_eq!(
            state,
            AppBootStateResponse::VaultUnavailable {
                last_vault_path: missing_vault.to_string_lossy().to_string(),
                reason: "missing".to_string(),
                recent_vaults: vec![missing_vault.to_string_lossy().to_string()]
            }
        );
    }

    #[test]
    fn invalid_manifest_error_stays_structured() {
        let store = store_at("invalid-manifest");
        let vault_path = unique_temp_path("invalid-manifest-dir");
        fs::create_dir_all(&vault_path).expect("test should create vault dir");
        fs::write(vault_path.join("bowerbird-vault.json"), "{ broken")
            .expect("test should write invalid manifest");

        let error = open_existing_vault_with_store(
            OpenExistingVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
            },
            &store,
            "2026-05-30T00:01:00Z".to_string(),
        )
        .expect_err("invalid manifest should return AppError");

        assert_eq!(error.code, AppErrorCode::VaultManifestInvalid);

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn parse_markdown_source_creates_succeeded_job_and_preview_chunks() {
        let store = store_at("parse-markdown");
        let vault_path = unique_temp_path("parse-markdown-vault");
        create_vault_with_store(
            CreateVaultRequest {
                path: vault_path.to_string_lossy().to_string(),
                display_name: None,
            },
            &store,
            "vault_parse_markdown".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        )
        .expect("test vault should be created");
        let source_dir = unique_temp_path("parse-markdown-source");
        fs::create_dir_all(&source_dir).expect("test source dir should be created");
        let source_path = source_dir.join("project.md");
        fs::write(
            &source_path,
            "# Bowerbird\n\nLocal-first context vault.\n\n## Decisions\n\nUse MCP with citations.",
        )
        .expect("test markdown should be written");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::File,
                &source_path,
                "2026-05-30T00:00:01Z".to_string(),
            )
            .expect("source permission should be granted");
        let source = register_file_source(&vault_path, &source_path, "2026-05-30T00:00:02Z")
            .expect("source should register");

        let result = parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("markdown parsing should succeed");

        assert_eq!(result.job.status, "succeeded");
        assert_eq!(result.chunks.len(), 2);
        assert!(result.chunks[0].text.contains("Local-first context vault"));
        assert!(result.chunks[0].locator_json.contains("Bowerbird"));
        assert!(result.preview.contains("Use MCP with citations"));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn parse_git_repo_source_reads_readme_and_persists_chunks() {
        let vault_path = unique_temp_path("parse-git-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let repo_path = unique_temp_path("parse-git-repo");
        fs::create_dir_all(repo_path.join(".git")).expect("git marker should be created");
        fs::write(repo_path.join("README.md"), "# Repo\n\nREADME chunk text.")
            .expect("README should be written");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::GitRepo,
                &repo_path,
                "2026-05-30T00:00:01Z".to_string(),
            )
            .expect("git permission should be granted");
        let source = register_git_repo_source(&vault_path, &repo_path, "2026-05-30T00:00:02Z")
            .expect("git repo should register");

        let result = parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("git README parsing should succeed");

        assert_eq!(result.job.status, "succeeded");
        assert_eq!(result.chunks.len(), 1);
        assert_eq!(result.chunks[0].chunk_index, 0);
        assert!(result.chunks[0].text.contains("README chunk text"));
        assert!(result.chunks[0].locator_json.contains("README.md"));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(repo_path);
    }

    #[test]
    fn parse_pdf_source_creates_locator_chunk_from_embedded_text() {
        let vault_path = unique_temp_path("parse-pdf-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let source_dir = unique_temp_path("parse-pdf-source");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let source_path = source_dir.join("resume.pdf");
        fs::write(
            &source_path,
            b"%PDF-1.7\nBowerbird PDF text stream mentions local MCP context and citations.\n%%EOF",
        )
        .expect("test PDF should be written");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::File,
                &source_path,
                "2026-05-30T00:00:01Z".to_string(),
            )
            .expect("source permission should be granted");
        let source = register_file_source(&vault_path, &source_path, "2026-05-30T00:00:02Z")
            .expect("PDF source should register");

        let result = parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("PDF parsing should succeed");

        assert_eq!(result.job.status, "succeeded");
        assert_eq!(result.chunks.len(), 1);
        assert!(result.chunks[0].text.contains("local MCP context"));
        assert!(result.chunks[0].locator_json.contains("\"kind\":\"pdf\""));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn parse_url_source_creates_citable_snapshot_chunk() {
        let vault_path = unique_temp_path("parse-url-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let source = register_url_source(
            &vault_path,
            "https://example.com/bowerbird",
            "2026-05-30T00:00:02Z",
        )
        .expect("URL source should register");

        let result = parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("URL snapshot parsing should succeed");

        assert_eq!(result.job.status, "succeeded");
        assert_eq!(result.chunks.len(), 1);
        assert!(result.chunks[0].text.contains("https://example.com/bowerbird"));
        assert!(result.chunks[0].locator_json.contains("\"kind\":\"url\""));

        let _ = fs::remove_dir_all(vault_path);
    }

    #[test]
    fn extract_memories_from_chunks_requires_source_refs_and_versions() {
        let vault_path = unique_temp_path("extract-memories-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let source_dir = unique_temp_path("extract-memories-source");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let source_path = source_dir.join("project.md");
        fs::write(
            &source_path,
            "# Bowerbird\n\nDecision: Bowerbird uses local-first desktop storage before cloud sync.\n\nTodo: Wire MCP search to canonical memories.",
        )
        .expect("markdown should be written");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::File,
                &source_path,
                "2026-05-30T00:00:01Z".to_string(),
            )
            .expect("permission should be granted");
        let source = register_file_source(&vault_path, &source_path, "2026-05-30T00:00:02Z")
            .expect("source should register");
        parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id.clone(),
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("source should parse");

        let result = extract_memories_in_vault(
            &vault_path,
            ExtractMemoriesRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:04Z".to_string(),
        )
        .expect("extraction should create memories");

        assert_eq!(result.job.status, "succeeded");
        assert!(result
            .memories
            .iter()
            .any(|memory| memory.memory_type == "decision"
                && memory.canonical_text.contains("local-first desktop storage")));
        assert!(result
            .memories
            .iter()
            .any(|memory| memory.memory_type == "todo"
                && memory.canonical_text.contains("Wire MCP search")));
        assert!(result.memories.iter().all(|memory| !memory.source_refs.is_empty()));
        assert!(result.memories.iter().all(|memory| memory.version_count >= 1));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn search_memories_returns_ranked_canonical_results_with_citations() {
        let vault_path = unique_temp_path("search-memories-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let source_dir = unique_temp_path("search-memories-source");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let source_path = source_dir.join("project.md");
        fs::write(
            &source_path,
            "# Bowerbird\n\nDecision: Bowerbird exposes search_context through MCP so external AI tools get cited project context.\n\nClaim: Freshness score explains whether a memory may be stale.",
        )
        .expect("markdown should be written");
        PermissionStore::new(&vault_path)
            .grant(
                PermissionScopeType::File,
                &source_path,
                "2026-05-30T00:00:01Z".to_string(),
            )
            .expect("permission should be granted");
        let source = register_file_source(&vault_path, &source_path, "2026-05-30T00:00:02Z")
            .expect("source should register");
        parse_source_in_vault(
            &vault_path,
            ParseSourceRequest {
                source_id: source.id.clone(),
            },
            "2026-05-30T00:00:03Z".to_string(),
        )
        .expect("source should parse");
        extract_memories_in_vault(
            &vault_path,
            ExtractMemoriesRequest {
                source_id: source.id,
            },
            "2026-05-30T00:00:04Z".to_string(),
        )
        .expect("memories should extract");

        let result = search_memories_in_vault(
            &vault_path,
            SearchMemoriesRequest {
                query: "MCP cited project context".to_string(),
                limit: 5,
                canonical_only: true,
                memory_types: vec!["decision".to_string()],
            },
        )
        .expect("search should return results");

        assert_eq!(result.results.len(), 1);
        assert!(result.results[0]
            .memory
            .canonical_text
            .contains("search_context through MCP"));
        assert_eq!(result.results[0].memory.status, "canonical");
        assert!(result.results[0].score > 0.0);
        assert!(result.results[0].memory.confidence > 0.0);
        assert!(result.results[0].memory.freshness_score > 0.0);
        assert!(result.results[0].memory.source_refs[0]
            .quote
            .contains("external AI tools"));
        assert!(result.results[0].memory.source_refs[0]
            .locator_json
            .contains("Bowerbird"));

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn detect_conflicts_creates_open_item_for_different_status_memories() {
        let (vault_path, source_dir, _) = prepare_conflicting_status_vault();

        let result = detect_conflicts_in_vault(
            &vault_path,
            DetectConflictsRequest {
                memory_type: "claim".to_string(),
            },
            "2026-05-30T00:00:06Z".to_string(),
        )
        .expect("conflict detection should pass");

        assert_eq!(result.conflicts.len(), 1);
        assert_eq!(result.conflicts[0].status, "open");
        assert_eq!(result.conflicts[0].conflict_type, "claim_status");
        assert_eq!(result.conflicts[0].candidate_memory_ids.len(), 2);

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn resolve_conflict_supersedes_alternatives_and_search_uses_canonical() {
        let (vault_path, source_dir, canonical_text) = prepare_conflicting_status_vault();
        let detected = detect_conflicts_in_vault(
            &vault_path,
            DetectConflictsRequest {
                memory_type: "claim".to_string(),
            },
            "2026-05-30T00:00:06Z".to_string(),
        )
        .expect("conflict detection should pass");
        let selected_memory_id = detected.conflicts[0]
            .candidate_memories
            .iter()
            .find(|memory| memory.canonical_text == canonical_text)
            .expect("canonical candidate should exist")
            .id
            .clone();

        let resolved = resolve_conflict_in_vault(
            &vault_path,
            ResolveConflictRequest {
                conflict_id: detected.conflicts[0].id.clone(),
                canonical_memory_id: selected_memory_id.clone(),
                resolution_note: Some("README is newer than old resume.".to_string()),
            },
            "2026-05-30T00:00:07Z".to_string(),
        )
        .expect("conflict should resolve");

        assert_eq!(resolved.conflict.status, "resolved");
        assert_eq!(
            resolved.conflict.canonical_memory_id,
            Some(selected_memory_id)
        );
        assert!(resolved
            .superseded_memory_ids
            .iter()
            .all(|memory_id| Some(memory_id) != resolved.conflict.canonical_memory_id.as_ref()));

        let search = search_memories_in_vault(
            &vault_path,
            SearchMemoriesRequest {
                query: "current project status".to_string(),
                limit: 10,
                canonical_only: true,
                memory_types: vec!["claim".to_string()],
            },
        )
        .expect("search should pass");

        assert_eq!(search.results.len(), 1);
        assert_eq!(search.results[0].memory.canonical_text, canonical_text);

        let _ = fs::remove_dir_all(vault_path);
        let _ = fs::remove_dir_all(source_dir);
    }

    fn prepare_conflicting_status_vault() -> (PathBuf, PathBuf, String) {
        let vault_path = unique_temp_path("conflict-vault");
        fs::create_dir_all(&vault_path).expect("test vault should be created");
        crate::db::initialize_vault_database(&vault_path).expect("database should initialize");
        let source_dir = unique_temp_path("conflict-source");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let old_path = source_dir.join("old-resume.md");
        let new_path = source_dir.join("README.md");
        let canonical_text = "current project status is MVP build".to_string();
        fs::write(&old_path, "# Resume\n\nClaim: current project status is idea draft.")
            .expect("old source should be written");
        fs::write(
            &new_path,
            format!("# README\n\nClaim: {canonical_text}."),
        )
        .expect("new source should be written");

        for (index, path) in [&old_path, &new_path].iter().enumerate() {
            PermissionStore::new(&vault_path)
                .grant(
                    PermissionScopeType::File,
                    path,
                    format!("2026-05-30T00:00:0{index}Z"),
                )
                .expect("permission should be granted");
            let source = register_file_source(
                &vault_path,
                path,
                &format!("2026-05-30T00:00:1{index}Z"),
            )
            .expect("source should register");
            parse_source_in_vault(
                &vault_path,
                ParseSourceRequest {
                    source_id: source.id.clone(),
                },
                format!("2026-05-30T00:00:2{index}Z"),
            )
            .expect("source should parse");
            extract_memories_in_vault(
                &vault_path,
                ExtractMemoriesRequest {
                    source_id: source.id,
                },
                format!("2026-05-30T00:00:3{index}Z"),
            )
            .expect("memories should extract");
        }

        (vault_path, source_dir, canonical_text)
    }
}
