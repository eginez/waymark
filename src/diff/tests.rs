use std::collections::HashMap;

use crate::domain::{
    BlobSymbols, ChangeKind, DiffReport, ImportChange, Language, SignatureChange, Span, Symbol,
    SymbolKind,
};

use super::{DiffInput, compute_diff};

fn sym(kind: SymbolKind, name: &str, hashes: (&str, &str, &str), line: u32) -> Symbol {
    Symbol {
        symbol_id: format!("{}:{name}", kind.as_str()),
        kind,
        qualified_name: name.to_string(),
        signature_text: format!("{} {name}()", kind.as_str()),
        signature_hash: hashes.0.to_string(),
        body_hash: hashes.1.to_string(),
        raw_hash: hashes.2.to_string(),
        span: Span {
            start_line: line,
            end_line: line + 1,
        },
    }
}

fn with_sig(mut symbol: Symbol, sig: &str) -> Symbol {
    symbol.signature_text = sig.to_string();
    symbol
}

fn import_sym(path: &str, raw_hash: &str, line: u32) -> Symbol {
    sym(SymbolKind::Import, path, ("imp-s", "imp-b", raw_hash), line)
}

fn blob(sha: &str, path: &str, symbols: Vec<Symbol>) -> BlobSymbols {
    BlobSymbols {
        blob_sha: sha.to_string(),
        path: path.to_string(),
        language: Language::Rust,
        symbols,
    }
}

fn run_diff(base: Vec<BlobSymbols>, head: Vec<BlobSymbols>, unsupported: usize) -> DiffReport {
    let code_files_touched = base.len().max(head.len());
    compute_diff(DiffInput {
        range: "main..HEAD".to_string(),
        base_blobs: base,
        head_blobs: head,
        blob_contents: HashMap::new(),
        code_files_touched,
        unsupported_files: unsupported,
        generated_files: Vec::new(),
        added_files: Default::default(),
        exports_only: false,
    })
}

#[test]
fn classifies_signature_logic_cosmetic_and_unchanged() {
    let base = vec![blob(
        "b1",
        "src/lib.rs",
        vec![
            with_sig(
                sym(SymbolKind::Function, "sig_both", ("s1", "b1", "r1"), 10),
                "fn sig_both()",
            ),
            sym(SymbolKind::Function, "logic_only", ("s2", "b2", "r2"), 20),
            sym(SymbolKind::Function, "cosmetic", ("s3", "b3", "r3"), 30),
            sym(SymbolKind::Function, "same", ("s4", "b4", "r4"), 40),
        ],
    )];
    let head = vec![blob(
        "h1",
        "src/lib.rs",
        vec![
            with_sig(
                sym(SymbolKind::Function, "sig_both", ("s1n", "b1n", "r1n"), 12),
                "fn sig_both(x: i32)",
            ),
            sym(SymbolKind::Function, "logic_only", ("s2", "b2n", "r2n"), 22),
            sym(SymbolKind::Function, "cosmetic", ("s3", "b3", "r3n"), 32),
            sym(SymbolKind::Function, "same", ("s4", "b4", "r4"), 40),
        ],
    )];

    let report = run_diff(base, head, 2);

    assert_eq!(report.symbols_touched, 3);
    assert_eq!(report.unsupported_files, 2);
    assert_eq!(
        report.signature_changes,
        vec![SignatureChange {
            kind: SymbolKind::Function,
            qualified_name: "sig_both".to_string(),
            path: "src/lib.rs".to_string(),
            line: 12,
            lines_added: 0,
            lines_removed: 0,
            old_signature: "fn sig_both()".to_string(),
            new_signature: "fn sig_both(x: i32)".to_string(),
        }]
    );
    assert_eq!(report.logic_changes.len(), 1);
    assert_eq!(report.logic_changes[0].qualified_name, "logic_only");
    assert_eq!(report.logic_changes[0].change, ChangeKind::LogicChanged);
    assert_eq!(report.noise.len(), 1);
    assert_eq!(report.noise[0].qualified_name, "cosmetic");
    assert_eq!(report.noise[0].change, ChangeKind::Cosmetic);
}

