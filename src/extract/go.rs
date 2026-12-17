use tree_sitter::{Node, Parser};

use crate::domain::{BlobSymbols, Language, SymbolKind};
use crate::error::{Result, WaymarkError};
use crate::extract::syntax::{
    SymbolDraft, Symbols, block_signature, collapse_whitespace, field_text, node_bytes, node_span,
    signature_fragment,
};
use crate::extract::{LanguageExtractor, hash_bytes, hash_normalized_node, hash_normalized_slice};

/// Tree-sitter based symbol extractor for Go source blobs.
#[derive(Debug, Default, Clone, Copy)]
pub struct GoExtractor;

impl LanguageExtractor for GoExtractor {
    fn language(&self) -> Language {
        Language::Go
    }

    fn extract(&self, blob_sha: &str, path: &str, source: &[u8]) -> Result<BlobSymbols> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_go::LANGUAGE.into())
            .map_err(|err| WaymarkError::Extract(format!("failed to load go grammar: {err}")))?;
        let tree = parser
            .parse(source, None)
            .ok_or_else(|| WaymarkError::Extract(format!("failed to parse {path}")))?;
        let mut symbols = Symbols::default();
        let root = tree.root_node();
        for node in root.named_children(&mut root.walk()) {
            collect(node, source, &mut symbols);
        }
        Ok(BlobSymbols {
            blob_sha: blob_sha.to_string(),
            path: path.to_string(),
            language: Language::Go,
            symbols: symbols.items,
        })
    }
}

fn collect(node: Node<'_>, source: &[u8], symbols: &mut Symbols) {
    match node.kind() {
        "function_declaration" | "method_declaration" => emit_function(node, source, symbols),
        "import_declaration" => emit_imports(node, source, symbols),
        "type_declaration" | "const_declaration" | "var_declaration" => {
            emit_specs(node, source, symbols);
        }
        _ => {}
    }
}

fn emit_specs(node: Node<'_>, source: &[u8], symbols: &mut Symbols) {
    let parent = list_or_declaration(node, "var_spec_list");
    for spec in parent.named_children(&mut parent.walk()) {
        match spec.kind() {
            "type_spec" | "type_alias" => emit_type(spec, source, symbols),
            "const_spec" => emit_binding(spec, source, symbols, SymbolKind::Const),
            "var_spec" => emit_binding(spec, source, symbols, SymbolKind::Static),
            _ => {}
        }
    }
}

fn list_or_declaration<'a>(node: Node<'a>, kind: &str) -> Node<'a> {
    node.named_children(&mut node.walk())
        .find(|child| child.kind() == kind)
        .unwrap_or(node)
}

fn emit_function(node: Node<'_>, source: &[u8], symbols: &mut Symbols) {
    let Some(name) = field_text(node, "name", source) else {
        return;
    };
    let (kind, qualified_name) = if node.kind() == "method_declaration" {
        let Some(receiver) = receiver_name(node, source) else {
            return;
        };
        (SymbolKind::Method, format!("{receiver}::{name}"))
    } else {
        (SymbolKind::Function, name)
    };
    symbols.record(declaration(
        node,
        source,
        kind,
        qualified_name,
        node.child_by_field_name("body"),
    ));
}

fn receiver_name(node: Node<'_>, source: &[u8]) -> Option<String> {
    let receiver = node.child_by_field_name("receiver")?;
    let parameter = receiver
        .named_children(&mut receiver.walk())
        .find(|child| child.kind() == "parameter_declaration")?;
    let mut ty = parameter.child_by_field_name("type")?;
    while matches!(ty.kind(), "pointer_type" | "parenthesized_type") {
        ty = ty
            .named_children(&mut ty.walk())
            .find(|child| child.kind() != "comment")?;
    }
    if ty.kind() == "generic_type" {
        ty = ty.child_by_field_name("type")?;
    }
    Some(collapse_whitespace(node_bytes(ty, source)))
}

