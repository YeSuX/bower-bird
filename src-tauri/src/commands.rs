/// 返回当前 Rust crate 的版本号。
///
/// 这是 Task 0.2 的最小 Tauri command，用来验证 command 注册链路：
/// `commands.rs` -> `app.rs` -> `tauri::Builder::invoke_handler`。
#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

