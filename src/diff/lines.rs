//! Pure line-level diff counting for symbols.

use std::collections::HashMap;

use crate::domain::Span;

const MAX_DP_LINES: usize = 400;

/// Returns the number of lines spanned by `span` (inclusive, minimum 1).
#[must_use]
pub(crate) fn span_line_count(span: Span) -> u32 {
    span.end_line.saturating_sub(span.start_line) + 1
}

/// Computes `(lines_added, lines_removed)` between two symbol spans using raw blob bytes when available.
#[must_use]
pub(crate) fn symbol_line_delta(
    old_bytes: Option<&[u8]>,
    old_span: Span,
    new_bytes: Option<&[u8]>,
    new_span: Span,
) -> (u32, u32) {
    let (Some(old_b), Some(new_b)) = (old_bytes, new_bytes) else {
        return fallback_span_delta(old_span, new_span);
    };
    let old_lines = extract_span_lines(old_b, old_span);
    let new_lines = extract_span_lines(new_b, new_span);
    count_line_diff(&old_lines, &new_lines)
}

fn fallback_span_delta(old_span: Span, new_span: Span) -> (u32, u32) {
    let old_len = span_line_count(old_span);
    let new_len = span_line_count(new_span);
    if new_len >= old_len {
        (new_len - old_len, 0)
    } else {
        (0, old_len - new_len)
    }
}

fn extract_span_lines(bytes: &[u8], span: Span) -> Vec<&str> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Vec::new();
    };
    let start = span.start_line.saturating_sub(1) as usize;
    let end = span.end_line as usize;
    text.lines()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

pub(crate) fn count_line_diff(old: &[&str], new: &[&str]) -> (u32, u32) {
    let (old_mid, new_mid) = trim_common_edges(old, new);
    if old_mid.is_empty() && new_mid.is_empty() {
        return (0, 0);
    }

    let common = if old_mid.len() <= MAX_DP_LINES && new_mid.len() <= MAX_DP_LINES {
        lcs_len(old_mid, new_mid)
    } else {
        multiset_overlap(old_mid, new_mid)
    };

    let added = new_mid.len().saturating_sub(common);
    let removed = old_mid.len().saturating_sub(common);
    (added as u32, removed as u32)
}

fn trim_common_edges<'a>(old: &'a [&'a str], new: &'a [&'a str]) -> (&'a [&'a str], &'a [&'a str]) {
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let old_rest = &old[prefix..];
    let new_rest = &new[prefix..];
    let suffix = old_rest
        .iter()
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (
        &old_rest[..old_rest.len() - suffix],
        &new_rest[..new_rest.len() - suffix],
    )
}

fn lcs_len(a: &[&str], b: &[&str]) -> usize {
    let mut prev = vec![0usize; b.len() + 1];
    let mut curr = vec![0usize; b.len() + 1];
    for &line_a in a {
        for (j, &line_b) in b.iter().enumerate() {
            curr[j + 1] = if line_a == line_b {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
        curr.fill(0);
    }
    prev[b.len()]
}

fn multiset_overlap(a: &[&str], b: &[&str]) -> usize {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &line in a {
        *counts.entry(line).or_insert(0) += 1;
    }
    let mut common = 0;
    for &line in b {
        if let Some(count) = counts.get_mut(line)
            && *count > 0
        {
            *count -= 1;
            common += 1;
        }
    }
    common
}

#[cfg(test)]
mod tests {
    use super::count_line_diff;

    #[test]
    fn counts_exact_added_and_removed_lines() {
        let old = [
            "fn a() {",
            "    let x = 1;",
            "    let y = 2;",
            "    x + y",
            "}",
        ];
        let new = [
            "fn a() {",
            "    let x = 10;",
            "    let z = 3;",
            "    let w = 4;",
            "    x + z + w",
            "}",
        ];
        assert_eq!(count_line_diff(&old, &new), (4, 3));
        assert_eq!(count_line_diff(&old, &old), (0, 0));
    }
}
