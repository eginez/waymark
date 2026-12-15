use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::domain::{ChangedFile, RevisionRange};
use crate::error::{Result, WaymarkError};
use crate::git::GitStore;
use crate::git::parse::{parse_cat_file_batch, parse_diff_raw_z};
use crate::git::range::{RangeSpec, split_range_spec};

/// `GitStore` implementation backed by the `git` CLI.
#[derive(Debug, Clone)]
pub struct CliGitStore {
    repo_root: PathBuf,
}

impl CliGitStore {
    #[must_use]
    pub fn new(repo_root: PathBuf) -> Self {
        Self { repo_root }
    }

    pub fn discover() -> Result<Self> {
        let cwd = std::env::current_dir()?;
        Self::discover_from(&cwd)
    }

    pub fn discover_from(dir: &Path) -> Result<Self> {
        let root = run_git_trimmed_in(dir, &["rev-parse", "--show-toplevel"])?;
        Ok(Self {
            repo_root: PathBuf::from(root),
        })
    }

    #[must_use]
    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    fn run_git(&self, args: &[&str]) -> Result<Vec<u8>> {
        run_git_in(&self.repo_root, args)
    }

    fn run_git_trimmed(&self, args: &[&str]) -> Result<String> {
        run_git_trimmed_in(&self.repo_root, args)
    }

    fn resolve_commit(&self, rev: &str) -> Result<String> {
        let target = format!("{rev}^{{commit}}");
        self.run_git_trimmed(&["rev-parse", "--verify", &target])
    }

    fn merge_base(&self, left: &str, right: &str) -> Result<String> {
        self.run_git_trimmed(&["merge-base", left, right])
    }
}

impl GitStore for CliGitStore {
    fn git_dir(&self) -> Result<PathBuf> {
        let dir = self.run_git_trimmed(&["rev-parse", "--absolute-git-dir"])?;
        Ok(PathBuf::from(dir))
    }

    fn resolve_range(&self, spec: Option<&str>) -> Result<RevisionRange> {
        let (base, head, display) = match split_range_spec(spec) {
            RangeSpec::Default => (
                self.resolve_commit("HEAD~1")?,
                self.resolve_commit("HEAD")?,
                "HEAD~1..HEAD",
            ),
            RangeSpec::TwoDot {
                base,
                head,
                display,
            } => (
                self.resolve_commit(base)?,
                self.resolve_commit(head)?,
                display,
            ),
            RangeSpec::ThreeDot {
                left,
                right,
                display,
            } => (
                self.merge_base(left, right)?,
                self.resolve_commit(right)?,
                display,
            ),
            RangeSpec::Single { rev } => (
                self.resolve_commit(&format!("{rev}^"))?,
                self.resolve_commit(rev)?,
                rev,
            ),
        };
        Ok(RevisionRange {
            base,
            head,
            display: display.to_string(),
        })
    }

    fn changed_files(&self, range: &RevisionRange) -> Result<Vec<ChangedFile>> {
        let output = self.run_git(&[
            "diff",
            "--raw",
            "-z",
            "--no-abbrev",
            "--find-renames",
            &range.base,
            &range.head,
        ])?;
        parse_diff_raw_z(&output)
    }

    fn read_blobs(&self, shas: &[String]) -> Result<HashMap<String, Vec<u8>>> {
        let unique = dedup_shas(shas);
        if unique.is_empty() {
            return Ok(HashMap::new());
        }

        let output = run_cat_file_batch(&self.repo_root, &unique)?;
        parse_cat_file_batch(&output)
    }
}

fn run_git_in(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git").args(args).current_dir(dir).output()?;
    extract_stdout(output)
}

fn run_git_trimmed_in(dir: &Path, args: &[&str]) -> Result<String> {
    let bytes = run_git_in(dir, args)?;
    let text = String::from_utf8(bytes)
        .map_err(|e| WaymarkError::Git(format!("non-UTF-8 git output: {e}")))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

fn run_cat_file_batch(dir: &Path, shas: &[&str]) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .args(["cat-file", "--batch"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| WaymarkError::Git("failed to open git cat-file stdin".to_string()))?;

    std::thread::scope(|scope| {
        let writer = scope.spawn(move || -> std::io::Result<()> {
            for sha in shas {
                writeln!(stdin, "{sha}")?;
            }
            drop(stdin);
            Ok(())
        });
        let output = child.wait_with_output()?;
        let write_err = writer
            .join()
            .map_err(|_| WaymarkError::Git("cat-file stdin writer thread panicked".to_string()))?;
        write_err?;
        extract_stdout(output)
    })
}

pub(crate) fn dedup_shas(shas: &[String]) -> Vec<&str> {
    let mut seen = HashSet::with_capacity(shas.len());
    shas.iter()
        .map(String::as_str)
        .filter(|sha| seen.insert(*sha))
        .collect()
}

fn extract_stdout(output: Output) -> Result<Vec<u8>> {
    if output.status.success() {
        return Ok(output.stdout);
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let trimmed = stderr.trim();
    if trimmed
        .to_ascii_lowercase()
        .contains("not a git repository")
    {
        return Err(WaymarkError::NotAGitRepo);
    }

    Err(WaymarkError::Git(trimmed.to_string()))
}
