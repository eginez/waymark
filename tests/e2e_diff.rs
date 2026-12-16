use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use waymark::cli::{Cli, ColorMode, Command as CliCommand, DiffArgs, QueryArgs, run};
use waymark::domain::{ChangeKind, DiffReport, SymbolKind};
use waymark::error::WaymarkError;
use waymark::git::CliGitStore;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Waymark Test")
        .env("GIT_AUTHOR_EMAIL", "test@waymark.dev")
        .env("GIT_COMMITTER_NAME", "Waymark Test")
        .env("GIT_COMMITTER_EMAIL", "test@waymark.dev")
        .status()
        .expect("git command should run");
    assert!(status.success(), "git {args:?} failed");
}

fn write_initial_commit(root: &Path) {
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("src/auth.rs"),
        r#"use std::collections::HashMap;
use std::fmt::Display;

pub fn verify_token(token: &str) -> bool {
    !token.is_empty()
}

pub fn helper_moved(x: i32) -> i32 {
    x + 1
}

pub fn unchanged_cosmetic(a: i32) -> i32 {
    a * 2
}
"#,
    )
    .expect("write auth.rs");
    fs::write(
        root.join("src/billing.rs"),
        "pub fn charge(amount: u64) -> u64 {\n    amount\n}\n",
    )
    .expect("write billing.rs");
    fs::write(root.join("README.md"), "# Initial\n").expect("write README.md");
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "initial"]);
}

fn write_second_commit(root: &Path) {
    fs::write(
        root.join("src/auth.rs"),
        r#"use std::fmt::Display;
use std::collections::HashMap;
use std::path::PathBuf;

pub fn verify_token(token: &str, strict: bool) -> bool {
    !token.is_empty() && strict
}

// Re-formatted with a comment only
pub fn unchanged_cosmetic(
    a: i32,
) -> i32 {
    a * 2
}
"#,
    )
    .expect("update auth.rs");
    fs::write(
        root.join("src/billing.rs"),
        r#"pub fn charge(amount: u64) -> u64 {
    amount.saturating_add(1)
}

pub fn helper_moved(x: i32) -> i32 {
    x + 1
}
"#,
    )
    .expect("update billing.rs");
    fs::write(root.join("README.md"), "# Updated\n").expect("update README.md");
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "semantic changes"]);
}

fn setup_repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir should be created");
    git(dir.path(), &["init", "-b", "main"]);
    git(dir.path(), &["config", "commit.gpgsign", "false"]);
    write_initial_commit(dir.path());
    write_second_commit(dir.path());
    dir
}

fn assert_terminal_diff(term_out: &str) {
    assert!(term_out.contains("src/auth.rs"));
    assert!(term_out.contains("signatures:"));
    assert!(term_out.contains("fn verify_token"));
    assert!(term_out.contains("src/billing.rs"));
    assert!(term_out.contains("logic:"));
    assert!(term_out.contains("fn charge"));
    assert!(term_out.contains("imports:"));
    assert!(term_out.contains("+ std::path::PathBuf"));
    assert!(term_out.contains("COLLAPSED NOISE"));
    assert!(term_out.contains("+ 1 non-code / unsupported file"));
}

fn assert_json_report(json_out: &str) {
    let report: DiffReport = serde_json::from_str(json_out).expect("valid DiffReport JSON");
    assert_eq!(report.code_files_touched, 2);
    assert_eq!(report.unsupported_files, 1);
    assert_eq!(report.signature_changes.len(), 1);
    assert_eq!(report.logic_changes.len(), 1);
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.moved_renamed_count(), 1);
    assert!(report.cosmetic_count() >= 1);
}

fn make_cli(command: CliCommand) -> Cli {
    Cli {
        repo: None,
        color: ColorMode::Never,
        command,
    }
}

