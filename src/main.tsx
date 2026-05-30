import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";

/*
 * React 前端入口。
 *
 * Tauri 会把 Vite 构建出的前端资源加载进桌面 WebView，
 * 这里负责把 React 应用挂载到 index.html 中的 #root 节点。
 */
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  /*
   * StrictMode 只在开发阶段启用额外检查，帮助尽早发现副作用和生命周期问题。
   * 它不会改变生产构建的用户可见行为。
   */
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
