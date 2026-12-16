use std::fmt::Write as _;

use crate::domain::{ChangeKind, DiffReport, NoiseItem};
use crate::render::style::Palette;

pub(crate) fn render_header(report: &DiffReport, palette: Palette) -> String {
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
    let title = palette.bold(&format!("waymark diff {}", report.range));
    let counts = palette.dim(&format!(
        "({} {file_word}, {} {sym_word} touched)",
        report.code_files_touched, report.symbols_touched
    ));
    format!("{title} {counts}")
}

pub(crate) fn render_noise(
    report: &DiffReport,
    show_noise: bool,
    palette: Palette,
) -> Option<String> {
    if report.noise.is_empty() && report.unsupported_files == 0 && report.generated_files.is_empty()
    {
        return None;
    }

    let mut out = noise_heading(report, show_noise);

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
        for path in &report.generated_files {
            let _ = write!(out, "\n  [generated] {path}");
        }
    }

    if report.unsupported_files > 0 {
        let _ = write!(
            out,
            "\n  + {} non-code / unsupported files",
            report.unsupported_files
        );
    }

    Some(palette.dim(&out))
}

fn noise_heading(report: &DiffReport, show_noise: bool) -> String {
    let generated_count = report.generated_files.len();
    let mut out = format!("COLLAPSED NOISE ({} symbols", report.noise.len());
    if generated_count > 0 {
        let _ = write!(out, " · {generated_count} generated");
    }
    if !show_noise && (!report.noise.is_empty() || generated_count > 0) {
        out.push_str(" — pass --show-noise to expand");
    }
    out.push(')');
    out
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
