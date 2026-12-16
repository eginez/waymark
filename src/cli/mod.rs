//! CLI parsing and command helpers.

mod partition;
mod run;

use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::error::{Result, WaymarkError};

pub use run::{dispatch, report_exit, run};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, PartialEq, Eq, Parser)]
#[command(
    name = "waymark",
    about = "Deterministic semantic diff and code lineage for Git"
)]
pub struct Cli {
    /// Run as if waymark was started in `<PATH>` instead of the current working directory.
    #[arg(short = 'C', value_name = "PATH", global = true)]
    pub repo: Option<PathBuf>,
    /// Control colored terminal output (`auto`, `always`, `never`).
    #[arg(long, value_enum, default_value_t = ColorMode::Auto, global = true)]
    pub color: ColorMode,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Initialize the local waymark graph database in `.git/waymark/graph.rl`.
    Init,
    /// Show a deterministic, symbol-level semantic diff for a Git revision range.
    Diff(DiffArgs),
    /// Run a Cypher query against the local waymark graph database.
    Query(QueryArgs),
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct DiffArgs {
    /// Git revision range (`base..head`) or single revision (`<rev>`). Defaults to `HEAD~1..HEAD`.
    pub range: Option<String>,
    /// Emit deterministic, machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
    /// List collapsed moved, renamed, and cosmetic symbols and generated files in terminal output.
    #[arg(long)]
    pub show_noise: bool,
    /// Show only exported Go or public Rust symbols in newly added files.
    #[arg(long)]
    pub exports_only: bool,
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct QueryArgs {
    /// Cypher query to execute against the graph database.
    pub cypher: String,
    /// Emit deterministic, machine-readable JSON output.
    #[arg(long)]
    pub json: bool,
}

/// Returns the expected path to the local waymark Relate database inside `git_dir`.
#[must_use]
pub fn graph_db_path(git_dir: &Path) -> PathBuf {
    git_dir.join("waymark").join("graph.rl")
}

/// Verifies that the local waymark graph database exists under `git_dir`.
///
/// # Errors
///
/// Returns [`WaymarkError::NotInitialized`] if `<git_dir>/waymark/graph.rl` does not exist.
pub fn ensure_initialized(git_dir: &Path) -> Result<PathBuf> {
    let path = graph_db_path(git_dir);
    if path.exists() {
        Ok(path)
    } else {
        Err(WaymarkError::NotInitialized(path))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use clap::Parser;
    use tempfile::tempdir;

    use super::{Cli, ColorMode, Command, DiffArgs, QueryArgs, ensure_initialized, graph_db_path};
    use crate::error::WaymarkError;

    #[test]
    fn parses_init_subcommand() {
        let cli = Cli::try_parse_from(["waymark", "init"]).expect("init should parse");
        assert_eq!(cli.repo, None);
        assert_eq!(cli.command, Command::Init);
    }

    #[test]
    fn parses_repo_flag_before_and_after_subcommand() {
        let before = Cli::try_parse_from(["waymark", "-C", "/tmp/repo", "diff", "HEAD~1..HEAD"])
            .expect("-C before subcommand should parse");
        assert_eq!(before.repo, Some(PathBuf::from("/tmp/repo")));
        assert_eq!(before.color, ColorMode::Auto);

        let after = Cli::try_parse_from([
            "waymark",
            "diff",
            "-C",
            "/tmp/repo",
            "--color",
            "always",
            "HEAD~1..HEAD",
        ])
        .expect("-C and --color after subcommand should parse");
        assert_eq!(after.repo, Some(PathBuf::from("/tmp/repo")));
        assert_eq!(after.color, ColorMode::Always);
    }

    #[test]
    fn parses_diff_defaults() {
        let cli = Cli::try_parse_from(["waymark", "diff"]).expect("diff should parse");
        assert_eq!(
            cli.command,
            Command::Diff(DiffArgs {
                range: None,
                json: false,
                show_noise: false,
                exports_only: false,
            })
        );
    }

    #[test]
    fn parses_diff_with_range_and_flags() {
        let cli = Cli::try_parse_from([
            "waymark",
            "diff",
            "main..HEAD",
            "--json",
            "--show-noise",
            "--exports-only",
        ])
        .expect("diff with range and flags should parse");
        assert_eq!(
            cli.command,
            Command::Diff(DiffArgs {
                range: Some("main..HEAD".to_string()),
                json: true,
                show_noise: true,
                exports_only: true,
            })
        );
    }

    #[test]
    fn parses_diff_with_single_revision() {
        let cli = Cli::try_parse_from(["waymark", "diff", "HEAD~2"])
            .expect("diff with single rev should parse");
        assert_eq!(
            cli.command,
            Command::Diff(DiffArgs {
                range: Some("HEAD~2".to_string()),
                json: false,
                show_noise: false,
                exports_only: false,
            })
        );
    }

    #[test]
    fn parses_query_subcommand() {
        let cli = Cli::try_parse_from(["waymark", "query", "MATCH (n) RETURN n", "--json"])
            .expect("query should parse");
        assert_eq!(
            cli.command,
            Command::Query(QueryArgs {
                cypher: "MATCH (n) RETURN n".to_string(),
                json: true,
            })
        );
    }

    #[test]
    fn ensure_initialized_errors_when_missing() {
        let dir = tempdir().expect("tempdir should be created");
        let expected = graph_db_path(dir.path());
        let err = ensure_initialized(dir.path()).expect_err("uninitialized repo should fail");
        match err {
            WaymarkError::NotInitialized(path) => assert_eq!(path, expected),
            other => panic!("expected NotInitialized, got {other:?}"),
        }
    }

    #[test]
    fn ensure_initialized_succeeds_when_present() {
        let dir = tempdir().expect("tempdir should be created");
        let expected = graph_db_path(dir.path());
        let parent = expected.parent().expect("graph db path should have parent");
        fs::create_dir_all(parent).expect("waymark dir should be created");
        fs::write(&expected, b"").expect("graph db file should be created");

        let resolved = ensure_initialized(dir.path()).expect("initialized repo should succeed");
        assert_eq!(resolved, expected);
    }

    #[test]
    fn dispatch_and_report_exit_handle_errors_outside_git_repo() {
        let dir = tempdir().expect("tempdir");
        let cli = Cli {
            repo: Some(dir.path().to_path_buf()),
            color: ColorMode::Never,
            command: Command::Init,
        };
        assert_eq!(
            super::run::report_exit(super::run::dispatch(&cli)),
            std::process::ExitCode::FAILURE
        );
        assert_eq!(
            super::run::report_exit(Ok(String::new())),
            std::process::ExitCode::SUCCESS
        );
    }
}
