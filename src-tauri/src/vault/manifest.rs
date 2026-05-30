use serde::{Deserialize, Serialize};

/// 当前 vault manifest 的 schema 版本。
///
/// 当 manifest 结构发生不兼容变化时递增。M0 初始版本为 1。
pub const VAULT_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Bowerbird Vault 的身份和兼容性信息。
///
/// 这个结构会在 Task 0.3 写入 `bowerbird-vault.json`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultManifest {
    pub schema_version: u32,
    pub app_min_version: String,
    pub created_at: String,
    pub updated_at: String,
    pub vault_id: String,
    pub display_name: String,
}

impl VaultManifest {
    /// 创建一个新的 vault manifest。
    ///
    /// `created_at` 和 `updated_at` 在初始化时保持一致。Task 0.3 再负责生成真实时间。
    pub fn new(vault_id: String, display_name: String, created_at: String) -> Self {
        Self {
            schema_version: VAULT_MANIFEST_SCHEMA_VERSION,
            app_min_version: env!("CARGO_PKG_VERSION").to_string(),
            updated_at: created_at.clone(),
            created_at,
            vault_id,
            display_name,
        }
    }
}

