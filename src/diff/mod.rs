//! Pure semantic diff and noise-collapse engine.

mod imports;
mod lines;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::diff::imports::diff_imports;
pub(crate) use crate::diff::lines::common_line_edges;
use crate::diff::lines::{span_line_count, symbol_line_delta};
use crate::domain::{
    BlobSymbols, ChangeKind, DiffReport, ImportChange, Language, NoiseItem, SignatureChange,
    Symbol, SymbolChange, SymbolKind,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffInput {
    pub range: String,
    pub base_blobs: Vec<BlobSymbols>,
    pub head_blobs: Vec<BlobSymbols>,
    pub blob_contents: HashMap<String, Vec<u8>>,
    pub code_files_touched: usize,
    pub unsupported_files: usize,
    pub generated_files: Vec<String>,
    pub added_files: BTreeSet<String>,
    pub exports_only: bool,
}

#[derive(Clone, Copy)]
struct LocatedSymbol<'a> {
    path: &'a str,
    blob_sha: &'a str,
    language: Language,
    symbol: &'a Symbol,
}

type SymbolIndex<'a> = BTreeMap<(&'a str, &'a str), LocatedSymbol<'a>>;

impl DiffInput {
    fn show_added_symbol(&self, loc: LocatedSymbol<'_>) -> bool {
        !self.exports_only
            || !self.added_files.contains(loc.path)
            || loc.symbol.is_exported(loc.language)
    }
}

#[derive(Default)]
struct DiffBuckets {
    signature_changes: Vec<SignatureChange>,
    logic_changes: Vec<SymbolChange>,
    added_removed: Vec<SymbolChange>,
    imports: Vec<ImportChange>,
    noise: Vec<NoiseItem>,
}

impl DiffBuckets {
    fn into_report(self, input: DiffInput) -> DiffReport {
        let symbols_touched = self.signature_changes.len()
            + self.logic_changes.len()
            + self.added_removed.len()
            + self.imports.len()
            + self.noise.len();

        DiffReport {
            range: input.range,
            code_files_touched: input.code_files_touched,
            symbols_touched,
            signature_changes: self.signature_changes,
            logic_changes: self.logic_changes,
            added_removed: self.added_removed,
            imports: self.imports,
            noise: self.noise,
            unsupported_files: input.unsupported_files,
            generated_files: input.generated_files,
            added_files: input.added_files,
        }
    }
}

/// Computes a deterministic, symbol-level semantic diff between base and head blobs.
#[must_use]
pub fn compute_diff(input: DiffInput) -> DiffReport {
    let mut buckets = DiffBuckets::default();

    diff_imports(&input, &mut buckets);
    diff_non_imports(&input, &mut buckets);
    sort_buckets(&mut buckets, &input.added_files);

    buckets.into_report(input)
}

fn index_symbols(blobs: &[BlobSymbols], imports_only: bool) -> SymbolIndex<'_> {
    let mut map = BTreeMap::new();
    for blob in blobs {
        for sym in &blob.symbols {
            if sym.kind.is_import() == imports_only {
                let key = if imports_only {
                    sym.qualified_name.as_str()
                } else {
                    sym.symbol_id.as_str()
                };
                map.insert(
                    (blob.path.as_str(), key),
                    LocatedSymbol {
                        path: blob.path.as_str(),
                        blob_sha: blob.blob_sha.as_str(),
                        language: blob.language,
                        symbol: sym,
                    },
                );
            }
        }
    }
    map
}

fn diff_non_imports(input: &DiffInput, buckets: &mut DiffBuckets) {
    let base_map = index_symbols(&input.base_blobs, false);
    let head_map = index_symbols(&input.head_blobs, false);

    let mut added_candidates = Vec::new();
    let mut removed_candidates = Vec::new();

    for (&key, &head_loc) in &head_map {
        if let Some(&base_loc) = base_map.get(&key) {
            classify_matched(base_loc, head_loc, &input.blob_contents, buckets);
        } else {
            added_candidates.push(head_loc);
        }
    }

    for (&key, &base_loc) in &base_map {
        if !head_map.contains_key(&key) {
            removed_candidates.push(base_loc);
        }
    }

    match_unmatched(removed_candidates, added_candidates, input, buckets);
}

fn classify_matched(
    base: LocatedSymbol<'_>,
    head: LocatedSymbol<'_>,
    blob_contents: &HashMap<String, Vec<u8>>,
    buckets: &mut DiffBuckets,
) {
    let (lines_added, lines_removed) = symbol_line_delta(
        blob_contents.get(base.blob_sha).map(Vec::as_slice),
        base.symbol.span,
        blob_contents.get(head.blob_sha).map(Vec::as_slice),
        head.symbol.span,
    );

    if base.symbol.signature_hash != head.symbol.signature_hash {
        buckets.signature_changes.push(SignatureChange {
            kind: head.symbol.kind,
            qualified_name: head.symbol.qualified_name.clone(),
            path: head.path.to_string(),
            line: head.symbol.span.start_line,
            lines_added,
            lines_removed,
            old_signature: base.symbol.signature_text.clone(),
            new_signature: head.symbol.signature_text.clone(),
        });
    } else if base.symbol.body_hash != head.symbol.body_hash {
        buckets.logic_changes.push(SymbolChange {
            kind: head.symbol.kind,
            qualified_name: head.symbol.qualified_name.clone(),
            path: head.path.to_string(),
            line: head.symbol.span.start_line,
            lines_added,
            lines_removed,
            change: ChangeKind::LogicChanged,
        });
    } else if base.symbol.raw_hash != head.symbol.raw_hash {
        buckets.noise.push(cosmetic_noise(head.path, head.symbol));
    }
}

