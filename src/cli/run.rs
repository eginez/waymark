//! Orchestration for `init`, `diff`, and `query` commands.

use std::collections::{HashMap, HashSet};
use std::io::IsTerminal;
use std::process::ExitCode;

use crate::cli::partition::{BlobRef, partition_changed_files, triage_blob_shas};
use crate::cli::{Cli, ColorMode, Command, DiffArgs, QueryArgs, ensure_initialized, graph_db_path};
use crate::diff::{DiffInput, compute_diff};
use crate::domain::{BlobSymbols, Language, SymbolKind};
use crate::error::{Result, WaymarkError};
use crate::extract::extractor_for;
use crate::git::{CliGitStore, GitStore};
use crate::render::{
    render_diff_json, render_diff_terminal, render_query_json, render_query_terminal,
};
use crate::store::{GraphStore, MemoryStore, RelateStore};

pub fn dispatch(cli: &Cli) -> Result<String> {
    let git = match cli.repo.as_deref() {
        Some(path) => CliGitStore::discover_from(path)?,
        None => CliGitStore::discover()?,
    };
    run(cli, &git)
}

pub fn report_exit(result: Result<String>) -> ExitCode {
    match result {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Executes a parsed CLI command against the given [`GitStore`] and returns stdout text.
pub fn run(cli: &Cli, git: &dyn GitStore) -> Result<String> {
    match &cli.command {
        Command::Init => run_init(git),
        Command::Diff(args) => run_diff(git, args, resolve_color(cli.color)),
        Command::Query(args) => run_query(git, args),
    }
}

fn resolve_color(mode: ColorMode) -> bool {
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => {
            std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
        }
    }
}

fn run_init(git: &dyn GitStore) -> Result<String> {
    let git_dir = git.git_dir()?;
    let db_path = graph_db_path(&git_dir);
    let _store = RelateStore::init(&db_path)?;
    Ok(format!(
        "Initialized waymark graph at {}",
        db_path.display()
    ))
}

fn run_query(git: &dyn GitStore, args: &QueryArgs) -> Result<String> {
    let git_dir = git.git_dir()?;
    let db_path = ensure_initialized(&git_dir)?;
    let store = RelateStore::open(&db_path)?;
    let result = store.query_cypher(&args.cypher)?;
    if args.json {
        render_query_json(&result)
    } else {
        Ok(render_query_terminal(&result))
    }
}

fn open_diff_store(git: &dyn GitStore) -> Result<Box<dyn GraphStore>> {
    let git_dir = git.git_dir()?;
    let db_path = graph_db_path(&git_dir);
    if db_path.exists() {
        Ok(Box::new(RelateStore::open(&db_path)?))
    } else {
        Ok(Box::new(MemoryStore::new()))
    }
}

fn run_diff(git: &dyn GitStore, args: &DiffArgs, use_color: bool) -> Result<String> {
    let store = open_diff_store(git)?;

    let range = git.resolve_range(args.range.as_deref())?;
    let changed = git.changed_files(&range)?;
    let blob_contents = git.read_blobs(&triage_blob_shas(&changed))?;
    let partitioned = partition_changed_files(&changed, &blob_contents);

    ensure_blobs_indexed(
        store.as_ref(),
        &partitioned.base_refs,
        &partitioned.head_refs,
        &blob_contents,
    )?;
    let base_blobs = load_and_link(
        store.as_ref(),
        &range.base,
        &partitioned.base_refs,
        &blob_contents,
    )?;
    let head_blobs = load_and_link(
        store.as_ref(),
        &range.head,
        &partitioned.head_refs,
        &blob_contents,
    )?;

    let report = compute_diff(DiffInput {
        range: range.display,
        base_blobs,
        head_blobs,
        blob_contents,
        code_files_touched: partitioned.code_files_touched,
        unsupported_files: partitioned.unsupported_files,
        generated_files: partitioned.generated_files,
        added_files: partitioned.added_files,
        exports_only: args.exports_only,
    });

    if args.json {
        render_diff_json(&report)
    } else {
        Ok(render_diff_terminal(&report, args.show_noise, use_color))
    }
}

fn ensure_blobs_indexed(
    store: &dyn GraphStore,
    base_refs: &[BlobRef],
    head_refs: &[BlobRef],
    contents: &HashMap<String, Vec<u8>>,
) -> Result<()> {
    let mut seen = HashSet::new();

    for blob_ref in base_refs.iter().chain(head_refs.iter()) {
        if !seen.insert(blob_ref.blob_sha.as_str()) || store.has_blob(&blob_ref.blob_sha)? {
            continue;
        }
        let symbols = extract_blob(blob_ref, contents)?;
        store.save_blob_symbols(&symbols)?;
    }

    Ok(())
}

fn load_and_link(
    store: &dyn GraphStore,
    commit_sha: &str,
    refs: &[BlobRef],
    contents: &HashMap<String, Vec<u8>>,
) -> Result<Vec<BlobSymbols>> {
    let mut result = Vec::with_capacity(refs.len());
    for blob_ref in refs {
        store.link_commit_blob(commit_sha, &blob_ref.path, &blob_ref.blob_sha)?;
        let blob = store
            .load_blob_symbols(&blob_ref.blob_sha, &blob_ref.path)?
            .ok_or_else(|| {
                WaymarkError::Store(format!(
                    "indexed blob {} missing on reload",
                    blob_ref.blob_sha
                ))
            })?;
        result.push(if has_flat_block(&blob) {
            extract_blob(blob_ref, contents)?
        } else {
            blob
        });
    }
    Ok(result)
}

fn extract_blob(blob_ref: &BlobRef, contents: &HashMap<String, Vec<u8>>) -> Result<BlobSymbols> {
    let bytes = contents.get(&blob_ref.blob_sha).ok_or_else(|| {
        WaymarkError::Git(format!("missing blob content for {}", blob_ref.blob_sha))
    })?;
    extractor_for(blob_ref.language).extract(&blob_ref.blob_sha, &blob_ref.path, bytes)
}

fn has_flat_block(blob: &BlobSymbols) -> bool {
    blob.symbols.iter().any(|symbol| {
        let block_kind = matches!(
            (blob.language, symbol.kind),
            (_, SymbolKind::Struct | SymbolKind::Enum)
                | (Language::Go, SymbolKind::Trait | SymbolKind::TypeAlias)
        );
        let text = &symbol.signature_text;
        // Current braced signatures are multiline or end in canonical empty braces.
        block_kind && text.ends_with('}') && !text.contains('\n') && !text.ends_with(" {}")
    })
}
