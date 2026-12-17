use std::collections::HashMap;

use tree_sitter::Node;

use crate::domain::{Span, Symbol, SymbolKind};

pub(crate) struct SymbolDraft {
    pub(crate) kind: SymbolKind,
    pub(crate) qualified_name: String,
    pub(crate) signature_text: String,
    pub(crate) signature_hash: String,
    pub(crate) body_hash: String,
    pub(crate) raw_hash: String,
    pub(crate) span: Span,
}

#[derive(Default)]
pub(crate) struct Symbols {
    pub(crate) items: Vec<Symbol>,
    id_counts: HashMap<String, usize>,
}

impl Symbols {
    pub(crate) fn record(&mut self, draft: SymbolDraft) {
        let base = format!("{}::{}", draft.kind.as_str(), draft.qualified_name);
        let count = self.id_counts.entry(base.clone()).or_default();
        *count += 1;
        let symbol_id = if *count == 1 {
            base
        } else {
            format!("{base}#{count}")
        };
        self.items.push(Symbol {
            symbol_id,
            kind: draft.kind,
            qualified_name: draft.qualified_name,
            signature_text: draft.signature_text,
            signature_hash: draft.signature_hash,
            body_hash: draft.body_hash,
            raw_hash: draft.raw_hash,
            span: draft.span,
        });
    }
}

pub(crate) fn field_text(node: Node<'_>, field: &str, source: &[u8]) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = collapse_whitespace(node_bytes(child, source));
    (!text.is_empty()).then_some(text)
}

pub(crate) fn node_bytes<'a>(node: Node<'_>, source: &'a [u8]) -> &'a [u8] {
    source.get(node.byte_range()).unwrap_or(&[])
}

pub(crate) fn collapse_whitespace(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn node_span(node: Node<'_>) -> Span {
    let start_line = u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX);
    let end_line = u32::try_from(node.end_position().row + 1).unwrap_or(u32::MAX);
    Span {
        start_line,
        end_line,
    }
}
