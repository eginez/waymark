use tree_sitter::{Node, Parser};

use crate::domain::{BlobSymbols, Language, SymbolKind};
use crate::error::{Result, WaymarkError};
use crate::extract::LanguageExtractor;
use crate::extract::hash::{hash_bytes, hash_normalized_node, hash_normalized_slice};
use crate::extract::rust_scope::Scope;
use crate::extract::rust_use::{flatten_use_declaration, use_visibility_prefix};
use crate::extract::syntax::{
    SymbolDraft, Symbols, block_signature, collapse_whitespace, field_text, node_bytes, node_span,
    signature_fragment,
};

/// Tree-sitter based symbol extractor for Rust source blobs.
#[derive(Debug, Default, Clone, Copy)]
pub struct RustExtractor;

impl LanguageExtractor for RustExtractor {
    fn language(&self) -> Language {
        Language::Rust
    }

    fn extract(&self, blob_sha: &str, path: &str, source: &[u8]) -> Result<BlobSymbols> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .map_err(|err| WaymarkError::Extract(format!("failed to load rust grammar: {err}")))?;

        let tree = parser
            .parse(source, None)
            .ok_or_else(|| WaymarkError::Extract(format!("failed to parse {path}")))?;

        let mut collector = Collector::new(source);
        collector.walk(tree.root_node());

        Ok(BlobSymbols {
            blob_sha: blob_sha.to_string(),
            path: path.to_string(),
            language: Language::Rust,
            symbols: collector.symbols.items,
        })
    }
}

struct WorkItem<'a> {
    node: Node<'a>,
    scope: Scope,
}

struct Collector<'a> {
    source: &'a [u8],
    symbols: Symbols,
}

impl<'a> Collector<'a> {
    fn new(source: &'a [u8]) -> Self {
        Self {
            source,
            symbols: Symbols::default(),
        }
    }

    fn walk(&mut self, root: Node<'a>) {
        let mut stack = vec![WorkItem {
            node: root,
            scope: Scope::root(),
        }];
        while let Some(item) = stack.pop() {
            self.process_node(item.node, &item.scope, &mut stack);
        }
    }

    fn process_node(&mut self, node: Node<'a>, scope: &Scope, stack: &mut Vec<WorkItem<'a>>) {
        match node.kind() {
            "source_file" | "declaration_list" => push_children(node, scope, stack),
            "mod_item" => self.push_mod(node, scope, stack),
            "impl_item" => self.push_impl(node, scope, stack),
            "trait_item" => self.handle_trait(node, scope, stack),
            "function_item" => self.emit_function(node, scope),
            "function_signature_item" => self.emit_function_signature(node, scope),
            "struct_item" => self.emit_whole_item(node, scope, SymbolKind::Struct),
            "enum_item" => self.emit_whole_item(node, scope, SymbolKind::Enum),
            "type_item" => self.emit_whole_item(node, scope, SymbolKind::TypeAlias),
            "const_item" => self.emit_split_named(node, scope, SymbolKind::Const, "value"),
            "static_item" => self.emit_split_named(node, scope, SymbolKind::Static, "value"),
            "use_declaration" => self.emit_use(node, scope),
            _ => {}
        }
    }

