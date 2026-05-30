use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppErrorCode};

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

/// 应用启动时前端需要的配置状态。
///
/// Task 0.4 只基于本机 app config 判断是否需要 onboarding。
/// 后续 Task 0.5 会在 command 层继续校验 vault manifest 是否有效。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AppBootState {
    NeedsOnboarding { recent_vaults: Vec<String> },
    VaultReady { config: AppConfig },
}

/// 本机应用配置读写器。
///
/// 该结构只关心配置文件路径，不关心路径来自哪里。Tauri command 层可以用
/// `AppHandle::path()` 计算系统配置目录，单元测试也可以传入临时路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfigStore {
    config_path: PathBuf,
}

impl AppConfigStore {
    /// 创建一个指向指定配置文件的 store。
    pub fn new(config_path: PathBuf) -> Self {
        Self { config_path }
    }

    /// 返回配置文件路径，供 command 层或测试做诊断。
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// 读取配置文件。
    ///
    /// 配置不存在不是错误，返回 `AppConfig::default()`，让调用方进入 onboarding。
    /// 配置存在但无法读取或 JSON 损坏，返回可恢复错误，前端可以提示用户重选 vault。
    pub fn load(&self) -> Result<AppConfig, AppError> {
        if !self.config_path.exists() {
            return Ok(AppConfig::default());
        }

        let contents = fs::read_to_string(&self.config_path).map_err(|error| {
            AppError::new(
                AppErrorCode::ConfigReadFailed,
                "App config could not be read.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Choose another vault or recreate the local app config.")
        })?;

        serde_json::from_str(&contents).map_err(|error| {
            AppError::new(
                AppErrorCode::ConfigReadFailed,
                "App config is not valid JSON.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Choose another vault or recreate the local app config.")
        })
    }

    /// 写入完整配置。
    pub fn save(&self, config: &AppConfig) -> Result<(), AppError> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                AppError::new(
                    AppErrorCode::ConfigWriteFailed,
                    "App config directory could not be created.",
                )
                .with_detail(error.to_string())
                .with_recovery_hint("Choose a writable application config location.")
            })?;
        }

        let contents = serde_json::to_string_pretty(config).map_err(|error| {
            AppError::new(
                AppErrorCode::ConfigWriteFailed,
                "App config could not be serialized.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Try saving the app config again.")
        })?;

        fs::write(&self.config_path, format!("{contents}\n")).map_err(|error| {
            AppError::new(
                AppErrorCode::ConfigWriteFailed,
                "App config could not be written.",
            )
            .with_detail(error.to_string())
            .with_recovery_hint("Choose a writable application config location.")
        })
    }

    /// 记录一次成功打开的 vault，并维护最近 vault 列表。
    pub fn record_opened_vault(
        &self,
        vault_path: &Path,
        opened_at: impl Into<String>,
    ) -> Result<AppConfig, AppError> {
        let mut config = self.load()?;
        let vault_path = vault_path.to_string_lossy().to_string();

        config.last_opened_vault_path = Some(vault_path.clone());
        config.last_opened_at = Some(opened_at.into());
        config.recent_vaults.retain(|path| path != &vault_path);
        config.recent_vaults.insert(0, vault_path);

        self.save(&config)?;
        Ok(config)
    }

    /// 读取启动状态。
    pub fn boot_state(&self) -> Result<AppBootState, AppError> {
        let config = self.load()?;

        match config.last_opened_vault_path {
            Some(_) => Ok(AppBootState::VaultReady { config }),
            None => Ok(AppBootState::NeedsOnboarding {
                recent_vaults: config.recent_vaults,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::{
        config::{AppBootState, AppConfigStore},
        errors::AppErrorCode,
    };

    fn unique_temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after UNIX_EPOCH")
            .as_nanos();
        std::env::temp_dir().join(format!("bowerbird-config-{name}-{nanos}"))
    }

    #[test]
    fn missing_config_returns_needs_onboarding() {
        let store = AppConfigStore::new(unique_temp_path("missing").join("app-config.json"));

        let state = store
            .boot_state()
            .expect("missing config should be recoverable");

        assert_eq!(
            state,
            AppBootState::NeedsOnboarding {
                recent_vaults: Vec::new()
            }
        );
    }

    #[test]
    fn saving_then_loading_config_restores_last_opened_vault() {
        let config_path = unique_temp_path("restore").join("app-config.json");
        let store = AppConfigStore::new(config_path.clone());
        let vault_path = unique_temp_path("vault");

        store
            .record_opened_vault(&vault_path, "2026-05-30T00:00:00Z")
            .expect("recording opened vault should write config");

        let restarted_store = AppConfigStore::new(config_path);
        let config = restarted_store
            .load()
            .expect("config should be readable after restart");

        assert_eq!(
            config.last_opened_vault_path,
            Some(vault_path.to_string_lossy().to_string())
        );
        assert_eq!(
            config.recent_vaults,
            vec![vault_path.to_string_lossy().to_string()]
        );
        assert_eq!(
            config.last_opened_at,
            Some("2026-05-30T00:00:00Z".to_string())
        );
    }

    #[test]
    fn record_opened_vault_deduplicates_and_moves_path_to_front() {
        let config_path = unique_temp_path("recent").join("app-config.json");
        let store = AppConfigStore::new(config_path);
        let first = unique_temp_path("vault-a");
        let second = unique_temp_path("vault-b");

        store
            .record_opened_vault(&first, "2026-05-30T00:00:00Z")
            .expect("first vault should be recorded");
        store
            .record_opened_vault(&second, "2026-05-30T00:01:00Z")
            .expect("second vault should be recorded");
        store
            .record_opened_vault(&first, "2026-05-30T00:02:00Z")
            .expect("reopened vault should move to front");

        let config = store.load().expect("config should load");

        assert_eq!(
            config.recent_vaults,
            vec![
                first.to_string_lossy().to_string(),
                second.to_string_lossy().to_string()
            ]
        );
    }

    #[test]
    fn corrupted_config_returns_recoverable_error() {
        let config_path = unique_temp_path("corrupt").join("app-config.json");
        fs::create_dir_all(config_path.parent().expect("config should have parent"))
            .expect("test should create parent directory");
        fs::write(&config_path, "{ not valid json").expect("test should write corrupt config");
        let store = AppConfigStore::new(config_path);

        let error = store
            .boot_state()
            .expect_err("corrupt config should return a recoverable error");

        assert_eq!(error.code, AppErrorCode::ConfigReadFailed);
        assert!(error.recovery_hint.is_some());
    }
}
