use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum WaymarkError {
    #[error("waymark is not initialized at {0}; run `git waymark init` first")]
    NotInitialized(PathBuf),

    #[error("not inside a git repository")]
    NotAGitRepo,

    #[error("git error: {0}")]
    Git(String),

    #[error("extraction error: {0}")]
    Extract(String),

    #[error("storage error: {0}")]
    Store(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, WaymarkError>;
