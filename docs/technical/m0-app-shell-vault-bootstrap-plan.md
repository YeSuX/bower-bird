# M0 桌面壳与 Vault 初始化详细计划

## 1. 模块目标

M0 的目标是完成 Bowerbird 的最小桌面产品骨架：应用可以打开，用户可以选择一个本地目录作为 Memory Vault，应用能创建标准 vault 文件结构，并在下次启动时自动恢复该 vault。

M0 只解决“应用打开并创建本地 vault”。它不处理 source 导入、SQLite schema migration、后台任务、MCP server、权限管理和抽取流程。这些能力从 M1/M2 开始接入。

## 2. 用户可见结果

完成 M0 后，用户体验应是：

1. 第一次打开 Bowerbird。
2. 应用显示首次启动向导。
3. 用户选择一个本地目录。
4. 应用创建 Bowerbird Vault 文件结构。
5. 应用进入空的主界面。
6. 用户关闭并重新打开应用。
7. 应用自动打开上次的 vault，不再展示首次启动向导。

## 3. 技术边界

### 3.1 M0 包含

- Tauri 2 + React + TypeScript + Vite 桌面应用骨架。
- 基础窗口、菜单和主布局。
- Onboarding 页面。
- 选择本地 vault 目录。
- 创建 vault 文件结构。
- 写入本机应用配置。
- 读取上次 vault 配置。
- 基础错误处理。
- 单元测试和手动验收脚本。

### 3.2 M0 不包含

- SQLite 表结构和 migration。
- Source registry。
- 本地目录权限列表。
- 文件导入与解析。
- 后台 job runner。
- MCP server。
- 系统 keychain。
- 自动更新。
- 托盘常驻。

这些边界要守住，否则 M0 会膨胀，影响后续模块独立验收。

## 4. 推荐目录结构

M0 完成后，代码结构建议如下：

```text
bower-bird/
├── package.json
├── index.html
├── vite.config.ts
├── tsconfig.json
├── src/
│   ├── main.tsx
│   ├── app/
│   │   ├── App.tsx
│   │   └── routes.tsx
│   ├── features/
│   │   └── onboarding/
│   │       ├── OnboardingPage.tsx
│   │       ├── VaultPicker.tsx
│   │       └── onboarding.types.ts
│   ├── layout/
│   │   ├── AppShell.tsx
│   │   └── EmptyWorkspace.tsx
│   └── lib/
│       └── tauri.ts
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── main.rs
        ├── app.rs
        ├── commands.rs
        ├── config.rs
        ├── errors.rs
        └── vault/
            ├── mod.rs
            ├── bootstrap.rs
            └── manifest.rs
```

### 4.1 文件职责

| 文件 | 职责 |
| --- | --- |
| `src/app/App.tsx` | 决定显示 onboarding 还是主界面 |
| `src/features/onboarding/OnboardingPage.tsx` | 首次启动流程 |
| `src/features/onboarding/VaultPicker.tsx` | 选择目录、提交创建 vault |
| `src/layout/AppShell.tsx` | 空主界面框架，后续模块挂载导航 |
| `src/lib/tauri.ts` | 前端调用 Tauri commands 的统一封装 |
| `src-tauri/src/app.rs` | Tauri builder、窗口、菜单、插件注册 |
| `src-tauri/src/commands.rs` | 暴露给前端的 commands |
| `src-tauri/src/config.rs` | 读写本机应用配置 |
| `src-tauri/src/errors.rs` | 统一错误类型和前端错误格式 |
| `src-tauri/src/vault/bootstrap.rs` | 创建和校验 vault 文件结构 |
| `src-tauri/src/vault/manifest.rs` | 读写 vault manifest |

## 5. Vault 文件结构

M0 创建的 vault 结构：

```text
Bowerbird Vault/
├── bowerbird.sqlite
├── indexes/
│   ├── fts/
│   └── vector/
├── sources/
│   └── extracted_text/
├── exports/
│   └── eval-reports/
├── config/
│   ├── permissions.json
│   ├── providers.json
│   └── mcp-clients.json
└── bowerbird-vault.json
```

