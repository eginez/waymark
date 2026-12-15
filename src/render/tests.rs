use crate::domain::{
    ChangeKind, DiffReport, ImportChange, NoiseItem, SignatureChange, SymbolChange, SymbolKind,
};
use crate::store::QueryResult;

use super::{render_diff_json, render_diff_terminal, render_query_json, render_query_terminal};

fn sample_report() -> DiffReport {
    DiffReport {
        range: "main..HEAD".to_string(),
        code_files_touched: 3,
        symbols_touched: 8,
        signature_changes: vec![SignatureChange {
            kind: SymbolKind::Function,
            qualified_name: "auth::verify_token".to_string(),
            path: "src/auth.rs".to_string(),
            line: 42,
            old_signature: "pub fn verify_token(token: &str) -> Result<Claims>".to_string(),
            new_signature: "pub fn verify_token(token: &str, strict: bool) -> Result<Claims>"
                .to_string(),
        }],
        logic_changes: vec![SymbolChange {
            kind: SymbolKind::Function,
            qualified_name: "billing::charge_card".to_string(),
            path: "src/billing.rs".to_string(),
            line: 88,
            change: ChangeKind::LogicChanged,
        }],
        added_removed: vec![
            SymbolChange {
                kind: SymbolKind::Function,
                qualified_name: "billing::retry_with_backoff".to_string(),
                path: "src/billing.rs".to_string(),
                line: 134,
                change: ChangeKind::Added,
            },
            SymbolChange {
                kind: SymbolKind::Function,
                qualified_name: "auth::legacy_verify".to_string(),
                path: "src/auth.rs".to_string(),
                line: 201,
                change: ChangeKind::Removed,
            },
        ],
        imports: vec![
            ImportChange {
                path: "src/billing.rs".to_string(),
                line: 4,
                import_path: "crate::retry::Backoff".to_string(),
                added: true,
            },
            ImportChange {
                path: "src/auth.rs".to_string(),
                line: 2,
                import_path: "crate::auth::legacy::LegacyClaims".to_string(),
                added: false,
            },
        ],
        noise: vec![
            NoiseItem {
                kind: SymbolKind::Function,
                qualified_name: "helper".to_string(),
                old_name: None,
                old_path: Some("src/old.rs".to_string()),
                new_path: "src/new.rs".to_string(),
                line: 10,
                change: ChangeKind::Moved,
            },
            NoiseItem {
                kind: SymbolKind::Function,
                qualified_name: "format_amount".to_string(),
                old_name: Some("fmt_amt".to_string()),
                old_path: Some("src/billing.rs".to_string()),
                new_path: "src/billing.rs".to_string(),
                line: 25,
                change: ChangeKind::Renamed,
            },
            NoiseItem {
                kind: SymbolKind::Function,
                qualified_name: "tidy".to_string(),
                old_name: None,
                old_path: None,
                new_path: "src/auth.rs".to_string(),
                line: 50,
                change: ChangeKind::Cosmetic,
            },
        ],
        unsupported_files: 5,
    }
}

#[test]
fn renders_attention_tiered_terminal_output_with_collapsed_noise() {
    let report = sample_report();
    let rendered = render_diff_terminal(&report, false);

    let expected = "\
waymark diff main..HEAD (3 code files, 8 symbols touched)

SIGNATURE CHANGES (1)
  fn auth::verify_token  src/auth.rs:42
    - pub fn verify_token(token: &str) -> Result<Claims>
    + pub fn verify_token(token: &str, strict: bool) -> Result<Claims>

LOGIC CHANGES (1)
  fn billing::charge_card  src/billing.rs:88

ADDED / REMOVED (2)
  + fn billing::retry_with_backoff  src/billing.rs:134
  - fn auth::legacy_verify  src/auth.rs:201

IMPORTS (2)
  + crate::retry::Backoff  src/billing.rs:4
  - crate::auth::legacy::LegacyClaims  src/auth.rs:2

COLLAPSED NOISE (3 symbols — pass --show-noise to expand)
  2 moved/renamed · 1 cosmetic/formatting
  + 5 non-code / unsupported files";

    assert_eq!(rendered, expected);
}

#[test]
fn renders_expanded_noise_when_show_noise_is_true() {
    let report = sample_report();
    let rendered = render_diff_terminal(&report, true);

    assert!(rendered.contains("COLLAPSED NOISE (3 symbols)\n"));
    assert!(rendered.contains("  [moved] fn helper  src/old.rs -> src/new.rs:10"));
    assert!(rendered.contains("  [renamed] fn fmt_amt -> format_amount  src/billing.rs:25"));
    assert!(rendered.contains("  [cosmetic] fn tidy  src/auth.rs:50"));
    assert!(rendered.contains("  + 5 non-code / unsupported files"));
}

#[test]
fn renders_no_changes_when_report_is_empty() {
    let report = DiffReport {
        range: "HEAD~1..HEAD".to_string(),
        code_files_touched: 0,
        symbols_touched: 0,
        signature_changes: Vec::new(),
        logic_changes: Vec::new(),
        added_removed: Vec::new(),
        imports: Vec::new(),
        noise: Vec::new(),
        unsupported_files: 0,
    };

    let rendered = render_diff_terminal(&report, false);
    assert_eq!(
        rendered,
        "waymark diff HEAD~1..HEAD (0 code files, 0 symbols touched)\n\nNo changes."
    );
}

#[test]
fn renders_only_unsupported_files_when_no_code_symbols_changed() {
    let report = DiffReport {
        range: "HEAD~1..HEAD".to_string(),
        code_files_touched: 0,
        symbols_touched: 0,
        signature_changes: Vec::new(),
        logic_changes: Vec::new(),
        added_removed: Vec::new(),
        imports: Vec::new(),
        noise: Vec::new(),
        unsupported_files: 2,
    };

    let rendered = render_diff_terminal(&report, false);
    assert_eq!(
        rendered,
        "waymark diff HEAD~1..HEAD (0 code files, 0 symbols touched)\n\nCOLLAPSED NOISE (0 symbols)\n  + 2 non-code / unsupported files"
    );
}

#[test]
fn diff_json_round_trips() {
    let report = sample_report();
    let json = render_diff_json(&report).expect("diff json should serialize");
    let decoded: DiffReport = serde_json::from_str(&json).expect("diff json should deserialize");
    assert_eq!(decoded, report);
}

#[test]
fn renders_query_terminal_empty_and_table() {
    let empty = QueryResult {
        columns: vec!["name".to_string()],
        rows: Vec::new(),
    };
    assert_eq!(render_query_terminal(&empty), "(0 rows)");

    let populated = QueryResult {
        columns: vec!["name".to_string(), "kind".to_string()],
        rows: vec![
            vec!["verify_token".to_string(), "fn".to_string()],
            vec!["Settings".to_string(), "struct".to_string()],
        ],
    };
    let expected = "\
name         | kind
-------------+-------
verify_token | fn
Settings     | struct";
    assert_eq!(render_query_terminal(&populated), expected);
}

#[test]
fn query_json_round_trips() {
    let result = QueryResult {
        columns: vec!["name".to_string(), "line".to_string()],
        rows: vec![vec!["verify_token".to_string(), "42".to_string()]],
    };
    let json = render_query_json(&result).expect("query json should serialize");
    let decoded: QueryResult = serde_json::from_str(&json).expect("query json should deserialize");
    assert_eq!(decoded, result);
}