#[test]
fn diff_works_ephemerally_before_init_and_persists_after_init() {
    let dir = setup_repo();
    let git_store = CliGitStore::new(dir.path().to_path_buf());

    let default_diff = DiffArgs {
        range: None,
        json: false,
        show_noise: false,
        exports_only: false,
    };
    let diff_cli = make_cli(CliCommand::Diff(DiffArgs {
        range: default_diff.range.clone(),
        ..default_diff
    }));

    let ephemeral_out = run(&diff_cli, &git_store).expect("ephemeral diff should succeed");
    assert_terminal_diff(&ephemeral_out);
    assert!(!dir.path().join(".git/waymark/graph.rl").exists());

    let query_cli = make_cli(CliCommand::Query(QueryArgs {
        cypher: "MATCH (b:Blob) RETURN count(b) AS blobs".to_string(),
        json: false,
    }));
    let err = run(&query_cli, &git_store).expect_err("query before init should fail");
    assert!(matches!(err, WaymarkError::NotInitialized(_)));

    let init_cli = make_cli(CliCommand::Init);
    assert!(
        run(&init_cli, &git_store)
            .expect("init")
            .contains("Initialized waymark graph")
    );

    let term_out = run(&diff_cli, &git_store).expect("persisted diff should succeed");
    assert_terminal_diff(&term_out);

    let json_cli = make_cli(CliCommand::Diff(DiffArgs {
        range: Some("HEAD~1..HEAD".to_string()),
        json: true,
        ..default_diff
    }));
    let json_out = run(&json_cli, &git_store).expect("json diff should succeed");
    assert_json_report(&json_out);

    let query_out = run(&query_cli, &git_store).expect("query should succeed");
    assert!(query_out.contains("blobs") && query_out.contains('4'));
}

fn commit_files(root: &Path, files: &[(&str, &str)], message: &str) {
    for (path, source) in files {
        fs::write(root.join(path), source).expect("write fixture");
    }
    git(root, &["add", "."]);
    git(root, &["commit", "--no-gpg-sign", "-m", message]);
}

fn repo_with_files(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    git(dir.path(), &["init", "-b", "main"]);
    commit_files(dir.path(), files, "base");
    dir
}

fn diff(root: &Path, flags: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_waymark"))
        .arg("-C")
        .arg(root)
        .args(["--color", "never", "diff"])
        .args(flags)
        .output()
        .expect("run waymark");
    assert!(output.status.success(), "{:?}", output);
    String::from_utf8(output.stdout).expect("UTF-8 output")
}

fn diff_json(root: &Path, flags: &[&str]) -> DiffReport {
    let mut args = vec!["--json"];
    args.extend_from_slice(flags);
    serde_json::from_str(&diff(root, &args)).expect("diff JSON")
}

#[test]
fn classifies_go_declarations_and_normalizes_import_reorder() {
    let repo = repo_with_files(&[
        (
            "sample.go",
            r#"package p
import "fmt"
import "math"
type Record struct { Count int }
type Reader interface { Read() int }
func Signature() int { return 1 }
func (r *Record) Logic() int { return r.Count + 1 }
func Cosmetic() int { return 3 }
func OldName() int { return 4 }
func Moved() int { return 5 }
"#,
        ),
        ("target.go", "package p\n"),
    ]);
    commit_files(
        repo.path(),
        &[
            (
                "sample.go",
                r#"package p
import "math"
import "fmt"
type Record struct { Count int64 }
type Reader interface { Read() string }
func Signature(v int) int { return v }
func (r *Record) Logic() int { return int(r.Count) + 2 }
func Cosmetic() int {
    return 3 // unchanged
}
func NewName() int { return 4 }
"#,
            ),
            ("target.go", "package p\nfunc Moved() int { return 5 }\n"),
        ],
        "go semantic changes",
    );

    assert_go_changes(&diff_json(repo.path(), &[]));
}

