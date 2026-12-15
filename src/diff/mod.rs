//! Pure semantic diff and noise-collapse engine.

mod lines;

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::diff::lines::{span_line_count, symbol_line_delta};
use crate::domain::{
    BlobSymbols, ChangeKind, DiffReport, ImportChange, NoiseItem, SignatureChange, Symbol,
    SymbolChange, SymbolKind,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffInput {
    pub range: String,
    pub base_blobs: Vec<BlobSymbols>,
    pub head_blobs: Vec<BlobSymbols>,
    pub blob_contents: HashMap<String, Vec<u8>>,
    pub code_files_touched: usize,
    pub unsupported_files: usize,
}

#[derive(Clone, Copy)]
struct LocatedSymbol<'a> {
    path: &'a str,
    blob_sha: &'a str,
    symbol: &'a Symbol,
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
    fn into_report(
        self,
        range: String,
        code_files_touched: usize,
        unsupported_files: usize,
    ) -> DiffReport {
        let symbols_touched = self.signature_changes.len()
            + self.logic_changes.len()
            + self.added_removed.len()
            + self.imports.len()
            + self.noise.len();

        DiffReport {
            range,
            code_files_touched,
            symbols_touched,
            signature_changes: self.signature_changes,
            logic_changes: self.logic_changes,
            added_removed: self.added_removed,
            imports: self.imports,
            noise: self.noise,
            unsupported_files,
        }
    }
}

/// Computes a deterministic, symbol-level semantic diff between base and head blobs.
#[must_use]
pub fn compute_diff(input: DiffInput) -> DiffReport {
    let mut buckets = DiffBuckets::default();

    diff_imports(&input.base_blobs, &input.head_blobs, &mut buckets);
    diff_non_imports(
        &input.base_blobs,
        &input.head_blobs,
        &input.blob_contents,
        &mut buckets,
    );
    sort_buckets(&mut buckets);

    buckets.into_report(
        input.range,
        input.code_files_touched,
        input.unsupported_files,
    )
}

fn index_symbols(
    blobs: &[BlobSymbols],
    imports_only: bool,
) -> BTreeMap<(&str, &str), LocatedSymbol<'_>> {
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
                        symbol: sym,
                    },
                );
            }
        }
    }
    map
}

fn diff_imports(base_blobs: &[BlobSymbols], head_blobs: &[BlobSymbols], buckets: &mut DiffBuckets) {
    let base_map = index_symbols(base_blobs, true);
    let head_map = index_symbols(head_blobs, true);

    for (&key @ (path, _), &head_loc) in &head_map {
        match base_map.get(&key) {
            Some(&base_loc) if base_loc.symbol.raw_hash != head_loc.symbol.raw_hash => {
                buckets.noise.push(cosmetic_noise(path, head_loc.symbol));
            }
            Some(_) => {}
            None => buckets
                .imports
                .push(import_change(path, head_loc.symbol, true)),
        }
    }

    for (&key @ (path, _), &base_loc) in &base_map {
        if !head_map.contains_key(&key) {
            buckets
                .imports
                .push(import_change(path, base_loc.symbol, false));
        }
    }
}

fn import_change(path: &str, sym: &Symbol, added: bool) -> ImportChange {
    ImportChange {
        path: path.to_string(),
        line: sym.span.start_line,
        import_path: sym.qualified_name.clone(),
        added,
    }
}

fn diff_non_imports(
    base_blobs: &[BlobSymbols],
    head_blobs: &[BlobSymbols],
    blob_contents: &HashMap<String, Vec<u8>>,
    buckets: &mut DiffBuckets,
) {
    let base_map = index_symbols(base_blobs, false);
    let head_map = index_symbols(head_blobs, false);

    let mut added_candidates = Vec::new();
    let mut removed_candidates = Vec::new();

    for (&key, &head_loc) in &head_map {
        if let Some(&base_loc) = base_map.get(&key) {
            classify_matched(base_loc, head_loc, blob_contents, buckets);
        } else {
            added_candidates.push(head_loc);
        }
    }

    for (&key, &base_loc) in &base_map {
        if !head_map.contains_key(&key) {
            removed_candidates.push(base_loc);
        }
    }

    match_unmatched(removed_candidates, added_candidates, buckets);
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
    buckets: &mut DiffBuckets,
) {
    let mut removed_by_body: BTreeMap<(SymbolKind, &'a str), VecDeque<LocatedSymbol<'a>>> =
        BTreeMap::new();
    for item in removed_candidates {
        removed_by_body
            .entry((item.symbol.kind, item.symbol.body_hash.as_str()))
            .or_default()
            .push_back(item);
    }

    for added in added_candidates {
        let key = (added.symbol.kind, added.symbol.body_hash.as_str());
        if let Some(removed) = removed_by_body.get_mut(&key).and_then(VecDeque::pop_front) {
            buckets.noise.push(build_move_or_rename(removed, added));
        } else {
            buckets
                .added_removed
                .push(symbol_change(added, ChangeKind::Added));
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

fn sort_buckets(buckets: &mut DiffBuckets) {
    buckets.signature_changes.sort_by(|a, b| {
        (&a.path, a.line, &a.qualified_name).cmp(&(&b.path, b.line, &b.qualified_name))
    });
    buckets.logic_changes.sort_by(|a, b| {
        (&a.path, a.line, &a.qualified_name).cmp(&(&b.path, b.line, &b.qualified_name))
    });
    buckets.added_removed.sort_by(|a, b| {
        (&a.path, a.line, &a.qualified_name).cmp(&(&b.path, b.line, &b.qualified_name))
    });
    buckets.imports.sort_by(|a, b| {
        (&a.path, a.line, &a.import_path, a.added).cmp(&(&b.path, b.line, &b.import_path, b.added))
    });
    buckets.noise.sort_by(|a, b| {
        (&a.new_path, a.line, &a.qualified_name).cmp(&(&b.new_path, b.line, &b.qualified_name))
    });
}

#[cfg(test)]
mod tests;
