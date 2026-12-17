//! Pure ANSI styling and inline signature diff highlighting.

use crate::diff::common_line_edges;

const RESET: &str = "\x1b[0m";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Palette {
    pub(crate) enabled: bool,
}

impl Palette {
    pub(crate) const fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub(crate) fn bold(self, text: &str) -> String {
        self.wrap("1", text)
    }

    pub(crate) fn dim(self, text: &str) -> String {
        self.wrap("2", text)
    }

    pub(crate) fn bold_cyan(self, text: &str) -> String {
        self.wrap("1;36", text)
    }

    pub(crate) fn red(self, text: &str) -> String {
        self.wrap("31", text)
    }

    pub(crate) fn green(self, text: &str) -> String {
        self.wrap("32", text)
    }

    pub(crate) fn del_highlight(self, text: &str) -> String {
        self.wrap("1;31;48;5;52", text)
    }

    pub(crate) fn add_highlight(self, text: &str) -> String {
        self.wrap("1;32;48;5;22", text)
    }

    fn wrap(self, code: &str, text: &str) -> String {
        if !self.enabled || text.is_empty() {
            text.to_string()
        } else {
            format!("\x1b[{code}m{text}{RESET}")
        }
    }
}

/// Formats `- old` and `+ new` signature lines, highlighting only the changed span when color is enabled.
pub(crate) fn format_signature_lines(old: &str, new: &str, palette: Palette) -> (String, String) {
    if !palette.enabled {
        return (format!("      - {old}"), format!("      + {new}"));
    }

    let (prefix_bytes, suffix_bytes) = changed_span_bounds(old, new);
    let old_mid = &old[prefix_bytes..old.len() - suffix_bytes];
    let new_mid = &new[prefix_bytes..new.len() - suffix_bytes];
    let prefix = &old[..prefix_bytes];
    let old_suffix = &old[old.len() - suffix_bytes..];
    let new_suffix = &new[new.len() - suffix_bytes..];

    let old_line = format!(
        "      {} {}{}{}",
        palette.red("-"),
        palette.dim(prefix),
        palette.del_highlight(old_mid),
        palette.dim(old_suffix),
    );
    let new_line = format!(
        "      {} {}{}{}",
        palette.green("+"),
        palette.dim(prefix),
        palette.add_highlight(new_mid),
        palette.dim(new_suffix),
    );
    (old_line, new_line)
}

pub(crate) fn format_block_signature(old: &str, new: &str, palette: Palette) -> String {
    let old: Vec<_> = old.split('\n').collect();
    let new: Vec<_> = new.split('\n').collect();
    let mut lines = Vec::new();
    for run in line_diff(&old, &new).chunk_by(|a, b| a.0 == b.0) {
        if let [(LineChange::Equal, first), middle @ .., (_, last)] = run
            && middle.len() > 1
        {
            lines.push(LineChange::Equal.format(first, palette));
            lines.push(format!(
                "      {}",
                palette.dim(&format!("... ({} unchanged)", middle.len()))
            ));
            lines.push(LineChange::Equal.format(last, palette));
        } else {
            lines.extend(
                run.iter()
                    .map(|&(change, line)| change.format(line, palette)),
            );
        }
    }
    lines.join("\n")
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum LineChange {
    Equal,
    Remove,
    Add,
}

impl LineChange {
    fn format(self, line: &str, palette: Palette) -> String {
        let text = match self {
            Self::Equal => format!("  {}", palette.dim(line)),
            Self::Remove => palette.red(&format!("- {line}")),
            Self::Add => palette.green(&format!("+ {line}")),
        };
        format!("      {text}")
    }
}

fn line_diff<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(LineChange, &'a str)> {
    let (prefix, suffix) = common_line_edges(old, new);
    let (start, rest) = old.split_at(prefix);
    let (old, end) = rest.split_at(rest.len() - suffix);
    let new = &new[prefix..new.len() - suffix];
    let lcs = lcs_lengths(old, new);
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    lines.extend(start.iter().map(|&line| (LineChange::Equal, line)));
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            lines.push((LineChange::Equal, old[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            lines.push((LineChange::Remove, old[i]));
            i += 1;
        } else {
            lines.push((LineChange::Add, new[j]));
            j += 1;
        }
    }
    lines.extend(old[i..].iter().map(|&line| (LineChange::Remove, line)));
    lines.extend(new[j..].iter().map(|&line| (LineChange::Add, line)));
    lines.extend(end.iter().map(|&line| (LineChange::Equal, line)));
    lines
}

fn lcs_lengths(old: &[&str], new: &[&str]) -> Vec<Vec<usize>> {
    let mut lengths = vec![vec![0; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lengths[i][j] = if old[i] == new[j] {
                1 + lengths[i + 1][j + 1]
            } else {
                lengths[i + 1][j].max(lengths[i][j + 1])
            };
        }
    }
    lengths
}

fn changed_span_bounds(old: &str, new: &str) -> (usize, usize) {
    let mut prefix = common_prefix_bytes(old, new);
    let mut suffix = common_suffix_bytes(&old[prefix..], &new[prefix..]);

    prefix = snap_prefix_to_token(old, prefix);
    suffix = snap_suffix_to_token(old, new, prefix, suffix);
    (prefix, suffix)
}

fn common_prefix_bytes(a: &str, b: &str) -> usize {
    let mut len = 0;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca != cb {
            break;
        }
        len += ca.len_utf8();
    }
    len
}

fn common_suffix_bytes(a: &str, b: &str) -> usize {
    let mut len = 0;
    for (ca, cb) in a.chars().rev().zip(b.chars().rev()) {
        if ca != cb {
            break;
        }
        len += ca.len_utf8();
    }
    len
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn snap_prefix_to_token(text: &str, mut prefix: usize) -> usize {
    while prefix > 0 {
        let prev = text[..prefix].chars().next_back();
        let next = text[prefix..].chars().next();
        match (prev, next) {
            (Some(p), Some(n)) if is_word_char(p) && is_word_char(n) => {
                prefix -= p.len_utf8();
            }
            _ => break,
        }
    }
    prefix
}

fn snap_suffix_to_token(old: &str, new: &str, prefix: usize, mut suffix: usize) -> usize {
    while suffix > 0 {
        let old_start = old.len() - suffix;
        let new_start = new.len() - suffix;
        if old_start <= prefix || new_start <= prefix {
            break;
        }
        let prev = old[..old_start].chars().next_back();
        let next = old[old_start..].chars().next();
        match (prev, next) {
            (Some(p), Some(n)) if is_word_char(p) && is_word_char(n) => {
                suffix -= n.len_utf8();
            }
            _ => break,
        }
    }
    suffix
}