fn assert_go_changes(report: &DiffReport) {
    let signatures: Vec<_> = report
        .signature_changes
        .iter()
        .map(|item| (item.kind, item.qualified_name.as_str()))
        .collect();
    assert_eq!(
        signatures,
        [
            (SymbolKind::Struct, "Record"),
            (SymbolKind::Trait, "Reader"),
            (SymbolKind::Function, "Signature"),
        ]
    );
    assert_eq!(report.logic_changes.len(), 1);
    assert_eq!(report.logic_changes[0].qualified_name, "Record::Logic");
    assert!(report.imports.is_empty());
    assert!(report.added_removed.is_empty());
    let noise: Vec<_> = report
        .noise
        .iter()
        .map(|item| (item.qualified_name.as_str(), item.change))
        .collect();
    assert_eq!(
        noise,
        [
            ("\"math\"", ChangeKind::Cosmetic),
            ("\"fmt\"", ChangeKind::Cosmetic),
            ("Cosmetic", ChangeKind::Cosmetic),
            ("NewName", ChangeKind::Renamed),
            ("Moved", ChangeKind::Moved),
        ]
    );
}

#[test]
fn generated_only_diff_reports_count_and_expands_paths() {
    let repo = repo_with_files(&[(
        "provenance.go",
        "// Code generated by test. DO NOT EDIT.\npackage p\nfunc Old() {}\n",
    )]);
    let files = [
        ("api.pb.go", "package p\nfunc Proto() {}\n"),
        ("api.pb.gw.go", "package p\nfunc Gateway() {}\n"),
        ("code.gen.go", "package p\nfunc Generated() {}\n"),
        ("NOTICE.third-party", "license text\n"),
        ("generated.txt", "// Code generated by test. DO NOT EDIT.\n"),
        ("provenance.go", "package p\nfunc New() {}\n"),
    ];
    commit_files(repo.path(), &files, "generated changes");

    let collapsed = diff(repo.path(), &[]);
    assert!(collapsed.contains("COLLAPSED NOISE (0 symbols · 6 generated"));
    assert!(!collapsed.contains("No changes."));
    let expanded = diff(repo.path(), &["--show-noise"]);
    for (path, _) in files {
        assert!(!collapsed.contains(path), "{collapsed}");
        assert!(
            expanded.contains(&format!("[generated] {path}")),
            "{expanded}"
        );
    }
    let report = diff_json(repo.path(), &[]);
    assert_eq!(report.generated_files.len(), 6);
    assert_eq!(report.symbols_touched, 0);
    assert_eq!(report.unsupported_files, 0);
}

#[test]
fn modified_files_rank_before_new_files_and_exports_only_keeps_public_symbols() {
    let repo = repo_with_files(&[
        ("z_existing.go", "package p\nfunc stay() {}\n"),
        ("existing.rs", "fn helper() -> i32 { 1 }\n"),
    ]);
    commit_files(
        repo.path(),
        &[
            (
                "z_existing.go",
                "package p\nimport _ \"embed\"\nfunc stay() {}\n",
            ),
            ("existing.rs", "fn helper() -> i32 { 2 }\n"),
            (
                "a_new.go",
                "package p\nimport \"fmt\"\ntype object struct{}\nfunc (object) Exported() {}\nfunc (object) hidden() {}\nfunc Écrire() {}\n",
            ),
            (
                "new.rs",
                "pub fn public() {}\npub (crate) fn restricted() {}\nfn private() {}\n",
            ),
        ],
        "greenfield changes",
    );

    let default = diff(repo.path(), &[]);
    assert!(default.find("z_existing.go").unwrap() < default.find("a_new.go").unwrap());
    for name in ["object::hidden", "restricted", "private"] {
        assert!(default.contains(name), "{default}");
    }
    let report = diff_json(repo.path(), &["--exports-only"]);
    let additions: Vec<_> = report
        .added_removed
        .iter()
        .map(|item| item.qualified_name.as_str())
        .collect();
    assert_eq!(additions, ["object::Exported", "Écrire", "public"]);
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.imports[0].path, "z_existing.go");
    assert_eq!(report.logic_changes.len(), 1);
    assert_eq!(report.logic_changes[0].qualified_name, "helper");
}
