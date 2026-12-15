use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use crate::domain::FileStatus;
use crate::error::WaymarkError;
use crate::git::{CliGitStore, GitStore};

fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git command failed to spawn");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf8 stdout")
        .trim()
        .to_string()
}

fn init_repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    run_git(dir.path(), &["init", "-b", "main"]);
    run_git(dir.path(), &["config", "user.name", "Waymark Test"]);
    run_git(dir.path(), &["config", "user.email", "test@example.com"]);
    run_git(dir.path(), &["config", "commit.gpgsign", "false"]);
    dir
}

fn write_and_commit(dir: &Path, files: &[(&str, &str)], message: &str) -> String {
    for (rel, content) in files {
        let full = dir.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&full, content).expect("write file");
    }
    run_git(dir, &["add", "-A"]);
    run_git(dir, &["commit", "-m", message]);
    run_git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn git_dir_returns_repo_git_dir_and_errors_outside_repo() {
    let repo = init_repo();
    let store = CliGitStore::new(repo.path().to_path_buf());
    let git_dir = store.git_dir().expect("git_dir inside repo");
    assert_eq!(git_dir.file_name().and_then(|n| n.to_str()), Some(".git"));
    assert!(git_dir.is_dir());

    let non_repo = TempDir::new().expect("non-repo tempdir");
    let bad_store = CliGitStore::new(non_repo.path().to_path_buf());
    let err = bad_store.git_dir().expect_err("should fail outside repo");
    assert!(matches!(err, WaymarkError::NotAGitRepo));
}

#[test]
fn resolve_range_supports_default_single_two_dot_and_three_dot() {
    let repo = init_repo();
    let c1 = write_and_commit(repo.path(), &[("a.rs", "fn a() {}\n")], "c1");
    let c2 = write_and_commit(repo.path(), &[("a.rs", "fn a() { 1; }\n")], "c2");

    run_git(repo.path(), &["checkout", "-b", "feature"]);
    let c3 = write_and_commit(repo.path(), &[("b.rs", "fn b() {}\n")], "c3");

    run_git(repo.path(), &["checkout", "main"]);
    let c4 = write_and_commit(repo.path(), &[("c.rs", "fn c() {}\n")], "c4");

    let store = CliGitStore::new(repo.path().to_path_buf());

    let default_range = store.resolve_range(None).expect("default range");
    assert_eq!(default_range.base, c2);
    assert_eq!(default_range.head, c4);
    assert_eq!(default_range.display, "HEAD~1..HEAD");

    let single = store.resolve_range(Some(&c2)).expect("single rev");
    assert_eq!(single.base, c1);
    assert_eq!(single.head, c2);
    assert_eq!(single.display, c2);

    let two_dot = store
        .resolve_range(Some(&format!("{c1}..{c4}")))
        .expect("two-dot");
    assert_eq!(two_dot.base, c1);
    assert_eq!(two_dot.head, c4);

    let three_dot = store
        .resolve_range(Some("main...feature"))
        .expect("three-dot");
    assert_eq!(three_dot.base, c2);
    assert_eq!(three_dot.head, c3);
    assert_eq!(three_dot.display, "main...feature");
}

#[test]
fn changed_files_and_read_blobs_cover_add_modify_delete_rename() {
    let repo = init_repo();
    let keep_body = "pub fn keep_me() -> i32 {\n    let x = 10;\n    let y = 20;\n    x + y\n}\n";
    let c1 = write_and_commit(
        repo.path(),
        &[
            ("src/mod.rs", "fn old() {}\n"),
            ("src/del.rs", "fn gone() {}\n"),
            ("src/orig.rs", keep_body),
        ],
        "initial",
    );

    fs::remove_file(repo.path().join("src/del.rs")).expect("remove del.rs");
    fs::rename(
        repo.path().join("src/orig.rs"),
        repo.path().join("src/renamed.rs"),
    )
    .expect("rename orig.rs");
    let c2 = write_and_commit(
        repo.path(),
        &[
            ("src/mod.rs", "fn updated() {}\n"),
            ("src/added.rs", "fn brand_new() {}\n"),
        ],
        "second",
    );

    let store = CliGitStore::new(repo.path().to_path_buf());
    let range = store
        .resolve_range(Some(&format!("{c1}..{c2}")))
        .expect("range");
    let files = store.changed_files(&range).expect("changed_files");

    assert_expected_changes(&files);
    verify_read_blobs(&store, &files, keep_body);
}

fn assert_expected_changes(files: &[crate::domain::ChangedFile]) {
    assert_eq!(files.len(), 4);
    assert!(files.iter().any(|f| {
        f.status == FileStatus::Added
            && f.old_path.is_none()
            && f.new_path.as_deref() == Some("src/added.rs")
            && f.old_blob_sha.is_none()
            && f.new_blob_sha.is_some()
    }));
    assert!(files.iter().any(|f| {
        f.status == FileStatus::Deleted
            && f.old_path.as_deref() == Some("src/del.rs")
            && f.new_path.is_none()
            && f.old_blob_sha.is_some()
            && f.new_blob_sha.is_none()
    }));
    assert!(files.iter().any(|f| {
        f.status == FileStatus::Modified
            && f.old_path.as_deref() == Some("src/mod.rs")
            && f.new_path.as_deref() == Some("src/mod.rs")
            && f.old_blob_sha.is_some()
            && f.new_blob_sha.is_some()
    }));
    assert!(files.iter().any(|f| {
        f.status == FileStatus::Renamed
            && f.old_path.as_deref() == Some("src/orig.rs")
            && f.new_path.as_deref() == Some("src/renamed.rs")
            && f.old_blob_sha.is_some()
            && f.new_blob_sha == f.old_blob_sha
    }));
}

fn verify_read_blobs(store: &CliGitStore, files: &[crate::domain::ChangedFile], keep_body: &str) {
    assert!(store.read_blobs(&[]).expect("empty read_blobs").is_empty());

    let mut shas: Vec<String> = files
        .iter()
        .flat_map(|f| [&f.old_blob_sha, &f.new_blob_sha])
        .flatten()
        .cloned()
        .collect();
    if let Some(first) = shas.first().cloned() {
        shas.push(first);
    }

    let blobs = store.read_blobs(&shas).expect("read_blobs");
    let added = files
        .iter()
        .find(|f| f.status == FileStatus::Added)
        .expect("added file");
    let added_sha = added.new_blob_sha.as_ref().expect("added sha");
    assert_eq!(blobs[added_sha], b"fn brand_new() {}\n");

    let renamed = files
        .iter()
        .find(|f| f.status == FileStatus::Renamed)
        .expect("renamed file");
    let renamed_sha = renamed.new_blob_sha.as_ref().expect("renamed sha");
    assert_eq!(blobs[renamed_sha], keep_body.as_bytes());
}

#[test]
fn discover_finds_current_workspace_repo() {
    let store = CliGitStore::discover().expect("workspace should be a git repo");
    assert!(store.repo_root().join(".git").exists());
}
