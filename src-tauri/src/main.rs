// Windows release 构建时隐藏额外控制台窗口，保持桌面应用体验。
// debug 构建保留控制台，便于开发时查看日志和 panic 信息。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 实际启动逻辑放在 lib.rs，main.rs 只做二进制入口转发。
    // 这样后续单元测试和移动端入口可以复用同一套 Tauri 初始化逻辑。
    bower_bird_lib::run()
}