#[test]
fn classifies_moved_and_renamed_symbols() {
    let base = vec![blob(
        "b1",
        "src/old.rs",
        vec![
            sym(SymbolKind::Function, "move_same", ("s1", "b_mv", "r1"), 5),
            sym(SymbolKind::Function, "move_ren", ("s2", "b_mr", "r2"), 15),
            sym(SymbolKind::Function, "old_name", ("s3", "b_rn", "r3"), 25),
        ],
    )];
    let head = vec![
        blob(
            "h1",
            "src/old.rs",
            vec![sym(
                SymbolKind::Function,
                "new_name",
                ("s3n", "b_rn", "r3n"),
                25,
            )],
        ),
        blob(
            "h2",
            "src/new.rs",
            vec![
                sym(SymbolKind::Function, "move_same", ("s1", "b_mv", "r1"), 8),
                sym(
                    SymbolKind::Function,
                    "moved_renamed",
                    ("s2n", "b_mr", "r2n"),
                    18,
                ),
            ],
        ),
    ];

    let report = run_diff(base, head, 0);

    assert_eq!(report.symbols_touched, 3);
    assert!(report.added_removed.is_empty());
    let summary: Vec<_> = report
        .noise
        .iter()
        .map(|n| (n.change, n.old_name.as_deref(), n.old_path.as_deref()))
        .collect();
    assert_eq!(
        summary,
        vec![
            (ChangeKind::Moved, None, Some("src/old.rs")),
            (ChangeKind::Moved, Some("move_ren"), Some("src/old.rs")),
            (ChangeKind::Renamed, Some("old_name"), Some("src/old.rs")),
        ]
    );
}

#[test]
fn classifies_added_removed_and_kind_mismatch() {
    let base = vec![blob(
        "b1",
        "src/old.rs",
        vec![
            sym(
                SymbolKind::Struct,
                "RemovedStruct",
                ("s4", "b_rem", "r4"),
                35,
            ),
            sym(SymbolKind::Function, "kind_a", ("s5", "b_kind", "r5"), 45),
        ],
    )];
    let head = vec![
        blob(
            "h1",
            "src/old.rs",
            vec![sym(
                SymbolKind::Method,
                "kind_b",
                ("s5n", "b_kind", "r5n"),
                45,
            )],
        ),
        blob(
            "h2",
            "src/new.rs",
            vec![sym(
                SymbolKind::Enum,
                "AddedEnum",
                ("s6", "b_add", "r6"),
                28,
            )],
        ),
    ];

    let report = run_diff(base, head, 0);

    assert!(report.noise.is_empty());
    let changes: Vec<_> = report
        .added_removed
        .iter()
        .map(|c| (c.qualified_name.as_str(), c.change))
        .collect();
    assert_eq!(
        changes,
        vec![
            ("AddedEnum", ChangeKind::Added),
            ("RemovedStruct", ChangeKind::Removed),
            ("kind_a", ChangeKind::Removed),
            ("kind_b", ChangeKind::Added),
        ]
    );
}

#[test]
fn diffs_imports_and_collapses_reordered_imports_as_cosmetic() {
    let base = vec![blob(
        "b1",
        "src/app.rs",
        vec![
            import_sym("std::fmt", "raw1", 1),
            import_sym("crate::old::Legacy", "raw2", 2),
            import_sym("std::io", "raw3", 3),
        ],
    )];
    let head = vec![blob(
        "h1",
        "src/app.rs",
        vec![
            import_sym("std::fmt", "raw1", 1),
            import_sym("std::io", "raw3_reformatted", 2),
            import_sym("crate::retry::Backoff", "raw4", 4),
        ],
    )];

    let report = run_diff(base, head, 0);

    assert_eq!(
        report.imports,
        vec![
            ImportChange {
                path: "src/app.rs".to_string(),
                line: 2,
                import_path: "crate::old::Legacy".to_string(),
                added: false,
            },
            ImportChange {
                path: "src/app.rs".to_string(),
                line: 4,
                import_path: "crate::retry::Backoff".to_string(),
                added: true,
            },
        ]
    );
    assert_eq!(report.noise.len(), 1);
    assert_eq!(report.noise[0].kind, SymbolKind::Import);
    assert_eq!(report.noise[0].change, ChangeKind::Cosmetic);
    assert_eq!(report.symbols_touched, 3);
}

#[test]
fn matches_duplicate_bodies_deterministically_one_to_one() {
    let base = vec![blob(
        "b1",
        "src/a.rs",
        vec![
            sym(SymbolKind::Function, "first", ("s1", "same_body", "r1"), 10),
            sym(
                SymbolKind::Function,
                "second",
                ("s2", "same_body", "r2"),
                20,
            ),
        ],
    )];
    let head = vec![blob(
        "h1",
        "src/b.rs",
        vec![sym(
            SymbolKind::Function,
            "target",
            ("s3", "same_body", "r3"),
            5,
        )],
    )];

    let report = run_diff(base, head, 0);

    assert_eq!(report.noise.len(), 1);
    assert_eq!(report.noise[0].old_name.as_deref(), Some("first"));
    assert_eq!(report.added_removed.len(), 1);
    assert_eq!(report.added_removed[0].qualified_name, "second");
    assert_eq!(report.added_removed[0].change, ChangeKind::Removed);
}
