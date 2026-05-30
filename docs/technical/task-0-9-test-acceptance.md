# Task 0.9 测试与验收文档

## 1. 目标

Task 0.9 用来确认 M0 当前交付面可以被自动测试和手动验收覆盖：

- Rust 侧 command、config、vault bootstrap 的单元测试通过。
- 前端关键启动流和 AppShell 至少有最小渲染测试。
- 手动脚本能覆盖首次启动、创建 vault、重启恢复、切换 vault、错误恢复和空状态。
- Git diff 中没有临时调试输出。

## 2. 自动测试

在仓库根目录执行：

```bash
bun run test
bun run build
```

在 Rust crate 目录执行：

```bash
cd src-tauri
cargo test
```

当前覆盖范围：

| 层 | 测试文件 | 覆盖重点 |
| --- | --- | --- |
| Rust | `src-tauri/src/*` 内的 `#[cfg(test)]` | config 读写、vault bootstrap 幂等、command store 逻辑、错误结构 |
| Frontend logic | `src/app/startup-state.test.ts` | boot state 到页面分支的映射 |
| Frontend flow | `src/app/onboarding-flow.test.ts` | 选择目录、取消选择、创建 vault、打开 vault、错误 recovery hint、重复请求 guard |
| Frontend state | `src/app/app-shell-state.test.ts` | AppShell 导航项存在，资料页已开放，其余页面处于 coming soon |
| Frontend state | `src/app/sources-state.test.ts` | source 类型、状态、标题、路径和数量摘要格式化 |
| Frontend render | `src/App.test.tsx` | AppShell 最小渲染包含 vault 名称、路径、导航、资料空状态 |

## 3. 手动验收脚本

### 3.1 准备

1. 确认 1420 端口未被旧 Vite 进程占用：

   ```bash
   lsof -nP -iTCP:1420 -sTCP:LISTEN || true
   ```

2. 准备两个空目录用于手动验收，例如：

   ```bash
   mkdir -p /tmp/bowerbird-m0-a
   mkdir -p /tmp/bowerbird-m0-b
   ```

3. 启动桌面应用：

   ```bash
   bun run tauri dev
   ```

### 3.2 首次启动与创建 vault

1. 如果应用没有已记录 vault，应显示 Onboarding。
2. 点击 `选择目录并创建 vault`。
3. 选择 `/tmp/bowerbird-m0-a`。
4. 期望结果：
   - 按钮进入选择或创建 loading 状态。
   - 创建成功后进入 AppShell。
   - AppShell 顶部显示 vault 名称和 `/tmp/bowerbird-m0-a` 路径。
   - 主内容显示空状态，不出现未处理错误。

### 3.3 取消选择

1. 在 Onboarding 或 AppShell 点击需要选择目录的按钮。
2. 在系统目录选择器点击 `Cancel`。
3. 期望结果：
   - 不显示错误。
   - 按钮从 loading 状态恢复。
   - 页面仍保持当前状态。

### 3.4 重启恢复

1. 关闭 Tauri dev 进程。
2. 重新执行：

   ```bash
   bun run tauri dev
   ```

3. 期望结果：
   - 应用直接进入 AppShell。
   - 顶部显示上次创建的 vault 名称和路径。
   - 不再显示 Onboarding。

### 3.5 切换 vault

1. 在 AppShell 点击 `切换 vault`。
2. 选择已经创建过的有效 vault 目录，例如 `/tmp/bowerbird-m0-a`。
3. 期望结果：
   - 系统目录选择器正常弹出。
   - 打开成功后 AppShell 仍显示 vault ready。
   - vault 名称和路径与所选目录一致。
4. 选择无效目录时，期望显示结构化错误和 recovery hint。

### 3.6 AppShell 空状态

进入 AppShell 后检查：

- 左侧导航包含：`资料`、`搜索`、`知识卡片`、`冲突处理`、`Eval`。
- `资料` 显示 `Active`，其余导航项显示 `Coming soon` 且不可进入未实现页面。
- 顶部显示 `Vault ready`、vault 名称、vault 路径、schema、created、updated。
- 主内容显示空状态：`当前 vault 还没有资料`。
- 页面不出现未处理错误。

## 4. Git Diff 检查

提交前执行：

```bash
git diff | rg "console\\.|debugger" || true
git diff --check
git diff --stat
```

期望结果：

- Git diff 中没有临时 `console.*`、`debugger`。
- `git diff --check` 无尾随空格或格式错误。
- diff 只包含本任务相关测试和验收文档变更。

## 5. 本轮验收记录

本轮已执行：

```bash
bun run test
bun run build
cd src-tauri && cargo test
bun run tauri dev
```

结果：

- Bun 测试通过。
- Vite production build 通过。
- Rust 单元测试通过。
- Tauri dev 可启动桌面窗口，并能进入 AppShell。

