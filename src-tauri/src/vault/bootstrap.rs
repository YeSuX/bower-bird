/// M0 vault 初始化需要创建的相对路径清单。
///
/// Task 0.2 只定义布局，不实际写文件。Task 0.3 会基于这份清单实现真正的
/// 目录创建、幂等校验和失败回滚。
const REQUIRED_VAULT_PATHS: &[&str] = &[
    "bowerbird.sqlite",
    "indexes/fts",
    "indexes/vector",
    "sources/extracted_text",
    "exports/eval-reports",
    "config/permissions.json",
    "config/providers.json",
    "config/mcp-clients.json",
    "bowerbird-vault.json",
];

/// 返回 M0 vault 的必备路径清单。
pub fn required_vault_paths() -> &'static [&'static str] {
    REQUIRED_VAULT_PATHS
}

