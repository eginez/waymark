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

pub(crate) fn is_comment(node: Node<'_>) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment" | "comment")
}

pub(crate) fn signature_fragment(node: Node<'_>, source: &[u8], end: usize) -> String {
    let mut output = String::new();
    let mut offset = node.start_byte();
    let mut stack = vec![node];
    while let Some(child) = stack.pop() {
        if child.start_byte() >= end {
            break;
        }
        if is_comment(child) || child.kind().ends_with("string_literal") {
            push_code(&mut output, &source[offset..child.start_byte()]);
            offset = child.end_byte().min(end);
            if is_comment(child) {
                push_code(&mut output, b" ");
            } else {
                let literal = String::from_utf8_lossy(&source[child.start_byte()..offset]);
                output.push_str(&literal.replace('\r', "\\r").replace('\n', "\\n"));
            }
        } else {
            stack.extend(
                (0..child.named_child_count())
                    .rev()
                    .filter_map(|i| child.named_child(i)),
            );
        }
    }
    push_code(&mut output, &source[offset..end]);
    output.truncate(output.trim_end().len());
    output
}

fn push_code(output: &mut String, bytes: &[u8]) {
    for ch in String::from_utf8_lossy(bytes).chars() {
        if !ch.is_whitespace() {
            if matches!(ch, ')' | ']' | ',' | ';') && output.ends_with(' ') {
                output.pop();
            }
            output.push(ch);
        } else if !output.is_empty() && !output.ends_with([' ', '(', '[']) {
            output.push(' ');
        }
    }
}

pub(crate) fn block_signature(header: &str, members: impl IntoIterator<Item = String>) -> String {
    let mut signature = format!("{header} {{");
    let mut members = members.into_iter().peekable();
    if members.peek().is_some() {
        for member in members {
            signature.push_str("\n  ");
            signature.push_str(&member);
        }
        signature.push('\n');
    }
    signature.push('}');
    signature
}

pub(crate) fn node_span(node: Node<'_>) -> Span {
    let start_line = u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX);
    let end_line = u32::try_from(node.end_position().row + 1).unwrap_or(u32::MAX);
    Span {
        start_line,
        end_line,
    }
}
