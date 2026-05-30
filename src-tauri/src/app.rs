/// 启动 Tauri 桌面应用。
///
/// Task 0.2 只负责把 Tauri Builder 从 `lib.rs` 拆出来，并证明 command
/// 可以被注册。后续 Task 0.5 会继续在这里挂载更多 command。
pub fn run() {
    tauri::Builder::default()
        // opener 插件来自脚手架，允许应用安全地打开外部链接或文件。
        // 当前 loading 页面还没有使用它，但保留不会影响 M0 骨架。
        .plugin(tauri_plugin_opener::init())
        // 注册最小 command，证明 Rust 函数可以暴露给前端调用。
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_app_version
        ])
        // generate_context 会读取 tauri.conf.json、capabilities 和资源配置，
        // 并把这些配置注入运行时。
        .run(tauri::generate_context!())
        // 启动失败属于不可恢复的应用级错误，直接终止并输出错误。
        // 业务级错误后续应通过 command 返回 AppError，不应走这里。
        .expect("error while running tauri application");
}
