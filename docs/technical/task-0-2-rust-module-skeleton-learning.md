# Task 0.2 预习知识清单：Rust 模块骨架

## 1. 任务目标

Task 0.2 的目标是建立 Rust 侧模块骨架，让后续 M0 的 vault 初始化、配置读写和 Tauri commands 有清晰落点。

本任务交付文件：

```text
src-tauri/src/
├── app.rs
├── commands.rs
├── config.rs
├── errors.rs
└── vault/
    ├── mod.rs
    ├── bootstrap.rs
    └── manifest.rs
```

验收标准：

- Rust 编译通过。
- 模块之间没有循环依赖。
- commands 可以被 Tauri 注册。

## 2. 你需要提前学习什么

### 2.1 Rust module system

你需要知道 Rust 如何把多个 `.rs` 文件组织成模块。

必须理解：

- `mod app;` 表示声明同级文件 `app.rs` 为模块。
- `mod vault;` 表示声明同级目录 `vault/`，并读取 `vault/mod.rs`。
- `pub mod bootstrap;` 表示从 `vault/mod.rs` 暴露子模块。
- `pub fn` 表示函数可以被父模块或其他模块调用。
- `crate::commands::get_app_version` 表示从当前 crate 根路径访问模块。

你不需要深入学习：

- workspace。
- proc macro。
- lifetime 高级用法。
- trait object。

官方参考：

