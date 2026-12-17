use std::path::Path;
use std::process::Command;

pub fn git(dir: &Path, args: &[&str]) {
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
