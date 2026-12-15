use crate::store::QueryResult;

/// Renders a [`QueryResult`] as an aligned plain-text table, or `(0 rows)` when empty.
#[must_use]
pub fn render_query_terminal(result: &QueryResult) -> String {
    if result.rows.is_empty() {
        return "(0 rows)".to_string();
    }

    let widths = column_widths(result);
    let mut lines = Vec::new();

    if !result.columns.is_empty() {
        lines.push(format_row(&result.columns, &widths));
        lines.push(format_separator(&widths));
    }

    for row in &result.rows {
        lines.push(format_row(row, &widths));
    }

    lines.join("\n")
}

fn column_widths(result: &QueryResult) -> Vec<usize> {
    let col_count = result
        .rows
        .iter()
        .map(Vec::len)
        .fold(result.columns.len(), usize::max);

    let mut widths = vec![0; col_count];
    update_widths(&mut widths, &result.columns);
    for row in &result.rows {
        update_widths(&mut widths, row);
    }
    widths
}

fn update_widths(widths: &mut [usize], cells: &[String]) {
    for (width, cell) in widths.iter_mut().zip(cells.iter()) {
        *width = (*width).max(cell.chars().count());
    }
}

fn format_row(cells: &[String], widths: &[usize]) -> String {
    let last_idx = widths.len().saturating_sub(1);
    let mut line = String::new();
    for (idx, &width) in widths.iter().enumerate() {
        let cell = cells.get(idx).map_or("", String::as_str);
        if idx < last_idx {
            let pad = width.saturating_sub(cell.chars().count());
            line.push_str(cell);
            for _ in 0..pad {
                line.push(' ');
            }
            line.push_str(" | ");
        } else {
            line.push_str(cell);
        }
    }
    line
}

fn format_separator(widths: &[usize]) -> String {
    widths
        .iter()
        .map(|&width| "-".repeat(width))
        .collect::<Vec<_>>()
        .join("-+-")
}
