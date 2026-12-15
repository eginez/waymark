use tree_sitter::Node;

/// Flattens a Rust `use_declaration` node into sorted, normalized import paths.
///
/// For example, `use crate::a::{c as d, b};` yields `["crate::a::b", "crate::a::c as d"]`.
#[must_use]
pub fn flatten_use_declaration(node: Node<'_>, source: &[u8]) -> Vec<String> {
    let Some(arg) = node.child_by_field_name("argument") else {
        return Vec::new();
    };

    let mut results = Vec::new();
    let mut stack = vec![(String::new(), arg)];

    while let Some((prefix, current)) = stack.pop() {
        match current.kind() {
            "scoped_use_list" => push_scoped_use_list(current, source, &prefix, &mut stack),
            "use_list" => push_use_list(current, &prefix, &mut stack),
            "use_as_clause" => {
                if let Some(entry) = format_use_as(current, source, &prefix) {
                    results.push(entry);
                }
            }
            "use_wildcard" => results.push(format_use_wildcard(current, source, &prefix)),
            "line_comment" | "block_comment" => {}
            _ => {
                let text = compact_tokens(current, source);
                if !text.is_empty() {
                    results.push(join_use_segment(&prefix, &text));
                }
            }
        }
    }

    results.sort();
    results
}

/// Extracts optional normalized visibility prefix (e.g. `"pub"` or `"pub(crate)"`)
/// from a `use_declaration` node.
#[must_use]
pub fn use_visibility_prefix(node: Node<'_>, source: &[u8]) -> String {
    let count = node.child_count();
    for idx in 0..count {
        if let Some(child) = node.child(idx)
            && child.kind() == "visibility_modifier"
        {
            return compact_tokens(child, source);
        }
    }
    String::new()
}

fn push_scoped_use_list<'a>(
    node: Node<'a>,
    source: &[u8],
    prefix: &str,
    stack: &mut Vec<(String, Node<'a>)>,
) {
    let next_prefix = match node.child_by_field_name("path") {
        Some(path_node) => {
            let path_text = compact_tokens(path_node, source);
            join_use_segment(prefix, &path_text)
        }
        None => prefix.to_string(),
    };

    if let Some(list) = node.child_by_field_name("list") {
        stack.push((next_prefix, list));
    }
}

fn push_use_list<'a>(node: Node<'a>, prefix: &str, stack: &mut Vec<(String, Node<'a>)>) {
    let count = node.named_child_count();
    for idx in (0..count).rev() {
        if let Some(child) = node.named_child(idx) {
            stack.push((prefix.to_string(), child));
        }
    }
}

fn format_use_as(node: Node<'_>, source: &[u8], prefix: &str) -> Option<String> {
    let path_node = node.child_by_field_name("path")?;
    let alias_node = node.child_by_field_name("alias")?;
    let path_text = compact_tokens(path_node, source);
    let alias_text = compact_tokens(alias_node, source);
    let full_path = join_use_segment(prefix, &path_text);
    Some(format!("{full_path} as {alias_text}"))
}

fn format_use_wildcard(node: Node<'_>, source: &[u8], prefix: &str) -> String {
    let mut base = prefix.to_string();
    let count = node.named_child_count();
    for idx in 0..count {
        if let Some(child) = node.named_child(idx)
            && !matches!(child.kind(), "line_comment" | "block_comment")
        {
            let path_text = compact_tokens(child, source);
            base = join_use_segment(&base, &path_text);
            break;
        }
    }

    if base.is_empty() {
        "*".to_string()
    } else {
        format!("{base}::*")
    }
}

fn join_use_segment(prefix: &str, segment: &str) -> String {
    if segment == "self" {
        if prefix.is_empty() {
            return "self".to_string();
        }
        return prefix.to_string();
    }
    if prefix.is_empty() {
        segment.to_string()
    } else {
        format!("{prefix}::{segment}")
    }
}

/// Concatenates all non-comment leaf tokens under `root` with no whitespace.
pub(crate) fn compact_tokens(root: Node<'_>, source: &[u8]) -> String {
    let mut out = String::new();
    let mut stack = vec![root];

    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "line_comment" | "block_comment") {
            continue;
        }
        let child_count = node.child_count();
        if child_count == 0 {
            if let Some(bytes) = source.get(node.start_byte()..node.end_byte()) {
                out.push_str(&String::from_utf8_lossy(bytes));
            }
            continue;
        }
        for idx in (0..child_count).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }

    out
}
