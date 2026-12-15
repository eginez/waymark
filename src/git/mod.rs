mod batch;
mod cli_store;
mod parse;
mod range;

#[cfg(test)]
mod cli_store_tests;
#[cfg(test)]
mod parse_tests;

use std::collections::HashMap;
use std::path::PathBuf;

use crate::domain::{ChangedFile, RevisionRange};
use crate::error::Result;

pub use cli_store::CliGitStore;

/// Abstraction over Git repository access (v0: `git` CLI; future: `git2`).
pub trait GitStore {
    fn git_dir(&self) -> Result<PathBuf>;
    fn resolve_range(&self, spec: Option<&str>) -> Result<RevisionRange>;
    fn changed_files(&self, range: &RevisionRange) -> Result<Vec<ChangedFile>>;
    fn read_blobs(&self, shas: &[String]) -> Result<HashMap<String, Vec<u8>>>;
}
