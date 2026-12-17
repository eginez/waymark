use waymark::domain::{BlobSymbols, Language, Symbol, SymbolKind};
use waymark::extract::extractor_for;

fn extract(source: &str) -> BlobSymbols {
    let language = Language::from_path("sample.go").expect("Go registered");
    extractor_for(language)
        .extract("blob", "sample.go", source.as_bytes())
        .expect("Go extracts")
}

fn symbol<'a>(blob: &'a BlobSymbols, name: &str) -> &'a Symbol {
    blob.symbols
        .iter()
        .find(|symbol| symbol.qualified_name == name)
        .unwrap_or_else(|| panic!("missing symbol {name}: {:?}", blob.symbols))
}

#[test]
fn extracts_grouped_declarations_and_qualifies_receiver_methods() {
    let blob = extract(
        r#"package sample
import (
    "fmt"
    ioalias "io"
)
type (
    Box[T any] struct { Value T }
    Reader interface { Read() int }
    Number int
    Alias = Number
)
const (
    Limit, fallback int = 5, 1
    Inherited, another
)
var (
    Data, private = 1, 2
    output Reader
)
func (r *Box[T]) Run() T { return r.Value }
func (n Number) Run() int { return int(n) }
func (Number) Écrire() {}
func init() { local := 1; _ = local }
func init() {}
"#,
    );
    assert_eq!(blob.language, Language::Go);
    for (name, kind) in [
        ("\"fmt\"", SymbolKind::Import),
        ("ioalias \"io\"", SymbolKind::Import),
        ("Box", SymbolKind::Struct),
        ("Reader", SymbolKind::Trait),
        ("Number", SymbolKind::TypeAlias),
        ("Alias", SymbolKind::TypeAlias),
        ("Limit", SymbolKind::Const),
        ("fallback", SymbolKind::Const),
        ("Inherited", SymbolKind::Const),
        ("another", SymbolKind::Const),
        ("Data", SymbolKind::Static),
        ("private", SymbolKind::Static),
        ("output", SymbolKind::Static),
        ("Box::Run", SymbolKind::Method),
        ("Number::Run", SymbolKind::Method),
        ("Number::Écrire", SymbolKind::Method),
        ("init", SymbolKind::Function),
    ] {
        assert_eq!(symbol(&blob, name).kind, kind, "{name}");
    }
    assert_eq!(blob.symbols.len(), 18);
    assert!(blob.symbols.iter().any(|sym| sym.symbol_id == "fn::init#2"));
    assert!(symbol(&blob, "Number::Écrire").is_exported(Language::Go));
    assert!(!symbol(&blob, "private").is_exported(Language::Go));
}

#[test]
fn hashes_go_ast_without_comments_or_optional_separators() {
    let compact = extract("package p\nfunc Count(x int) int { x++; return x }\n");
    let formatted = extract(
        "package p\nfunc Count(\n x int, /* units */\n) int {\n x++\n // Note\n return x\n}\n",
    );
    let (compact, formatted) = (symbol(&compact, "Count"), symbol(&formatted, "Count"));
    assert_eq!(compact.signature_hash, formatted.signature_hash);
    assert_eq!(compact.body_hash, formatted.body_hash);
    assert_ne!(compact.raw_hash, formatted.raw_hash);
}

#[test]
fn formats_go_block_signatures_without_comments_and_preserves_tags() {
    let blob = extract(
        r#"package p
type Box[T any] struct {
    // embedded
    *pkg.Thing
    A, B /* inline */   T `note:"one  two // literal"`
}
type Reader interface {
    pkg.Base
    Read(/* buffer */ b []byte)   (int, error) // inline
}
type Empty struct{/* empty */}
type Marker interface{}
type Alias = Box[int]
type BlockAlias = struct{ X int }
"#,
    );
    for (name, expected) in [
        (
            "Box",
            "type Box[T any] struct {\n  *pkg.Thing\n  A, B T `note:\"one  two // literal\"`\n}",
        ),
        (
            "Reader",
            "type Reader interface {\n  pkg.Base\n  Read(b []byte) (int, error)\n}",
        ),
        ("Empty", "type Empty struct {}"),
        ("Marker", "type Marker interface {}"),
        ("Alias", "type Alias = Box[int]"),
        ("BlockAlias", "type BlockAlias = struct {\n  X int\n}"),
    ] {
        assert_eq!(symbol(&blob, name).signature_text, expected);
    }
}

#[test]
fn normalizes_grouped_and_individual_imports() {
    let grouped = extract("package p\nimport (\n \"fmt\"\n . \"math\"\n _ \"embed\"\n)\n");
    let separate = extract("package p\nimport _ \"embed\"\nimport .  \"math\"\nimport \"fmt\"\n");
    for name in ["\"fmt\"", ". \"math\"", "_ \"embed\""] {
        let (left, right) = (symbol(&grouped, name), symbol(&separate, name));
        assert_eq!(left.symbol_id, right.symbol_id);
        assert_eq!(left.signature_hash, right.signature_hash);
        assert_eq!(left.body_hash, right.body_hash);
        assert_ne!(left.raw_hash, right.raw_hash);
    }
}