fn emit_type(node: Node<'_>, source: &[u8], symbols: &mut Symbols) {
    let (Some(name), Some(ty)) = (
        field_text(node, "name", source),
        node.child_by_field_name("type"),
    ) else {
        return;
    };
    let (kind, block) = match ty.kind() {
        "struct_type" => (
            SymbolKind::Struct,
            Some(("struct", list_or_declaration(ty, "field_declaration_list"))),
        ),
        "interface_type" => (SymbolKind::Trait, Some(("interface", ty))),
        _ => (SymbolKind::TypeAlias, None),
    };
    let is_alias = node.kind() == "type_alias";
    let kind = if is_alias {
        SymbolKind::TypeAlias
    } else {
        kind
    };
    let mut draft = declaration(node, source, kind, name, None);
    if let Some((keyword, body)) = block {
        let params = node
            .child_by_field_name("type_parameters")
            .map(|params| signature_fragment(params, source, params.end_byte()))
            .unwrap_or_default();
        let assignment = if is_alias { "= " } else { "" };
        let members: Vec<_> = body
            .named_children(&mut body.walk())
            .filter(|child| {
                matches!(
                    child.kind(),
                    "field_declaration" | "method_elem" | "type_elem"
                )
            })
            .map(|child| signature_fragment(child, source, child.end_byte()))
            .collect();
        let name = &draft.qualified_name;
        draft.signature_text = block_signature(
            &format!("type {name}{params} {assignment}{keyword}"),
            members,
        );
    }
    draft.body_hash = hash_normalized_node(ty, source);
    symbols.record(draft);
}

fn emit_binding(node: Node<'_>, source: &[u8], symbols: &mut Symbols, kind: SymbolKind) {
    let value = node.child_by_field_name("value");
    for child in node.named_children(&mut node.walk()) {
        if child.kind() == "identifier" {
            let name = collapse_whitespace(node_bytes(child, source));
            symbols.record(declaration(node, source, kind, name, value));
        }
    }
}

fn declaration(
    node: Node<'_>,
    source: &[u8],
    kind: SymbolKind,
    qualified_name: String,
    body: Option<Node<'_>>,
) -> SymbolDraft {
    let prefix = match kind {
        SymbolKind::Const => "const ",
        SymbolKind::Static => "var ",
        SymbolKind::Struct | SymbolKind::Trait | SymbolKind::TypeAlias => "type ",
        _ => "",
    };
    let end = body.map_or_else(|| node.end_byte(), |body| body.start_byte());
    let header = collapse_whitespace(&source[node.start_byte()..end]);
    SymbolDraft {
        kind,
        qualified_name,
        signature_text: format!("{prefix}{}", header.trim_end_matches('=').trim_end()),
        signature_hash: hash_normalized_slice(node, source, end),
        body_hash: body.map_or_else(
            || hash_bytes(b""),
            |body| hash_normalized_node(body, source),
        ),
        raw_hash: hash_bytes(node_bytes(node, source)),
        span: node_span(node),
    }
}

fn emit_imports(node: Node<'_>, source: &[u8], symbols: &mut Symbols) {
    let parent = list_or_declaration(node, "import_spec_list");
    let raw_hash = hash_bytes(node_bytes(node, source));
    for spec in parent.named_children(&mut parent.walk()) {
        let Some(path) = spec.child_by_field_name("path") else {
            continue;
        };
        let path = String::from_utf8_lossy(node_bytes(path, source));
        let qualified_name = match field_text(spec, "name", source) {
            Some(alias) => format!("{alias} {path}"),
            None => path.into_owned(),
        };
        let signature_text = format!("import {qualified_name}");
        let hash = hash_bytes(signature_text.as_bytes());
        symbols.record(SymbolDraft {
            kind: SymbolKind::Import,
            qualified_name,
            signature_text,
            signature_hash: hash.clone(),
            body_hash: hash,
            raw_hash: raw_hash.clone(),
            span: node_span(spec),
        });
    }
}
