use tree_sitter::Node;

use crate::domain::{Span, SymbolKind};

pub(crate) struct SymbolDraft {
    pub(crate) kind: SymbolKind,
    pub(crate) qualified_name: String,
    pub(crate) signature_text: String,
    pub(crate) signature_hash: String,
    pub(crate) body_hash: String,
    pub(crate) raw_hash: String,
    pub(crate) span: Span,
}

/// Tracks nested module / impl / trait qualification prefixes during AST traversal.
#[derive(Clone)]
pub(crate) struct Scope {
    prefixes: Vec<String>,
    pub(crate) in_type_body: bool,
}

impl Scope {
    pub(crate) fn root() -> Self {
        Self {
            prefixes: Vec::new(),
            in_type_body: false,
        }
    }

    pub(crate) fn child_mod(&self, name: String) -> Self {
        let mut prefixes = self.prefixes.clone();
        prefixes.push(name);
        Self {
            prefixes,
            in_type_body: false,
        }
    }

    pub(crate) fn child_type(&self, name: String) -> Self {
        let mut prefixes = self.prefixes.clone();
        prefixes.push(name);
        Self {
            prefixes,
            in_type_body: true,
        }
    }

    pub(crate) fn qualify(&self, name: &str) -> String {
        if self.prefixes.is_empty() {
            name.to_string()
        } else {
            format!("{}::{name}", self.prefixes.join("::"))
        }
    }

    pub(crate) const fn function_kind(&self) -> SymbolKind {
        if self.in_type_body {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        }
    }
}

pub(crate) fn field_text(node: Node<'_>, field: &str, source: &[u8]) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = collapse_whitespace(node_bytes(child, source));
    (!text.is_empty()).then_some(text)
}

pub(crate) fn node_bytes<'a>(node: Node<'_>, source: &'a [u8]) -> &'a [u8] {
    source
        .get(node.start_byte()..node.end_byte())
        .unwrap_or(&[])
}

pub(crate) fn collapse_whitespace(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn node_span(node: Node<'_>) -> Span {
    let start_line = u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX);
    let end_line = u32::try_from(node.end_position().row + 1).unwrap_or(u32::MAX);
    Span {
        start_line,
        end_line,
    }
}
