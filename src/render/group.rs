use std::collections::BTreeMap;

use crate::domain::{DiffReport, ImportChange, SignatureChange, SymbolChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FileTier {
    Signature,
    Logic,
    AddedRemoved,
    ImportOnly,
}

#[derive(Default)]
pub(crate) struct FileGroup<'a> {
    pub(crate) signatures: Vec<&'a SignatureChange>,
    pub(crate) logic: Vec<&'a SymbolChange>,
    pub(crate) added_removed: Vec<&'a SymbolChange>,
    pub(crate) imports: Vec<&'a ImportChange>,
}

impl FileGroup<'_> {
    fn tier(&self) -> FileTier {
        if !self.signatures.is_empty() {
            FileTier::Signature
        } else if !self.logic.is_empty() {
            FileTier::Logic
        } else if !self.added_removed.is_empty() {
            FileTier::AddedRemoved
        } else {
            FileTier::ImportOnly
        }
    }
}

pub(crate) fn collect_file_groups(report: &DiffReport) -> Vec<(&str, FileGroup<'_>)> {
    let mut by_path: BTreeMap<&str, FileGroup<'_>> = BTreeMap::new();
    for item in &report.signature_changes {
        by_path
            .entry(item.path.as_str())
            .or_default()
            .signatures
            .push(item);
    }
    for item in &report.logic_changes {
        by_path
            .entry(item.path.as_str())
            .or_default()
            .logic
            .push(item);
    }
    for item in &report.added_removed {
        by_path
            .entry(item.path.as_str())
            .or_default()
            .added_removed
            .push(item);
    }
    for item in &report.imports {
        by_path
            .entry(item.path.as_str())
            .or_default()
            .imports
            .push(item);
    }

    let mut groups: Vec<(&str, FileGroup<'_>)> = by_path.into_iter().collect();
    groups.sort_by_key(|(path, group)| (report.added_files.contains(*path), group.tier(), *path));
    groups
}