- [Rust Book: Packages, Crates, and Modules](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html)
- [Rust Reference: Modules](https://doc.rust-lang.org/reference/items/modules.html)

### 2.2 Tauri command 注册

Task 0.2 至少要放一个最小 command，用来证明前端未来可以调用 Rust。

必须理解：

- `#[tauri::command]` 把 Rust 函数标记为 Tauri command。
- `tauri::generate_handler![...]` 把 command 注册进 Tauri runtime。
- `.invoke_handler(...)` 把 handler 挂到 `tauri::Builder`。
- command 函数需要是可序列化的输入/输出；Task 0.2 可以先返回 `String`。

最小例子：

```rust
#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
```

注册例子：

```rust
tauri::Builder::default()
    .invoke_handler(tauri::generate_handler![
        crate::commands::get_app_version
    ])
```

官方参考：

- [Tauri: Calling Rust from the Frontend](https://v2.tauri.app/develop/calling-rust/)
- [Tauri: State Management](https://v2.tauri.app/develop/state-management/)

### 2.3 Rust `Result` 和错误模型

Task 0.2 只需要先建立错误类型文件，不急着完整实现错误处理。但你需要提前理解后续为什么不用到处返回裸字符串。

必须理解：

- `Result<T, E>` 表示可能成功也可能失败。
- `Ok(value)` 表示成功。
- `Err(error)` 表示失败。
- `?` 可以把错误向上传递。
- 未来 Tauri command 需要把错误转换成前端能理解的 JSON。

Task 0.2 可以先定义简单错误结构：

```rust
#[derive(Debug, serde::Serialize)]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub recovery_hint: Option<String>,
}
```

后续 Task 0.3/0.4 再把它扩展成完整错误枚举。

官方参考：

- [Rust Book: Recoverable Errors with Result](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)
- [Rust By Example: Result](https://doc.rust-lang.org/rust-by-example/error/result.html)

### 2.4 Rust struct 和 serde

Task 0.2 会先定义配置和 manifest 的数据结构。

必须理解：

- `struct` 用来定义数据结构。
- `#[derive(Debug, Clone, Serialize, Deserialize)]` 可以让结构支持调试、复制和 JSON 序列化。
- `serde::Serialize` 用于返回给前端或写 JSON。
- `serde::Deserialize` 用于从 JSON 读取。

最小例子：

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultManifest {
    pub schema_version: u32,
    pub app_min_version: String,
    pub vault_id: String,
    pub display_name: String,
}
```

官方参考：

- [Serde: Derive](https://serde.rs/derive.html)
- [Serde: Structs and enums in JSON](https://serde.rs/json.html)

### 2.5 Tauri Builder 的职责

当前 `src-tauri/src/lib.rs` 里直接写了 Tauri Builder。Task 0.2 要把它移动到 `app.rs`，让 `lib.rs` 只做转发。

你需要理解：

- `tauri::Builder::default()` 创建应用 builder。
- `.plugin(...)` 注册 Tauri 插件。
- `.invoke_handler(...)` 注册 commands。
- `.run(tauri::generate_context!())` 启动应用。
- `generate_context!()` 会读取 `tauri.conf.json` 和 capabilities。

本项目的目标结构：

```rust
mod app;
mod commands;
mod config;
mod errors;
mod vault;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app::run()
}
```

## 3. 本项目文件职责

### `src-tauri/src/lib.rs`

职责：

- 声明 Rust 模块。
- 暴露 `run()`。
- 不直接写 Tauri Builder 细节。

你需要避免：

- 把所有逻辑继续堆在 `lib.rs`。
- 在这里写 vault、config、command 细节。

### `src-tauri/src/app.rs`

职责：

- 初始化 Tauri Builder。
- 注册插件。
- 注册 commands。
- 启动 Tauri runtime。

Task 0.2 最小形态：

```rust
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_app_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### `src-tauri/src/commands.rs`

职责：

- 放 Tauri command 函数。
- 当前只需要一个最小 command。
- 后续 Task 0.5 会扩展成 `get_app_boot_state`、`create_vault` 等。

### `src-tauri/src/config.rs`

职责：

- 定义应用配置结构。
- 后续 Task 0.4 实现读写。

Task 0.2 先定义结构即可：

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppConfig {
    pub last_opened_vault_path: Option<String>,
    pub recent_vaults: Vec<String>,
    pub last_opened_at: Option<String>,
}
```

### `src-tauri/src/errors.rs`

职责：

- 定义统一错误结构。
- 后续所有 command 和本地服务都应使用统一错误格式。

### `src-tauri/src/vault/bootstrap.rs`

职责：

- 后续创建 vault 文件结构。
- Task 0.2 只定义输入/输出和空函数。

### `src-tauri/src/vault/manifest.rs`

职责：

- 定义 `VaultManifest`。
- 后续实现 manifest 读写和校验。

### `src-tauri/src/vault/mod.rs`

职责：

- 声明并导出 vault 子模块。

```rust
pub mod bootstrap;
pub mod manifest;
```

## 4. 不需要提前学的内容

Task 0.2 不需要你现在学习：

- SQLite 和 migration。
- Tauri dialog 插件。
- 文件系统权限插件。
- Keychain。
- MCP server。
- PDF/URL/Git parser。
- LLM provider。
- 多线程任务队列。

这些会在 M1-M13 的后续任务中再学。

## 5. 建议学习顺序

1. 先看 Rust module system，理解 `mod`、`pub mod`、`crate::`。
2. 再看 Tauri command 注册，理解 `#[tauri::command]` 和 `generate_handler!`。
3. 再看 `Result<T, E>` 和简单错误结构。
4. 最后看 serde derive，理解为什么 config 和 manifest 要支持 JSON。

完成这些后，你就可以开始 Task 0.2。

## 6. 自测问题

开始写代码前，确认自己能回答这些问题：

1. `mod app;` 会让 Rust 去哪里找代码？
2. `pub mod bootstrap;` 和 `mod bootstrap;` 有什么区别？
3. 为什么 `commands.rs` 里的 command 函数需要 `pub`？
4. `crate::commands::get_app_version` 中的 `crate` 指什么？
5. `#[tauri::command]` 的作用是什么？
6. `.invoke_handler(tauri::generate_handler![...])` 不写会发生什么？
7. 为什么 `lib.rs` 应该保持薄，而不是继续堆业务逻辑？
8. 为什么 config 和 manifest struct 要 derive `Serialize` / `Deserialize`？

如果这些问题都能回答，Task 0.2 的风险就很低。

## 7. Task 0.2 最小验收命令

完成代码后，在项目根目录运行：

```bash
bun run build
```

然后运行：

```bash
cd src-tauri
cargo test
```

如果要确认 command 注册不会破坏桌面启动，再运行：

```bash
bun run tauri dev
```

通过标准：

- 前端 build 成功。
- Rust 编译和测试成功。
- Tauri dev 能打开窗口。
- `commands.rs` 至少有一个 command 被 `app.rs` 注册。
- `lib.rs` 只负责模块声明和 `run()` 转发。