## 6. M2 数据库与 Migration 验收脚本

M2 完成后，除本文件前面的 M0/M1 验收外，还需要验证 vault 内的 SQLite schema。

### 6.1 自动测试

```bash
bun run test
bun run build
cd src-tauri && cargo test
```

期望结果：

- 前端测试和构建通过。
- Rust 测试通过。
- `db::tests` 覆盖空库迁移、重复迁移和核心表存在。
- `db::migrations::tests` 覆盖 migration runner 和损坏 migration 回滚。

### 6.2 手动 SQLite 检查

先通过应用创建或打开一个 vault，然后替换下面命令中的 vault 路径：

```bash
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite '.tables'
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'PRAGMA user_version;'
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'SELECT version, name FROM schema_migrations ORDER BY version;'
```

期望结果：

- `.tables` 至少包含：`sources`、`chunks`、`memories`、`memory_sources`、`memory_versions`、`conflicts`、`jobs`、`mcp_call_logs`、`schema_migrations`。
- `PRAGMA user_version;` 返回 `1`。
- `schema_migrations` 返回 `1|initial_schema`。

### 6.3 重复打开验收

1. 第一次打开 vault，确认 `schema_migrations` 有且只有一条 `version = 1`。
2. 关闭应用。
3. 再次打开同一个 vault。
4. 再次执行：

   ```bash
   sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'SELECT COUNT(*) FROM schema_migrations;'
   ```

期望结果：

- 返回 `1`。
- 表示 migration runner 幂等，没有重复写入 migration 记录。

## 7. M1 本地权限与 Source Registry 验收脚本

M1 完成后，需要验证本地授权、source 去重、URL 保存、Git repo 识别和撤销权限后的重新扫描保护。

### 7.1 自动测试

```bash
bun run test
bun run build
cd src-tauri && cargo test
```

期望结果：

- Rust 测试通过，其中 `permissions::tests` 覆盖授权读写、目录授权、文件授权和撤销行为。
- Rust 测试通过，其中 `sources::registry::tests` 覆盖 source 去重、content hash 变化、目录扫描、URL 格式错误、Git repo README 识别和撤销权限阻断。
- 前端测试和 production build 通过。

### 7.2 手动 Sources 页面验收

准备测试资料：

```bash
mkdir -p /tmp/bowerbird-m1-sources/project
printf '# Bowerbird Note\n' > /tmp/bowerbird-m1-sources/project/note.md
printf 'PDF placeholder\n' > /tmp/bowerbird-m1-sources/project/spec.pdf
mkdir -p /tmp/bowerbird-m1-repo/.git
printf '# Repo README\n' > /tmp/bowerbird-m1-repo/README.md
```

启动应用：

```bash
bun run tauri dev
```

验收步骤：

1. 进入 AppShell 后，确认左侧 `资料` 为 Active，主内容为 Sources 页面。
2. 点击 `添加文件`，选择 `/tmp/bowerbird-m1-sources/project/note.md`。
3. 期望 source 列表出现 `note.md`，类型为 `Markdown`，状态为 `已登记`。
4. 再次添加同一个文件。
5. 期望列表不出现重复记录。
6. 修改 `note.md` 内容后再次添加。
7. 期望同一条记录状态变为 `内容已变化`。
8. 点击 `添加目录`，选择 `/tmp/bowerbird-m1-sources/project`。
9. 期望目录下支持的 Markdown 和 PDF source 出现在列表中。
10. 在 URL 输入框填写 `https://example.com/bowerbird` 并添加。
11. 期望 URL source 保存原始 URL 并出现在列表中。
12. 点击 `添加 repo`，选择 `/tmp/bowerbird-m1-repo`。
13. 期望 Git repo source 出现在列表中，metadata 中可通过 SQLite 检查到 README 路径。

### 7.3 SQLite 检查

替换下面命令中的 vault 路径：

```bash
sqlite3 /tmp/bowerbird-m0-a/bowerbird.sqlite 'SELECT source_type, uri, status, metadata_json FROM sources ORDER BY imported_at;'
```

期望结果：

- `sources` 中包含 `markdown`、`pdf`、`url`、`git_repo` 类型。
- 同一个本地文件重复添加不会生成重复 `uri`。
- URL source 的 `metadata_json` 包含 `original_url` 和 `normalized_url`。
- Git repo source 的 `metadata_json` 包含 `repo_root` 和 `readme_path`。

### 7.4 权限文件检查

替换下面命令中的 vault 路径：

```bash
cat /tmp/bowerbird-m0-a/config/permissions.json
```

期望结果：

- `schema_version` 为 `1`。
- `grants` 中包含文件、目录或 Git repo 授权。
- 每条授权都有 `id`、`scope_type`、`path`、`status`、`granted_at`。
