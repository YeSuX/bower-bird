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
| Frontend state | `src/app/app-shell-state.test.ts` | AppShell 导航项存在且处于 coming soon |
| Frontend render | `src/App.test.tsx` | AppShell 最小渲染包含 vault 名称、路径、导航 coming soon 和空状态 |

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
- 每个导航项显示 `Coming soon`，不可进入未实现页面。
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
