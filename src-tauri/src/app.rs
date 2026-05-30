/// 启动 Tauri 桌面应用。
///
/// Task 0.2 只负责把 Tauri Builder 从 `lib.rs` 拆出来，并证明 command
/// 可以被注册。后续 Task 0.5 会继续在这里挂载更多 command。
pub fn run() {
    tauri::Builder::default()
        // opener 插件来自脚手架，允许应用安全地打开外部链接或文件。
        // 当前 loading 页面还没有使用它，但保留不会影响 M0 骨架。
        .plugin(tauri_plugin_opener::init())
        // dialog 插件用于打开系统目录选择器，支撑 `pick_vault_directory`。
        .plugin(tauri_plugin_dialog::init())
        // 注册 M0 command，前端通过 invoke 调用这些本地能力。
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_app_version,
            crate::commands::get_app_boot_state,
            crate::commands::pick_vault_directory,
            crate::commands::pick_source_file,
            crate::commands::create_vault,
            crate::commands::open_existing_vault,
            crate::commands::get_current_vault,
            crate::commands::add_local_source,
            crate::commands::add_url_source,
            crate::commands::list_sources,
            crate::commands::revoke_permission,
            crate::commands::rescan_source_scope,
            crate::commands::parse_source,
            crate::commands::list_source_chunks,
            crate::commands::extract_memories,
            crate::commands::search_memories_command,
            crate::commands::detect_conflicts_command,
            crate::commands::resolve_conflict_command,
            crate::commands::list_mcp_clients,
            crate::commands::rotate_mcp_client_token,
            crate::commands::update_mcp_client_scope,
            crate::commands::revoke_mcp_source_scope,
            crate::commands::export_vault,
            crate::commands::mcp_search_context,
            crate::commands::mcp_get_project_summary,
            crate::commands::mcp_list_recent_decisions,
            crate::commands::run_eval
        ])
        // generate_context 会读取 tauri.conf.json、capabilities 和资源配置，
        // 并把这些配置注入运行时。
        .run(tauri::generate_context!())
        // 启动失败属于不可恢复的应用级错误，直接终止并输出错误。
        // 业务级错误后续应通过 command 返回 AppError，不应走这里。
        .expect("error while running tauri application");
}
