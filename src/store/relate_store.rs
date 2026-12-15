use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use relate::{Connection, Database, QueryResult as RelateResult, Value};

use crate::domain::BlobSymbols;
use crate::error::{Result, WaymarkError};
use crate::store::codec::{
    blob_params, convert_query_result, link_commit_blob_params, parse_blob_language, parse_symbols,
    sha_params, symbol_params,
};
use crate::store::{GraphStore, QueryResult};

const CYPHER_HAS_BLOB: &str = "MATCH (b:Blob {blob_sha: $blob_sha}) RETURN b.blob_sha LIMIT 1";
const CYPHER_LOAD_BLOB: &str = "MATCH (b:Blob {blob_sha: $blob_sha}) RETURN b.language LIMIT 1";
const CYPHER_LOAD_SYMBOLS: &str = "\
MATCH (:Blob {blob_sha: $blob_sha})-[:CONTAINS]->(s:Symbol) \
RETURN s.symbol_id, s.kind, s.qualified_name, s.signature_text, \
       s.signature_hash, s.body_hash, s.raw_hash, s.start_line, s.end_line \
ORDER BY s.start_line, s.symbol_id";
const CYPHER_MERGE_BLOB: &str = "MERGE (b:Blob {blob_sha: $blob_sha}) SET b.language = $language";
const CYPHER_MERGE_SYMBOL: &str = "\
MATCH (b:Blob {blob_sha: $blob_sha}) \
MERGE (s:Symbol {blob_sha: $blob_sha, symbol_id: $symbol_id}) \
SET s.kind = $kind, \
    s.qualified_name = $qualified_name, \
    s.signature_text = $signature_text, \
    s.signature_hash = $signature_hash, \
    s.body_hash = $body_hash, \
    s.raw_hash = $raw_hash, \
    s.start_line = $start_line, \
    s.end_line = $end_line \
MERGE (b)-[:CONTAINS]->(s)";
const CYPHER_LINK_COMMIT_BLOB: &str = "\
MERGE (c:Commit {commit_sha: $commit_sha}) \
MERGE (b:Blob {blob_sha: $blob_sha}) \
MERGE (c)-[:HAS_BLOB {path: $path}]->(b)";

/// Embedded Relate graph store persisted at `.git/waymark/graph.rl`.
pub struct RelateStore {
    // Dropped before `db` so the connection's worker exits before the database closes.
    conn: Mutex<Connection>,
    db: Database,
}

impl RelateStore {
    /// Creates parent directories if needed, initializes a Relate store at `path`,
    /// and verifies it is ready for queries.
    pub fn init(path: &Path) -> Result<Self> {
        ensure_parent_dir(path)?;
        let store = Self::open_database(path)?;
        store.verify_ready()?;
        store.db.checkpoint().map_err(store_err)?;
        Ok(store)
    }

    /// Opens an existing Relate store at `path`, returning `WaymarkError::NotInitialized`
    /// if the file does not exist.
    pub fn open(path: &Path) -> Result<Self> {
        ensure_store_exists(path)?;
        Self::open_database(path)
    }

    fn open_database(path: &Path) -> Result<Self> {
        let uri = path_to_uri(path)?;
        let db = Database::open(uri).map_err(store_err)?;
        let conn = db.connect().map_err(store_err)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db,
        })
    }

    fn verify_ready(&self) -> Result<()> {
        let mut conn = self.lock_conn()?;
        conn.query("RETURN 1").map_err(store_err)?;
        Ok(())
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| WaymarkError::Store("relate connection lock poisoned".to_string()))
    }

    fn query_params(&self, cypher: &str, params: BTreeMap<String, Value>) -> Result<RelateResult> {
        let mut conn = self.lock_conn()?;
        conn.query_with_params(cypher, params).map_err(store_err)
    }
}

impl GraphStore for RelateStore {
    fn has_blob(&self, blob_sha: &str) -> Result<bool> {
        let result = self.query_params(CYPHER_HAS_BLOB, sha_params(blob_sha))?;
        Ok(!result.rows.is_empty())
    }

    fn load_blob_symbols(&self, blob_sha: &str, path: &str) -> Result<Option<BlobSymbols>> {
        let blob_result = self.query_params(CYPHER_LOAD_BLOB, sha_params(blob_sha))?;
        let Some(language) = parse_blob_language(&blob_result.rows)? else {
            return Ok(None);
        };
        let symbols_result = self.query_params(CYPHER_LOAD_SYMBOLS, sha_params(blob_sha))?;
        let symbols = parse_symbols(&symbols_result.rows)?;
        Ok(Some(BlobSymbols {
            blob_sha: blob_sha.to_string(),
            path: path.to_string(),
            language,
            symbols,
        }))
    }

    fn save_blob_symbols(&self, blob: &BlobSymbols) -> Result<()> {
        if self.has_blob(&blob.blob_sha)? {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        conn.begin().map_err(store_err)?;
        let write_result = write_blob_in_txn(&mut conn, blob);
        finish_txn(&mut conn, write_result)
    }

    fn link_commit_blob(&self, commit_sha: &str, path: &str, blob_sha: &str) -> Result<()> {
        self.query_params(
            CYPHER_LINK_COMMIT_BLOB,
            link_commit_blob_params(commit_sha, path, blob_sha),
        )?;
        Ok(())
    }

    fn query_cypher(&self, cypher: &str) -> Result<QueryResult> {
        let mut conn = self.lock_conn()?;
        let result = conn.query(cypher).map_err(store_err)?;
        Ok(convert_query_result(result))
    }
}

fn write_blob_in_txn(conn: &mut Connection, blob: &BlobSymbols) -> Result<()> {
    conn.query_with_params(CYPHER_MERGE_BLOB, blob_params(blob))
        .map_err(store_err)?;
    for symbol in &blob.symbols {
        conn.query_with_params(CYPHER_MERGE_SYMBOL, symbol_params(&blob.blob_sha, symbol))
            .map_err(store_err)?;
    }
    Ok(())
}

fn finish_txn(conn: &mut Connection, result: Result<()>) -> Result<()> {
    match result {
        Ok(()) => {
            conn.commit().map_err(store_err)?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.rollback();
            Err(err)
        }
    }
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn ensure_store_exists(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(WaymarkError::NotInitialized(path.to_path_buf()));
    }
    Ok(())
}

fn path_to_uri(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| {
        WaymarkError::Store(format!("store path is not valid UTF-8: {}", path.display()))
    })
}

fn store_err(err: relate::Error) -> WaymarkError {
    WaymarkError::Store(err.to_string())
}