### 5.1 M0 写入的文件内容

`bowerbird.sqlite`：

- M0 只创建空文件。
- M2 负责 SQLite schema 和 migration。

`bowerbird-vault.json`：

```json
{
  "schema_version": 1,
  "app_min_version": "0.1.0",
  "created_at": "2026-05-30T00:00:00Z",
  "updated_at": "2026-05-30T00:00:00Z",
  "vault_id": "vault_01",
  "display_name": "Bowerbird Vault"
}
```

`config/permissions.json`：

```json
{
  "authorized_paths": []
}
```

`config/providers.json`：

```json
{
  "active_provider": null,
  "providers": []
}
```

`config/mcp-clients.json`：

```json
{
  "clients": []
}
```

## 6. 本机应用配置

M0 需要在应用配置目录保存当前 vault 路径。这个配置不放在 vault 内，因为应用启动时需要先知道去哪里找 vault。

建议结构：

```json
{
  "last_opened_vault_path": "/Users/example/Bowerbird Vault",
  "recent_vaults": [
    "/Users/example/Bowerbird Vault"
  ],
  "last_opened_at": "2026-05-30T00:00:00Z"
}
```

配置规则：

- `last_opened_vault_path` 不存在时展示 onboarding。
- 路径存在但 manifest 缺失时展示“vault 无效或损坏”错误。
- 路径存在但不可读时展示“无法访问 vault”错误。
- 用户重新选择 vault 后更新 `last_opened_vault_path`。

## 7. Tauri Commands 设计

M0 暴露 5 个 commands。

### 7.1 `get_app_boot_state`

用途：前端启动时判断进入 onboarding 还是主界面。

返回：

```ts
type AppBootState =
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
```

### 7.2 `pick_vault_directory`

用途：打开系统目录选择器。

返回：

```ts
type PickVaultDirectoryResult = {
  path: string;
};
```

### 7.3 `create_vault`

用途：在指定目录创建 vault。

请求：

```ts
type CreateVaultRequest = {
  path: string;
  display_name?: string;
};
```

返回：

```ts
type CreateVaultResult = {
  vault: VaultInfo;
};
```

### 7.4 `open_existing_vault`

用途：打开已有 vault。

请求：

```ts
type OpenExistingVaultRequest = {
  path: string;
};
```

返回：

```ts
type OpenExistingVaultResult = {
  vault: VaultInfo;
};
```

### 7.5 `get_current_vault`

用途：主界面刷新当前 vault 信息。

返回：

```ts
type VaultInfo = {
  id: string;
  path: string;
  display_name: string;
  schema_version: number;
  created_at: string;
  updated_at: string;
};
```

## 8. 错误模型

前后端统一错误格式：

```ts
type AppError = {
  code:
    | "VAULT_PATH_NOT_FOUND"
    | "VAULT_PATH_NOT_WRITABLE"
    | "VAULT_ALREADY_EXISTS"
    | "VAULT_MANIFEST_INVALID"
    | "VAULT_BOOTSTRAP_PARTIAL_FAILURE"
    | "CONFIG_READ_FAILED"
    | "CONFIG_WRITE_FAILED"
    | "DIALOG_CANCELED";
  message: string;
  detail?: string;
  recovery_hint?: string;
};
```

错误处理要求：

- 用户取消目录选择不是异常，不弹红色错误。
- 目录不可写时，不能创建部分文件。
- 如果创建过程中失败，必须清理本次创建的空目录或半成品文件。
- 已存在有效 vault 时，`create_vault` 应提示改用 `open_existing_vault`。
- 已存在非空目录但不是 vault 时，应要求用户确认或换目录；M0 建议先拒绝创建，避免污染用户目录。

## 9. UI 状态设计

### 9.1 启动状态

```mermaid
stateDiagram-v2
  [*] --> Loading
  Loading --> Onboarding: needs_onboarding
  Loading --> AppShell: vault_ready
  Loading --> VaultUnavailable: vault_unavailable
  Onboarding --> CreatingVault: user chooses directory
  CreatingVault --> AppShell: created
  CreatingVault --> Onboarding: failed
  VaultUnavailable --> Onboarding: choose another vault
```

