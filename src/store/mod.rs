mod codec;
mod memory;
mod relate_store;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::domain::BlobSymbols;
use crate::error::Result;

pub use memory::MemoryStore;
pub use relate_store::RelateStore;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Abstraction over persistent graph storage (v0: embedded Relate at `.git/waymark/graph.rl`).
pub trait GraphStore {
    fn has_blob(&self, blob_sha: &str) -> Result<bool>;
    fn load_blob_symbols(&self, blob_sha: &str, path: &str) -> Result<Option<BlobSymbols>>;
    fn save_blob_symbols(&self, blob: &BlobSymbols) -> Result<()>;
    fn link_commit_blob(&self, commit_sha: &str, path: &str, blob_sha: &str) -> Result<()>;
    fn query_cypher(&self, cypher: &str) -> Result<QueryResult>;
}