    fn push_mod(&self, node: Node<'a>, scope: &Scope, stack: &mut Vec<WorkItem<'a>>) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        if let Some(name) = field_text(node, "name", self.source) {
            stack.push(WorkItem {
                node: body,
                scope: scope.child_mod(name),
            });
        }
    }

    fn push_impl(&self, node: Node<'a>, scope: &Scope, stack: &mut Vec<WorkItem<'a>>) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let Some(ty) = field_text(node, "type", self.source) else {
            return;
        };
        let prefix = match field_text(node, "trait", self.source) {
            Some(tr) => format!("{tr} for {ty}"),
            None => ty,
        };
        stack.push(WorkItem {
            node: body,
            scope: scope.child_type(prefix),
        });
    }

    fn handle_trait(&mut self, node: Node<'a>, scope: &Scope, stack: &mut Vec<WorkItem<'a>>) {
        let Some(name) = field_text(node, "name", self.source) else {
            return;
        };
        self.emit_header_body_item(node, scope, SymbolKind::Trait, &name, "body");
        if let Some(body) = node.child_by_field_name("body") {
            stack.push(WorkItem {
                node: body,
                scope: scope.child_type(name),
            });
        }
    }

    fn emit_function(&mut self, node: Node<'a>, scope: &Scope) {
        self.emit_split_named(node, scope, scope.function_kind(), "body");
    }

    fn emit_function_signature(&mut self, node: Node<'a>, scope: &Scope) {
        let Some(name) = field_text(node, "name", self.source) else {
            return;
        };
        let raw = node_bytes(node, self.source);
        let signature_text = collapse_whitespace(raw)
            .trim_end_matches(';')
            .trim()
            .to_string();
        self.symbols.record(SymbolDraft {
            kind: scope.function_kind(),
            qualified_name: scope.qualify(&name),
            signature_text,
            signature_hash: hash_normalized_node(node, self.source),
            body_hash: hash_bytes(b""),
            raw_hash: hash_bytes(raw),
            span: node_span(node),
        });
    }

    fn emit_split_named(
        &mut self,
        node: Node<'a>,
        scope: &Scope,
        kind: SymbolKind,
        body_field: &str,
    ) {
        if let Some(name) = field_text(node, "name", self.source) {
            self.emit_header_body_item(node, scope, kind, &name, body_field);
        }
    }

    fn emit_header_body_item(
        &mut self,
        node: Node<'a>,
        scope: &Scope,
        kind: SymbolKind,
        name: &str,
        body_field: &str,
    ) {
        let raw = node_bytes(node, self.source);
        let (signature_text, signature_hash, body_hash) = match node.child_by_field_name(body_field)
        {
            Some(body) => {
                let header = self
                    .source
                    .get(node.start_byte()..body.start_byte())
                    .unwrap_or(raw);
                let sig = collapse_whitespace(header)
                    .trim_end_matches('=')
                    .trim()
                    .to_string();
                (
                    sig,
                    hash_normalized_slice(node, self.source, body.start_byte()),
                    hash_normalized_node(body, self.source),
                )
            }
            None => (
                collapse_whitespace(raw)
                    .trim_end_matches(';')
                    .trim()
                    .to_string(),
                hash_normalized_node(node, self.source),
                hash_bytes(b""),
            ),
        };
        self.symbols.record(SymbolDraft {
            kind,
            qualified_name: scope.qualify(name),
            signature_text,
            signature_hash,
            body_hash,
            raw_hash: hash_bytes(raw),
            span: node_span(node),
        });
    }

    fn emit_whole_item(&mut self, node: Node<'a>, scope: &Scope, kind: SymbolKind) {
        let Some(name) = field_text(node, "name", self.source) else {
            return;
        };
        let raw = node_bytes(node, self.source);
        let signature_hash = hash_normalized_node(node, self.source);
        let body = node.child_by_field_name("body");
        let body_hash = body.map_or_else(
            || signature_hash.clone(),
            |b| hash_normalized_node(b, self.source),
        );
        self.symbols.record(SymbolDraft {
            kind,
            qualified_name: scope.qualify(&name),
            signature_text: body
                .filter(|body| {
                    matches!(body.kind(), "field_declaration_list" | "enum_variant_list")
                })
                .map_or_else(
                    || collapse_whitespace(raw),
                    |body| braced_item_signature(node, body, self.source),
                ),
            signature_hash,
            body_hash,
            raw_hash: hash_bytes(raw),
            span: node_span(node),
        });
    }

    fn emit_use(&mut self, node: Node<'a>, scope: &Scope) {
        let vis = use_visibility_prefix(node, self.source);
        let raw_hash = hash_bytes(node_bytes(node, self.source));
        let span = node_span(node);

        for import_path in flatten_use_declaration(node, self.source) {
            let signature_text = if vis.is_empty() {
                format!("use {import_path}")
            } else {
                format!("{vis} use {import_path}")
            };
            let norm_hash = hash_bytes(signature_text.as_bytes());
            self.symbols.record(SymbolDraft {
                kind: SymbolKind::Import,
                qualified_name: scope.qualify(&import_path),
                signature_text,
                signature_hash: norm_hash.clone(),
                body_hash: norm_hash,
                raw_hash: raw_hash.clone(),
                span,
            });
        }
    }
}

fn braced_item_signature(node: Node<'_>, body: Node<'_>, source: &[u8]) -> String {
    let header = signature_fragment(node, source, body.start_byte());
    let mut members = Vec::new();
    let mut member = String::new();
    for child in body.named_children(&mut body.walk()) {
        match child.kind() {
            "attribute_item" => {
                member.push_str(&signature_fragment(child, source, child.end_byte()));
                member.push(' ');
            }
            "field_declaration" | "enum_variant" => {
                member.push_str(&signature_fragment(child, source, child.end_byte()));
                member.push(',');
                members.push(std::mem::take(&mut member));
            }
            _ => {}
        }
    }
    block_signature(&header, members)
}

fn push_children<'a>(node: Node<'a>, scope: &Scope, stack: &mut Vec<WorkItem<'a>>) {
    let count = node.named_child_count();
    for idx in (0..count).rev() {
        if let Some(child) = node.named_child(idx) {
            stack.push(WorkItem {
                node: child,
                scope: scope.clone(),
            });
        }
    }
}