fn match_unmatched<'a>(
    removed_candidates: Vec<LocatedSymbol<'a>>,
    added_candidates: Vec<LocatedSymbol<'a>>,
    input: &DiffInput,
    buckets: &mut DiffBuckets,
) {
    let mut removed_by_body: BTreeMap<_, VecDeque<_>> = BTreeMap::new();
    for item in removed_candidates {
        removed_by_body
            .entry(body_key(item))
            .or_default()
            .push_back(item);
    }

    for added in added_candidates {
        let matched = removed_by_body
            .get_mut(&body_key(added))
            .and_then(VecDeque::pop_front);
        if !input.show_added_symbol(added) {
            continue;
        }
        match matched {
            Some(removed) => buckets.noise.push(build_move_or_rename(removed, added)),
            None => buckets
                .added_removed
                .push(symbol_change(added, ChangeKind::Added)),
        }
    }

    for queue in removed_by_body.into_values() {
        for removed in queue {
            buckets
                .added_removed
                .push(symbol_change(removed, ChangeKind::Removed));
        }
    }
}

fn body_key(loc: LocatedSymbol<'_>) -> (&'static str, SymbolKind, &str) {
    (
        loc.language.as_str(),
        loc.symbol.kind,
        &loc.symbol.body_hash,
    )
}

fn build_move_or_rename(old: LocatedSymbol<'_>, new: LocatedSymbol<'_>) -> NoiseItem {
    let name_changed = old.symbol.qualified_name != new.symbol.qualified_name;
    let path_changed = old.path != new.path;

    let (change, old_path, old_name) = if path_changed {
        let prev_name = name_changed.then(|| old.symbol.qualified_name.clone());
        (ChangeKind::Moved, Some(old.path.to_string()), prev_name)
    } else if name_changed {
        (
            ChangeKind::Renamed,
            Some(old.path.to_string()),
            Some(old.symbol.qualified_name.clone()),
        )
    } else {
        (ChangeKind::Cosmetic, None, None)
    };

    NoiseItem {
        kind: new.symbol.kind,
        qualified_name: new.symbol.qualified_name.clone(),
        old_name,
        old_path,
        new_path: new.path.to_string(),
        line: new.symbol.span.start_line,
        change,
    }
}

fn cosmetic_noise(path: &str, sym: &Symbol) -> NoiseItem {
    NoiseItem {
        kind: sym.kind,
        qualified_name: sym.qualified_name.clone(),
        old_name: None,
        old_path: None,
        new_path: path.to_string(),
        line: sym.span.start_line,
        change: ChangeKind::Cosmetic,
    }
}

fn symbol_change(loc: LocatedSymbol<'_>, change: ChangeKind) -> SymbolChange {
    let count = span_line_count(loc.symbol.span);
    let (lines_added, lines_removed) = match change {
        ChangeKind::Added => (count, 0),
        ChangeKind::Removed => (0, count),
        _ => (0, 0),
    };
    SymbolChange {
        kind: loc.symbol.kind,
        qualified_name: loc.symbol.qualified_name.clone(),
        path: loc.path.to_string(),
        line: loc.symbol.span.start_line,
        lines_added,
        lines_removed,
        change,
    }
}

fn sort_buckets(buckets: &mut DiffBuckets, added_files: &BTreeSet<String>) {
    let file_order =
        |a: &str, b: &str| (added_files.contains(a), a).cmp(&(added_files.contains(b), b));
    buckets.signature_changes.sort_by(|a, b| {
        (&a.path, a.line, &a.qualified_name).cmp(&(&b.path, b.line, &b.qualified_name))
    });
    buckets.logic_changes.sort_by(|a, b| {
        (&a.path, a.line, &a.qualified_name).cmp(&(&b.path, b.line, &b.qualified_name))
    });
    buckets.added_removed.sort_by(|a, b| {
        file_order(&a.path, &b.path)
            .then_with(|| (a.line, &a.qualified_name).cmp(&(b.line, &b.qualified_name)))
    });
    buckets.imports.sort_by(|a, b| {
        file_order(&a.path, &b.path)
            .then_with(|| (a.line, &a.import_path, a.added).cmp(&(b.line, &b.import_path, b.added)))
    });
    buckets.noise.sort_by(|a, b| {
        file_order(&a.new_path, &b.new_path)
            .then_with(|| (a.line, &a.qualified_name).cmp(&(b.line, &b.qualified_name)))
    });
}

#[cfg(test)]
mod tests;