### 9.2 Onboarding 页面

页面内容：

- 产品名：Bowerbird。
- 简短说明：资料默认留在本地。
- Vault location 输入框。
- `Choose folder` 按钮。
- `Create vault` 按钮。
- 错误提示区域。

按钮状态：

- 未选择目录：`Create vault` disabled。
- 创建中：按钮显示 loading，禁止重复提交。
- 创建失败：保留选择路径，显示 recovery hint。
- 创建成功：进入主界面。

### 9.3 AppShell 空主界面

M0 主界面不需要完整产品功能，但要为后续模块留好位置：

- 左侧导航：Sources、Search、Vault、Conflicts、MCP、Activity、Eval。
- 顶部栏：vault 名称、vault 路径、状态 `Local vault ready`。
- 主内容：空状态文案 `Your vault is ready. Add sources in M1.`

## 10. 实施任务拆分

### Task 0.1：初始化桌面工程

交付：

- Tauri + React + TypeScript + Vite 能启动。
- 主窗口标题为 `Bowerbird`。
- 前端显示基础 loading 页面。

验收：

- `bun run tauri dev` 可以打开桌面窗口。
- `bun run build` 成功。
- `cargo test` 成功。

### Task 0.2：建立 Rust 模块骨架

交付：

- `app.rs`
- `commands.rs`
- `config.rs`
- `errors.rs`
- `vault/bootstrap.rs`
- `vault/manifest.rs`

验收：

- Rust 编译通过。
- 模块之间没有循环依赖。
- commands 可以被 Tauri 注册。

### Task 0.3：实现 vault bootstrap

交付：

- 创建 vault 目录结构。
- 写入 manifest 和空 config JSON。
- 创建空 `bowerbird.sqlite`。
- 实现幂等校验。

验收：

- 对空目录执行创建，生成完整结构。
- 对已有有效 vault 执行创建，返回 `VAULT_ALREADY_EXISTS`。
- 对不可写目录执行创建，返回 `VAULT_PATH_NOT_WRITABLE`。
- 中途失败不会留下半成品结构。

### Task 0.4：实现应用配置读写

交付：

- 读取本机 app config。
- 写入 `last_opened_vault_path`。
- 维护 `recent_vaults`。

验收：

- 没有 config 时返回 `needs_onboarding`。
- 写入后重启能恢复 vault。
- config 损坏时返回可恢复错误，不 panic。

### Task 0.5：实现 Tauri commands

交付：

- `get_app_boot_state`
- `pick_vault_directory`
- `create_vault`
- `open_existing_vault`
- `get_current_vault`

验收：

- 前端可以通过 invoke 调用每个 command。
- command 返回结构与 TypeScript 类型一致。
- 所有错误都转换为统一 `AppError`。

### Task 0.6：实现前端启动流

交付：

- App 启动时调用 `get_app_boot_state`。
- 根据状态显示 loading、onboarding、主界面或 vault unavailable。

验收：

- 无 vault 时显示 onboarding。
- 有 vault 时直接进入 AppShell。
- last vault 不存在时显示 vault unavailable。

### Task 0.7：实现 Onboarding UI

交付：

- 目录选择。
- 创建 vault。
- loading 状态。
- 错误显示。

验收：

- 用户取消选择时不显示错误。
- 创建成功后进入 AppShell。
- 创建失败显示 recovery hint。
- 重复点击不会触发多个创建请求。

### Task 0.8：实现 AppShell 空状态

交付：

- 左侧导航框架。
- 顶部 vault 状态。
- 空主内容。

验收：

- vault 名称和路径显示正确。
- 导航项存在但不可用或显示 coming soon。
- 页面不出现未处理错误。

### Task 0.9：测试与验收文档

交付：

- Rust 单元测试。
- 前端组件测试或最小渲染测试。
- 手动验收脚本记录在文档中。

验收：

- 自动测试通过。
- 手动验收脚本完整跑通。
- Git diff 中没有临时调试输出。

## 11. 自动测试计划

