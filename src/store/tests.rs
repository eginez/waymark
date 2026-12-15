use tempfile::tempdir;

use crate::domain::{BlobSymbols, Language, Span, Symbol, SymbolKind};
use crate::error::WaymarkError;
use crate::store::{GraphStore, RelateStore};

fn sample_symbol(name: &str, start_line: u32, end_line: u32) -> Symbol {
    Symbol {
        symbol_id: format!("fn:{name}"),
        kind: SymbolKind::Function,
        qualified_name: name.to_string(),
        signature_text: format!("pub fn {name}() -> usize"),
        signature_hash: format!("sig_{name}"),
        body_hash: format!("body_{name}"),
        raw_hash: format!("raw_{name}"),
        span: Span {
            start_line,
            end_line,
        },
    }
}

fn sample_blob(blob_sha: &str, path: &str, symbols: Vec<Symbol>) -> BlobSymbols {
    BlobSymbols {
        blob_sha: blob_sha.to_string(),
        path: path.to_string(),
        language: Language::Rust,
        symbols,
    }
}

#[test]
fn init_creates_store_and_open_fails_when_missing() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join(".git/waymark/graph.rl");

    let missing = RelateStore::open(&db_path);
    assert!(matches!(missing, Err(WaymarkError::NotInitialized(p)) if p == db_path));

    let store = RelateStore::init(&db_path).expect("init store");
    assert!(db_path.exists());
    drop(store);

    let reopened = RelateStore::open(&db_path).expect("reopen initialized store");
    assert!(!reopened.has_blob("deadbeef").expect("has_blob"));
}

#[test]
fn save_and_load_blob_symbols_persist_across_reopen() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("waymark/graph.rl");
    let blob = sample_blob(
        "blob_abc123",
        "src/lib.rs",
        vec![sample_symbol("alpha", 1, 5), sample_symbol("beta", 10, 20)],
    );

    {
        let store = RelateStore::init(&db_path).expect("init");
        assert!(!store.has_blob(&blob.blob_sha).expect("before save"));
        store.save_blob_symbols(&blob).expect("save blob");
        assert!(store.has_blob(&blob.blob_sha).expect("after save"));

        let loaded = store
            .load_blob_symbols(&blob.blob_sha, "src/lib.rs")
            .expect("load before reopen");
        assert_eq!(loaded, Some(blob.clone()));
    }

    let reopened = RelateStore::open(&db_path).expect("reopen");
    assert!(reopened.has_blob(&blob.blob_sha).expect("has after reopen"));
    let loaded = reopened
        .load_blob_symbols(&blob.blob_sha, "src/lib.rs")
        .expect("load after reopen");
    assert_eq!(loaded, Some(blob));
    assert_eq!(
        reopened
            .load_blob_symbols("missing_sha", "src/missing.rs")
            .expect("missing blob"),
        None
    );
}

#[test]
fn empty_blob_returns_some_with_no_symbols() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("graph.rl");
    let empty_blob = sample_blob("blob_empty", "src/empty.rs", Vec::new());

    {
        let store = RelateStore::init(&db_path).expect("init");
        store.save_blob_symbols(&empty_blob).expect("save empty");
    }

    let reopened = RelateStore::open(&db_path).expect("reopen");
    assert!(reopened.has_blob("blob_empty").expect("has empty blob"));
    let loaded = reopened
        .load_blob_symbols("blob_empty", "src/empty.rs")
        .expect("load empty blob");
    assert_eq!(loaded, Some(empty_blob));
}

#[test]
fn saving_same_blob_twice_is_idempotent() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("graph.rl");
    let blob = sample_blob(
        "blob_dup",
        "src/dup.rs",
        vec![sample_symbol("only_once", 1, 3)],
    );

    let store = RelateStore::init(&db_path).expect("init");
    store.save_blob_symbols(&blob).expect("first save");
    store.save_blob_symbols(&blob).expect("second save");

    let loaded = store
        .load_blob_symbols("blob_dup", "src/dup.rs")
        .expect("load")
        .expect("blob present");
    assert_eq!(loaded.symbols.len(), 1);

    let counts = store
        .query_cypher(
            "MATCH (b:Blob {blob_sha: 'blob_dup'})-[:CONTAINS]->(s:Symbol) RETURN count(s) AS cnt",
        )
        .expect("count query");
    assert_eq!(counts.columns, vec!["cnt"]);
    assert_eq!(counts.rows, vec![vec!["1"]]);
}

#[test]
fn link_commit_blob_and_query_cypher_traverse_graph() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("graph.rl");
    let blob = sample_blob(
        "blob_999",
        "src/calc.rs",
        vec![sample_symbol("compute", 4, 9)],
    );

    {
        let store = RelateStore::init(&db_path).expect("init");
        store.save_blob_symbols(&blob).expect("save blob");
        store
            .link_commit_blob("commit_111", "src/calc.rs", "blob_999")
            .expect("first link");
        store
            .link_commit_blob("commit_111", "src/calc.rs", "blob_999")
            .expect("idempotent link");
    }

    let reopened = RelateStore::open(&db_path).expect("reopen");
    let result = reopened
        .query_cypher(
            "MATCH (c:Commit {commit_sha: 'commit_111'})-[r:HAS_BLOB]->(b:Blob)-[:CONTAINS]->(s:Symbol) \
             RETURN c.commit_sha AS commit, r.path AS path, b.blob_sha AS blob, s.qualified_name AS sym",
        )
        .expect("traversal query");

    assert_eq!(result.columns, vec!["commit", "path", "blob", "sym"]);
    assert_eq!(
        result.rows,
        vec![vec!["commit_111", "src/calc.rs", "blob_999", "compute"]]
    );
}
