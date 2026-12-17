use crate::domain::{ChangeKind, DiffReport, SignatureChange, SymbolChange};
use crate::render::group::{FileGroup, collect_file_groups};
use crate::render::noise::{render_header, render_noise};
use crate::render::style::{Palette, format_block_signature, format_signature_lines};

const FILE_DIVIDER: &str = "────────────────────────────────────────────────────────────";

/// Renders a [`DiffReport`] grouped by file, prioritizing existing files and attention tier.
#[must_use]
pub fn render_diff_terminal(report: &DiffReport, show_noise: bool, use_color: bool) -> String {
    let palette = Palette::new(use_color);
    let mut sections = vec![render_header(report, palette)];

    if report.symbols_touched == 0
        && report.unsupported_files == 0
        && report.generated_files.is_empty()
    {
        sections.push(palette.dim("No changes."));
        return sections.join("\n\n");
    }

    for (path, group) in collect_file_groups(report) {
        sections.push(format_file_group(path, &group, palette));
    }

    if let Some(noise) = render_noise(report, show_noise, palette) {
        sections.push(noise);
    }

    sections.join("\n\n")
}

fn format_file_group(path: &str, group: &FileGroup<'_>, palette: Palette) -> String {
    let mut out = format!("{}\n{}", palette.dim(FILE_DIVIDER), palette.bold(path));
    push_subsection(
        &mut out,
        "signatures:",
        &group.signatures,
        palette,
        |item| format_signature(item, palette),
    );
    push_subsection(&mut out, "logic:", &group.logic, palette, |item| {
        format_logic(item, palette)
    });
    push_subsection(
        &mut out,
        "added / removed:",
        &group.added_removed,
        palette,
        |item| format_added_removed(item, palette),
    );
    push_subsection(&mut out, "imports:", &group.imports, palette, |item| {
        format_signed_line(item.added, &item.import_path, None, palette)
    });
    out
}

fn push_subsection<T, F>(
    out: &mut String,
    heading: &str,
    items: &[T],
    palette: Palette,
    format_item: F,
) where
    F: Fn(&T) -> String,
{
    if items.is_empty() {
        return;
    }
    out.push('\n');
    out.push_str(&format!("  {}", palette.bold_cyan(heading)));
    for item in items {
        out.push('\n');
        out.push_str(&format_item(item));
    }
}

fn format_line_delta(added: u32, removed: u32, palette: Palette) -> String {
    let mut parts = Vec::new();
    if added > 0 {
        parts.push(palette.green(&format!("+{added}")));
    }
    if removed > 0 {
        parts.push(palette.red(&format!("-{removed}")));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("  {}", parts.join(" "))
    }
}

fn format_signed_line(
    added: bool,
    label: &str,
    delta: Option<(u32, u32)>,
    palette: Palette,
) -> String {
    let body = format!("{} {label}", if added { "+" } else { "-" });
    let styled = if added {
        palette.green(&body)
    } else {
        palette.red(&body)
    };
    let suffix = delta
        .map(|(a, r)| format_line_delta(a, r, palette))
        .unwrap_or_default();
    format!("    {styled}{suffix}")
}

fn format_signature(item: &SignatureChange, palette: Palette) -> String {
    let kind = palette.dim(item.kind.as_str());
    let (old, new) = (&item.old_signature, &item.new_signature);
    let lines = if old.contains('\n') || new.contains('\n') {
        format_block_signature(old, new, palette)
    } else {
        let (old_line, new_line) = format_signature_lines(old, new, palette);
        format!("{old_line}\n{new_line}")
    };
    format!("    {kind} {}\n{lines}", item.qualified_name)
}

fn format_logic(item: &SymbolChange, palette: Palette) -> String {
    let kind = palette.dim(item.kind.as_str());
    let delta = format_line_delta(item.lines_added, item.lines_removed, palette);
    format!("    {kind} {}{delta}", item.qualified_name)
}

fn format_added_removed(item: &SymbolChange, palette: Palette) -> String {
    let label = format!("{} {}", item.kind.as_str(), item.qualified_name);
    format_signed_line(
        item.change == ChangeKind::Added,
        &label,
        Some((item.lines_added, item.lines_removed)),
        palette,
    )
}
