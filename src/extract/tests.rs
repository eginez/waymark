use crate::domain::{Language, Symbol, SymbolKind};
use crate::extract::{LanguageExtractor, RustExtractor, extractor_for, hash_bytes};

fn extract_rust(src: &str) -> Vec<Symbol> {
    let extractor = extractor_for(Language::Rust);
    assert_eq!(extractor.language(), Language::Rust);
    let blob = extractor
        .extract("deadbeef", "src/lib.rs", src.as_bytes())
        .expect("rust extraction should succeed");
    assert_eq!(blob.blob_sha, "deadbeef");
    assert_eq!(blob.path, "src/lib.rs");
    assert_eq!(blob.language, Language::Rust);
    blob.symbols
}

fn find_symbol<'a>(symbols: &'a [Symbol], kind: SymbolKind, name: &str) -> &'a Symbol {
    symbols
        .iter()
        .find(|s| s.kind == kind && s.qualified_name == name)
        .unwrap_or_else(|| panic!("missing {kind:?} symbol `{name}`"))
}

#[test]
fn extracts_all_rust_item_kinds_and_nested_mods() {
    let src = r#"
pub struct Config { pub port: u16 }
pub enum Mode { Fast, Safe }
pub trait Runner {
    fn run(&self) -> bool;
    fn label(&self) -> &'static str { "runner" }
}
pub type Port = u16;
pub const MAX_RETRIES: usize = 3;
pub static GLOBAL_NAME: &str = "waymark";

impl Config {
    pub fn new(port: u16) -> Self { Self { port } }
}

impl Runner for Config {
    fn run(&self) -> bool { self.port > 0 }
}

mod inner {
    pub fn helper(x: i32) -> i32 { x + 1 }
    pub mod deep {
        pub struct Leaf;
    }
}
"#;

    let symbols = extract_rust(src);
    let cfg = find_symbol(&symbols, SymbolKind::Struct, "Config");
    assert_eq!(cfg.symbol_id, "struct::Config");
    assert_eq!(cfg.span.start_line, 2);

    find_symbol(&symbols, SymbolKind::Enum, "Mode");
    let tr = find_symbol(&symbols, SymbolKind::Trait, "Runner");
    assert_eq!(tr.signature_text, "pub trait Runner");

    let run_sig = find_symbol(&symbols, SymbolKind::Method, "Runner::run");
    assert_eq!(run_sig.signature_text, "fn run(&self) -> bool");
    assert_eq!(run_sig.body_hash, hash_bytes(b""));

    let label = find_symbol(&symbols, SymbolKind::Method, "Runner::label");
    assert_eq!(label.signature_text, "fn label(&self) -> &'static str");

    find_symbol(&symbols, SymbolKind::TypeAlias, "Port");
    find_symbol(&symbols, SymbolKind::Const, "MAX_RETRIES");
    find_symbol(&symbols, SymbolKind::Static, "GLOBAL_NAME");
    find_symbol(&symbols, SymbolKind::Method, "Config::new");
    find_symbol(&symbols, SymbolKind::Method, "Runner for Config::run");
    find_symbol(&symbols, SymbolKind::Function, "inner::helper");
    find_symbol(&symbols, SymbolKind::Struct, "inner::deep::Leaf");
}

#[test]
fn formatting_and_comments_keep_ast_hashes_identical() {
    let before = r#"
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}
"#;
    let after = r#"
pub fn add(
    // first arg
    a: i32,
    /* second arg */
    b: i32,
) -> i32 {
    // compute sum
    a   +   b /* trailing */
}
"#;

    let sym_a = find_symbol(&extract_rust(before), SymbolKind::Function, "add").clone();
    let sym_b = find_symbol(&extract_rust(after), SymbolKind::Function, "add").clone();

    assert_eq!(sym_a.signature_hash, sym_b.signature_hash);
    assert_eq!(sym_a.body_hash, sym_b.body_hash);
    assert_ne!(sym_a.raw_hash, sym_b.raw_hash);
}

#[test]
fn signature_and_body_changes_affect_only_their_respective_hashes() {
    let base = "pub fn compute(x: i32) -> i32 { x + 1 }";
    let sig_changed = "pub fn compute(x: i64) -> i64 { x + 1 }";
    let body_changed = "pub fn compute(x: i32) -> i32 { x + 2 }";

    let s_base = find_symbol(&extract_rust(base), SymbolKind::Function, "compute").clone();
    let s_sig = find_symbol(&extract_rust(sig_changed), SymbolKind::Function, "compute").clone();
    let s_body = find_symbol(&extract_rust(body_changed), SymbolKind::Function, "compute").clone();

    assert_ne!(s_base.signature_hash, s_sig.signature_hash);
    assert_eq!(s_base.body_hash, s_sig.body_hash);

    assert_eq!(s_base.signature_hash, s_body.signature_hash);
    assert_ne!(s_base.body_hash, s_body.body_hash);
}

#[test]
fn flattens_grouped_use_declarations_identically() {
    let grouped = "use a::{c, b};";
    let separate = "use a::b;\nuse a::c;";

    let syms_grouped = extract_rust(grouped);
    let syms_separate = extract_rust(separate);

    assert_eq!(syms_grouped.len(), 2);
    assert_eq!(syms_separate.len(), 2);

    for (left, right) in syms_grouped.iter().zip(syms_separate.iter()) {
        assert_eq!(left.kind, SymbolKind::Import);
        assert_eq!(left.symbol_id, right.symbol_id);
        assert_eq!(left.qualified_name, right.qualified_name);
        assert_eq!(left.signature_text, right.signature_text);
        assert_eq!(left.signature_hash, right.signature_hash);
        assert_eq!(left.body_hash, right.body_hash);
    }
    assert_ne!(syms_grouped[0].raw_hash, syms_separate[0].raw_hash);
}

#[test]
fn flattens_nested_and_aliased_use_trees() {
    let src = "pub use crate::a::{self, b, c::{d, e as f}, *};";
    let symbols = extract_rust(src);

    let names: Vec<&str> = symbols.iter().map(|s| s.qualified_name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "crate::a",
            "crate::a::*",
            "crate::a::b",
            "crate::a::c::d",
            "crate::a::c::e as f",
        ]
    );
    assert_eq!(symbols[0].signature_text, "pub use crate::a");
}

#[test]
fn skips_local_closures_and_inner_variables() {
    let src = r#"
pub fn transform(items: Vec<i32>) -> Vec<i32> {
    let factor = 2;
    let scale = |x: i32| x * factor;
    items.into_iter().map(scale).collect()
}
"#;

    let symbols = extract_rust(src);
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].kind, SymbolKind::Function);
    assert_eq!(symbols[0].qualified_name, "transform");
}

#[test]
fn disambiguates_duplicate_symbol_ids() {
    let src = r#"
#[cfg(unix)]
pub fn platform() -> &'static str { "unix" }
#[cfg(windows)]
pub fn platform() -> &'static str { "windows" }
"#;

    let blob = RustExtractor
        .extract("abc", "src/os.rs", src.as_bytes())
        .expect("extraction should succeed");
    assert_eq!(blob.symbols.len(), 2);
    assert_eq!(blob.symbols[0].symbol_id, "fn::platform");
    assert_eq!(blob.symbols[1].symbol_id, "fn::platform#2");
}
