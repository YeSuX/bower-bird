fn main() {
    // Tauri 构建脚本负责在编译期生成必要资源和平台配置。
    // 例如读取 tauri.conf.json、处理图标、生成权限 schema 等。
    tauri_build::build()
}
