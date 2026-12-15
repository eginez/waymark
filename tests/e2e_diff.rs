use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use waymark::cli::{Cli, ColorMode, Command as CliCommand, DiffArgs, QueryArgs, run};
use waymark::domain::DiffReport;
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
