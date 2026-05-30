mod app;
pub mod chunking;
pub mod commands;
pub mod config;
pub mod conflicts;
pub mod db;
pub mod errors;
pub mod eval;
pub mod export;
pub mod jobs;
pub mod memory;
pub mod mcp;
pub mod permissions;
pub mod security;
pub mod sources;
pub mod vault;

// 移动端构建时，Tauri 需要一个特殊入口；桌面端构建时该属性不会改变运行方式。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app::run()
}

#[cfg(test)]
mod tests {
    use crate::{
        commands,
        config::AppConfig,
        vault::{bootstrap, manifest::VaultManifest},
    };

    #[test]
    fn app_version_command_returns_cargo_package_version() {
        assert_eq!(commands::get_app_version(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn app_config_default_starts_without_a_selected_vault() {
        let config = AppConfig::default();

        assert!(config.last_opened_vault_path.is_none());
        assert!(config.recent_vaults.is_empty());
        assert!(config.last_opened_at.is_none());
    }

    #[test]
    fn vault_manifest_new_records_required_identity_fields() {
        let manifest = VaultManifest::new(
            "vault_01".to_string(),
            "Bowerbird Vault".to_string(),
            "2026-05-30T00:00:00Z".to_string(),
        );

        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.app_min_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(manifest.vault_id, "vault_01");
        assert_eq!(manifest.display_name, "Bowerbird Vault");
        assert_eq!(manifest.created_at, "2026-05-30T00:00:00Z");
        assert_eq!(manifest.updated_at, "2026-05-30T00:00:00Z");
    }

    #[test]
    fn bootstrap_required_paths_match_m0_vault_layout() {
        let paths = bootstrap::required_vault_paths();

        assert!(paths.contains(&"bowerbird.sqlite"));
        assert!(paths.contains(&"indexes/fts"));
        assert!(paths.contains(&"indexes/vector"));
        assert!(paths.contains(&"sources/extracted_text"));
        assert!(paths.contains(&"exports/eval-reports"));
        assert!(paths.contains(&"config/permissions.json"));
        assert!(paths.contains(&"config/providers.json"));
        assert!(paths.contains(&"config/mcp-clients.json"));
        assert!(paths.contains(&"bowerbird-vault.json"));
    }
}
