use serde::{Deserialize, Serialize};

/// 应用内统一错误码。
///
/// Task 0.2 先建立错误模型骨架；后续 task 会把文件系统、配置、vault
/// 初始化等失败路径映射到这些错误码。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppErrorCode {
    VaultPathNotFound,
    VaultPathNotWritable,
    VaultAlreadyExists,
    VaultManifestInvalid,
    VaultBootstrapPartialFailure,
    ConfigReadFailed,
    ConfigWriteFailed,
    DialogCanceled,
    DatabaseOpenFailed,
    DatabaseMigrationFailed,
    DatabaseSchemaInvalid,
    PermissionDenied,
    PermissionReadFailed,
    PermissionWriteFailed,
    SourcePathNotFound,
    SourceUnsupportedType,
    SourceUrlInvalid,
    SourceRegistryFailed,
    GitRepoInvalid,
}

/// 返回给前端的统一错误结构。
///
/// Tauri command 后续可以返回 `Result<T, AppError>`，前端据此展示错误文案和恢复建议。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
    pub detail: Option<String>,
    pub recovery_hint: Option<String>,
}

impl AppError {
    /// 创建一个只有错误码和用户可读信息的错误。
    pub fn new(code: AppErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
            recovery_hint: None,
        }
    }

    /// 补充底层错误细节，主要用于日志或开发调试。
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// 补充面向用户的恢复建议。
    pub fn with_recovery_hint(mut self, recovery_hint: impl Into<String>) -> Self {
        self.recovery_hint = Some(recovery_hint.into());
        self
    }
}
