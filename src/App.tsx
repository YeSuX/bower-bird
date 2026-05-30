import "./App.css";

/**
 * Bowerbird 的当前根组件。
 *
 * Task 0.1 只要求完成桌面工程初始化和基础 loading 页面，
 * 还没有接入后续 M0 的 vault 检测、首次启动向导和 Tauri commands。
 * 因此这里保持为一个无状态组件：它只负责确认前端能被 Tauri 窗口加载。
 */
function App() {
  return (
    /*
     * aria-label 让这个 loading 区域在辅助技术中有稳定名称。
     * 后续接入 boot state 后，这里会根据状态切换到 onboarding 或 AppShell。
     */
    <main className="app-shell" aria-label="Bowerbird loading">
      <section className="loading-panel">
        {/* 产品标识：用于确认窗口里加载的是 Bowerbird 前端，而不是 Tauri 模板默认页。 */}
        <p className="eyebrow">Bowerbird</p>

        {/* 当前阶段的主状态文案：表达应用正在准备本地上下文 vault。 */}
        <h1>Preparing your local context vault</h1>

        {/* 次级状态文案：后续可替换为真实启动状态，例如读取配置、检查 vault、加载索引。 */}
        <p className="status">Loading desktop workspace...</p>
      </section>
    </main>
  );
}

export default App;
