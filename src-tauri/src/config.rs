use serde::{Deserialize, Serialize};

/// Bowerbird 本机应用配置。
///
/// 这个配置存放在系统 app config 目录，而不是 vault 内部。
/// 原因是应用启动时需要先知道最近打开的 vault 在哪里。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    /// 上次成功打开的 vault 路径。为空时，前端应展示首次启动向导。
    pub last_opened_vault_path: Option<String>,
    /// 最近打开过的 vault 路径列表，后续用于快速切换 vault。
    pub recent_vaults: Vec<String>,
    /// 最近一次打开 vault 的时间。Task 0.4 再负责实际写入。
    pub last_opened_at: Option<String>,
}

