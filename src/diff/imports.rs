use std::collections::HashMap;

use crate::domain::{ImportChange, Language, Symbol};

use super::{DiffBuckets, DiffInput, SymbolIndex, cosmetic_noise, index_symbols};

pub(super) fn diff_imports(input: &DiffInput, buckets: &mut DiffBuckets) {
    let base_map = index_symbols(&input.base_blobs, true);
    let head_map = index_symbols(&input.head_blobs, true);
    let base_order = shared_go_import_order(&base_map, &head_map);
    let head_order = shared_go_import_order(&head_map, &base_map);

    for (&key @ (path, _), &head_loc) in &head_map {
        match base_map.get(&key) {
            Some(&base_loc)
                if base_loc.symbol.raw_hash != head_loc.symbol.raw_hash
                    || base_order.get(&key) != head_order.get(&key) =>
            {
                buckets.noise.push(cosmetic_noise(path, head_loc.symbol));
            }
            None if input.show_added_symbol(head_loc) => {
                buckets
                    .imports
                    .push(import_change(path, head_loc.symbol, true))
            }
            _ => {}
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

fn shared_go_import_order<'a>(
    imports: &SymbolIndex<'a>,
    other: &SymbolIndex<'a>,
) -> HashMap<(&'a str, &'a str), usize> {
    let mut locations: Vec<_> = imports
        .iter()
        .filter(|(key, loc)| loc.language == Language::Go && other.contains_key(*key))
        .map(|(&(path, name), loc)| (path, loc.symbol.span.start_line, name))
        .collect();
    locations.sort_unstable();
    locations
        .into_iter()
        .enumerate()
        .map(|(rank, (path, _, name))| ((path, name), rank))
        .collect()
}

fn import_change(path: &str, sym: &Symbol, added: bool) -> ImportChange {
    ImportChange {
        path: path.to_string(),
        line: sym.span.start_line,
        import_path: sym.qualified_name.clone(),
        added,
    }
}
