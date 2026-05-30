// 移动端构建时，Tauri 需要一个特殊入口；桌面端构建时该属性不会改变运行方式。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Tauri Builder 是 Rust 侧应用启动的核心。后续模块会在这里逐步注册：
    // 1. commands：让前端调用本地 vault、配置和文件系统能力；
    // 2. managed state：保存数据库连接、任务队列、MCP server 句柄；
    // 3. plugins：接入 dialog、filesystem、opener 等桌面能力。
    tauri::Builder::default()
        // opener 插件来自脚手架，允许应用安全地打开外部链接或文件。
        // 当前 loading 页面还没有使用它，但保留不会影响 M0 骨架。
        .plugin(tauri_plugin_opener::init())
        // generate_context 会读取 tauri.conf.json、capabilities 和资源配置，
        // 并把这些配置注入运行时。
        .run(tauri::generate_context!())
        // 启动失败属于不可恢复的应用级错误，直接终止并输出错误。
        // 业务级错误后续应通过 command 返回 AppError，不应走这里。
        .expect("error while running tauri application");
}
