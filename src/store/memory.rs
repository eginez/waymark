//! Ephemeral in-memory `GraphStore` used when `.git/waymark/graph.rl` is not initialized.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::domain::BlobSymbols;
use crate::error::{Result, WaymarkError};
use crate::store::{GraphStore, QueryResult};

#[derive(Debug, Default)]
pub struct MemoryStore {
    blobs: RefCell<HashMap<String, BlobSymbols>>,
}

impl MemoryStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl GraphStore for MemoryStore {
    fn has_blob(&self, blob_sha: &str) -> Result<bool> {
        Ok(self.blobs.borrow().contains_key(blob_sha))
    }

    fn load_blob_symbols(&self, blob_sha: &str, path: &str) -> Result<Option<BlobSymbols>> {
        let map = self.blobs.borrow();
        Ok(map.get(blob_sha).map(|blob| BlobSymbols {
            path: path.to_string(),
            ..blob.clone()
        }))
    }

    fn save_blob_symbols(&self, blob: &BlobSymbols) -> Result<()> {
        self.blobs
            .borrow_mut()
            .entry(blob.blob_sha.clone())
            .or_insert_with(|| blob.clone());
        Ok(())
    }

    fn link_commit_blob(&self, _commit_sha: &str, _path: &str, _blob_sha: &str) -> Result<()> {
        Ok(())
    }

    fn query_cypher(&self, _cypher: &str) -> Result<QueryResult> {
        Err(WaymarkError::Store(
            "cypher queries require an initialized graph; run `git waymark init`".to_string(),
        ))
    }
}
