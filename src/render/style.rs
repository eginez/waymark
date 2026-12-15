//! Pure ANSI styling and inline signature diff highlighting.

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