### 11.1 Rust 单元测试

建议测试：

| 测试名 | 场景 | 预期 |
| --- | --- | --- |
| `creates_vault_structure_in_empty_dir` | 空目录创建 vault | 所有目录和文件存在 |
| `rejects_existing_valid_vault_on_create` | 已有 manifest | 返回 `VAULT_ALREADY_EXISTS` |
| `validates_existing_vault` | 打开已有 vault | 返回 `VaultInfo` |
| `rejects_invalid_manifest` | manifest JSON 损坏 | 返回 `VAULT_MANIFEST_INVALID` |
| `writes_and_reads_app_config` | 写入再读取 config | last vault 一致 |
| `handles_missing_app_config` | config 不存在 | 返回 needs onboarding |

### 11.2 前端测试

建议测试：

| 测试名 | 场景 | 预期 |
| --- | --- | --- |
| `renders_onboarding_when_needed` | boot state 是 needs_onboarding | 显示 Choose folder |
| `renders_app_shell_when_vault_ready` | boot state 是 vault_ready | 显示 vault 名称 |
| `shows_unavailable_state` | boot state 是 vault_unavailable | 显示错误和重新选择入口 |
| `disables_create_until_path_selected` | 未选择目录 | Create vault disabled |
| `shows_error_when_create_fails` | create_vault 返回错误 | 显示 recovery hint |

### 11.3 集成测试

建议测试：

1. 创建临时目录。
2. 调用 `create_vault`。
3. 调用 `get_app_boot_state`。
4. 确认返回 `vault_ready`。
5. 删除 vault 目录。
6. 再次调用 `get_app_boot_state`。
7. 确认返回 `vault_unavailable`。

## 12. 手动验收脚本

### 12.1 Happy path

1. 删除本地 Bowerbird app config。
2. 启动应用。
3. 确认显示 onboarding。
4. 点击 `Choose folder`。
5. 选择一个空目录。
6. 点击 `Create vault`。
7. 确认进入 AppShell。
8. 检查目录中存在：
   - `bowerbird.sqlite`
   - `indexes/fts/`
   - `indexes/vector/`
   - `sources/extracted_text/`
   - `exports/eval-reports/`
   - `config/permissions.json`
   - `config/providers.json`
   - `config/mcp-clients.json`
   - `bowerbird-vault.json`
9. 关闭应用。
10. 重新打开应用。
11. 确认直接进入 AppShell。

通过标准：全流程无崩溃，无手动改配置，vault 路径正确恢复。

### 12.2 Cancel path

1. 启动 onboarding。
2. 点击 `Choose folder`。
3. 在系统目录选择器中取消。

通过标准：应用仍停留在 onboarding，不显示错误，不写入 config。

### 12.3 Invalid previous vault path

1. 创建 vault 并进入 AppShell。
2. 关闭应用。
3. 手动删除 vault 目录。
4. 重新启动应用。

通过标准：显示 vault unavailable，提示上次 vault 不存在，并提供重新选择入口。

### 12.4 Existing non-vault directory

1. 准备一个非空普通目录。
2. 在 onboarding 中选择该目录。
3. 点击 `Create vault`。

通过标准：应用拒绝创建，提示该目录不是空目录或不是有效 vault，不写入任何 Bowerbird 文件。

## 13. M0 完成定义

M0 完成必须同时满足：

- 桌面应用能启动。
- 首次启动能创建 vault。
- Vault 文件结构符合本计划。
- 本机配置能记住最近 vault。
- 下次启动能恢复 vault。
- 无效 vault path 有可恢复错误。
- Rust 和前端测试通过。
- 手动验收脚本全部通过。
- README 或技术索引能指向本计划。

## 14. 交付后移交给 M1/M2 的接口

M0 结束后，后续模块可以依赖这些稳定接口：

- `VaultInfo`
- `get_current_vault`
- vault path resolution。
- vault 文件结构。
- app config 读写。
- AppShell 主布局。

M1 会在 `config/permissions.json` 和 Sources 页面上扩展。M2 会接管 `bowerbird.sqlite`，创建 schema migration。
