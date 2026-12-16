use tree_sitter::Node;

/// Computes the hex-encoded BLAKE3 digest of raw bytes.
#[must_use]
pub fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Computes a deterministic, formatting- and comment-insensitive BLAKE3 hash
/// of a Tree-sitter AST subtree.
#[must_use]
pub fn hash_normalized_node(node: Node<'_>, source: &[u8]) -> String {
    hash_normalized_impl(node, source, None)
}

/// Computes a normalized AST hash of `root` restricted to nodes starting before `end_byte`.
#[must_use]
pub fn hash_normalized_slice(root: Node<'_>, source: &[u8], end_byte: usize) -> String {
    hash_normalized_impl(root, source, Some(end_byte))
}

enum WalkEvent<'a> {
    Enter(Node<'a>),
    Exit,
}

fn is_ignorable(node: Node<'_>) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment" | "comment")
        || (!node.is_named() && node.kind() == ",")
        || (matches!(node.kind(), ";" | "\n" | "\0") && node.parent().is_some_and(is_go_list))
}

fn is_go_list(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "statement_list"
            | "field_declaration_list"
            | "interface_type"
            | "const_declaration"
            | "type_declaration"
            | "var_spec_list"
    )
}

fn hash_normalized_impl(root: Node<'_>, source: &[u8], end_byte: Option<usize>) -> String {
    let mut hasher = blake3::Hasher::new();
    let mut stack = vec![WalkEvent::Enter(root)];

    while let Some(event) = stack.pop() {
        match event {
            WalkEvent::Exit => {
                hasher.update(b")");
            }
            WalkEvent::Enter(node) => {
                if should_skip(node, end_byte) {
                    continue;
                }
                visit_node(node, source, &mut hasher, &mut stack);
            }
        }
    }

    hasher.finalize().to_hex().to_string()
}

fn should_skip(node: Node<'_>, end_byte: Option<usize>) -> bool {
    if is_ignorable(node) {
        return true;
    }
    if let Some(limit) = end_byte
        && node.start_byte() >= limit
    {
        return true;
    }
    false
}

fn visit_node<'a>(
    node: Node<'a>,
    source: &[u8],
    hasher: &mut blake3::Hasher,
    stack: &mut Vec<WalkEvent<'a>>,
) {
    let child_count = node.child_count();
    if child_count == 0 {
        hasher.update(b"L");
        hasher.update(node.kind().as_bytes());
        hasher.update(b"\0");
        if let Some(slice) = source.get(node.start_byte()..node.end_byte()) {
            hasher.update(slice);
        }
        hasher.update(b"\0");
        return;
    }

    hasher.update(b"(");
    hasher.update(node.kind().as_bytes());
    hasher.update(b"\0");
    stack.push(WalkEvent::Exit);

    for idx in (0..child_count).rev() {
        if let Some(child) = node.child(idx) {
            stack.push(WalkEvent::Enter(child));
        }
    }
}
