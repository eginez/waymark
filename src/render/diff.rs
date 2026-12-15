use std::fmt::Write as _;

use crate::domain::{
    ChangeKind, DiffReport, ImportChange, NoiseItem, SignatureChange, SymbolChange,
};

/// Renders a [`DiffReport`] into an attention-tiered terminal summary.
#[must_use]
pub fn render_diff_terminal(report: &DiffReport, show_noise: bool) -> String {
    let mut sections = Vec::new();
    let file_word = if report.code_files_touched == 1 {
        "code file"
    } else {
        "code files"
    };
    let sym_word = if report.symbols_touched == 1 {
        "symbol"
    } else {
        "symbols"
    };
    sections.push(format!(
        "waymark diff {} ({} {file_word}, {} {sym_word} touched)",
        report.range, report.code_files_touched, report.symbols_touched
    ));

    if report.symbols_touched == 0 && report.unsupported_files == 0 {
        sections.push("No changes.".to_string());
        return sections.join("\n\n");
    }

    push_if_some(
        &mut sections,
        render_section(
            "SIGNATURE CHANGES",
            &report.signature_changes,
            format_signature,
        ),
    );
    push_if_some(
        &mut sections,
        render_section("LOGIC CHANGES", &report.logic_changes, format_logic),
    );
    push_if_some(
        &mut sections,
        render_section(
            "ADDED / REMOVED",
            &report.added_removed,
            format_added_removed,
        ),
    );
    push_if_some(
        &mut sections,
        render_section("IMPORTS", &report.imports, format_import),
    );
    push_if_some(&mut sections, render_noise(report, show_noise));

    sections.join("\n\n")
}

fn push_if_some(sections: &mut Vec<String>, section: Option<String>) {
    if let Some(text) = section {
        sections.push(text);
    }
}

fn render_section<T>(title: &str, items: &[T], format_item: fn(&T) -> String) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let mut out = format!("{title} ({})", items.len());
    for item in items {
        out.push('\n');
        out.push_str(&format_item(item));
    }
    Some(out)
}

fn format_signature(item: &SignatureChange) -> String {
    format!(
        "  {} {}  {}:{}\n    - {}\n    + {}",
        item.kind.as_str(),
        item.qualified_name,
        item.path,
        item.line,
        item.old_signature,
        item.new_signature,
    )
}

fn format_logic(item: &SymbolChange) -> String {
    format!(
        "  {} {}  {}:{}",
        item.kind.as_str(),
        item.qualified_name,
        item.path,
        item.line,
    )
}

fn format_added_removed(item: &SymbolChange) -> String {
    let prefix = if item.change == ChangeKind::Added {
        "+"
    } else {
        "-"
    };
    format!(
        "  {prefix} {} {}  {}:{}",
        item.kind.as_str(),
        item.qualified_name,
        item.path,
        item.line,
    )
}

fn format_import(item: &ImportChange) -> String {
    let prefix = if item.added { "+" } else { "-" };
    format!(
        "  {prefix} {}  {}:{}",
        item.import_path, item.path, item.line,
    )
}

fn render_noise(report: &DiffReport, show_noise: bool) -> Option<String> {
    if report.noise.is_empty() && report.unsupported_files == 0 {
        return None;
    }

    let mut out = if !report.noise.is_empty() && !show_noise {
        format!(
            "COLLAPSED NOISE ({} symbols — pass --show-noise to expand)",
            report.noise.len()
        )
    } else {
        format!("COLLAPSED NOISE ({} symbols)", report.noise.len())
    };

    if !report.noise.is_empty() {
        let _ = write!(
            out,
            "\n  {} moved/renamed · {} cosmetic/formatting",
            report.moved_renamed_count(),
            report.cosmetic_count(),
        );
    }

    if show_noise {
        for item in &report.noise {
            out.push('\n');
            out.push_str(&format_noise_item(item));
        }
    }

    if report.unsupported_files > 0 {
        let _ = write!(
            out,
            "\n  + {} non-code / unsupported files",
            report.unsupported_files
        );
    }

    Some(out)
}

fn format_noise_item(item: &NoiseItem) -> String {
    let kind = item.kind.as_str();
    match item.change {
        ChangeKind::Moved => format_moved_item(kind, item),
        ChangeKind::Renamed => {
            if let Some(old_name) = &item.old_name {
                format!(
                    "  [renamed] {kind} {old_name} -> {}  {}:{}",
                    item.qualified_name, item.new_path, item.line
                )
            } else {
                format!(
                    "  [renamed] {kind} {}  {}:{}",
                    item.qualified_name, item.new_path, item.line
                )
            }
        }
        _ => format!(
            "  [cosmetic] {kind} {}  {}:{}",
            item.qualified_name, item.new_path, item.line
        ),
    }
}

fn format_moved_item(kind: &str, item: &NoiseItem) -> String {
    let name_part = match &item.old_name {
        Some(old_name) => format!("{old_name} -> {}", item.qualified_name),
        None => item.qualified_name.clone(),
    };
    match &item.old_path {
        Some(old_path) => format!(
            "  [moved] {kind} {name_part}  {old_path} -> {}:{}",
            item.new_path, item.line
        ),
        None => format!(
            "  [moved] {kind} {name_part}  {}:{}",
            item.new_path, item.line
        ),
    }
}
