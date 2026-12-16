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
            lines_added: 2,
            lines_removed: 1,
            old_signature: "pub fn verify_token(token: &str) -> Result<Claims>".to_string(),
            new_signature: "pub fn verify_token(token: &str, strict: bool) -> Result<Claims>"
                .to_string(),
        }],
        logic_changes: vec![SymbolChange {
            kind: SymbolKind::Function,
            qualified_name: "billing::charge_card".to_string(),
            path: "src/billing.rs".to_string(),
            line: 88,
            lines_added: 4,
            lines_removed: 2,
            change: ChangeKind::LogicChanged,
        }],
        added_removed: vec![
            SymbolChange {
                kind: SymbolKind::Function,
                qualified_name: "billing::retry_with_backoff".to_string(),
                path: "src/billing.rs".to_string(),
                line: 134,
                lines_added: 12,
                lines_removed: 0,
                change: ChangeKind::Added,
            },
            SymbolChange {
                kind: SymbolKind::Function,
                qualified_name: "auth::legacy_verify".to_string(),
                path: "src/auth.rs".to_string(),
                line: 201,
                lines_added: 0,
                lines_removed: 9,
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
        generated_files: Vec::new(),
        added_files: Default::default(),
    }
}

#[test]
fn renders_attention_tiered_terminal_output_with_collapsed_noise() {
    let report = sample_report();
    let rendered = render_diff_terminal(&report, false, false);

    let expected = "\
waymark diff main..HEAD (3 code files, 8 symbols touched)

────────────────────────────────────────────────────────────
src/auth.rs
  signatures:
    fn auth::verify_token
      - pub fn verify_token(token: &str) -> Result<Claims>
      + pub fn verify_token(token: &str, strict: bool) -> Result<Claims>
  added / removed:
    - fn auth::legacy_verify  -9
  imports:
    - crate::auth::legacy::LegacyClaims

────────────────────────────────────────────────────────────
src/billing.rs
  logic:
    fn billing::charge_card  +4 -2
  added / removed:
    + fn billing::retry_with_backoff  +12
  imports:
    + crate::retry::Backoff

COLLAPSED NOISE (3 symbols — pass --show-noise to expand)
  2 moved/renamed · 1 cosmetic/formatting
  + 5 non-code / unsupported files";

    assert_eq!(rendered, expected);
}

#[test]
fn renders_expanded_noise_when_show_noise_is_true() {
    let report = sample_report();
    let rendered = render_diff_terminal(&report, true, false);

    assert!(rendered.contains("COLLAPSED NOISE (3 symbols)\n"));
    assert!(rendered.contains("  [moved] fn helper  src/old.rs -> src/new.rs:10"));
    assert!(rendered.contains("  [renamed] fn fmt_amt -> format_amount  src/billing.rs:25"));
    assert!(rendered.contains("  [cosmetic] fn tidy  src/auth.rs:50"));
    assert!(rendered.contains("  + 5 non-code / unsupported files"));
}

fn empty_report(unsupported_files: usize) -> DiffReport {
    DiffReport {
        range: "HEAD~1..HEAD".to_string(),
        code_files_touched: 0,
        symbols_touched: 0,
        signature_changes: Vec::new(),
        logic_changes: Vec::new(),
        added_removed: Vec::new(),
        imports: Vec::new(),
        noise: Vec::new(),
        unsupported_files,
        generated_files: Vec::new(),
        added_files: Default::default(),
    }
}

#[test]
fn renders_no_changes_when_report_is_empty() {
    let rendered = render_diff_terminal(&empty_report(0), false, false);
    assert_eq!(
        rendered,
        "waymark diff HEAD~1..HEAD (0 code files, 0 symbols touched)\n\nNo changes."
    );
}

#[test]
fn renders_only_unsupported_files_when_no_code_symbols_changed() {
    let rendered = render_diff_terminal(&empty_report(2), false, false);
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

#[test]
fn renders_colored_inline_signature_diff_highlighting_only_changed_span() {
    let mut report = sample_report();
    report.signature_changes.push(SignatureChange {
        kind: SymbolKind::Const,
        qualified_name: "KEY_ELEMENTS".to_string(),
        path: "src/keys.rs".to_string(),
        line: 4,
        lines_added: 1,
        lines_removed: 4,
        old_signature: "pub(super) const KEY_ELEMENTS: [(State, &str); 86]".to_string(),
        new_signature: "pub(super) const KEY_ELEMENTS: [(State, &str); 83]".to_string(),
    });

    let rendered = render_diff_terminal(&report, false, true);
    assert!(rendered.contains("\x1b[1;36msignatures:\x1b[0m"));
    assert!(rendered.contains("\x1b[1;36mlogic:\x1b[0m"));
    assert!(rendered.contains("\x1b[1;36mimports:\x1b[0m"));
    assert!(rendered.contains("\x1b[1;31;48;5;52m86\x1b[0m"));
    assert!(rendered.contains("\x1b[1;32;48;5;22m83\x1b[0m"));
    assert!(rendered.contains("\x1b[1;32;48;5;22m, strict: bool\x1b[0m"));
}
