//! Terminal and JSON renderers for `DiffReport` and `QueryResult`.

mod diff;
mod group;
mod noise;
mod query;
mod style;

use crate::domain::DiffReport;
use crate::error::Result;
use crate::store::QueryResult;

pub use diff::render_diff_terminal;
pub use query::render_query_terminal;

/// Renders a [`DiffReport`] as deterministic, pretty-printed JSON.
///
/// # Errors
///
/// Returns [`crate::error::WaymarkError::Json`] if serialization fails.
pub fn render_diff_json(report: &DiffReport) -> Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

/// Renders a [`QueryResult`] as deterministic, pretty-printed JSON.
///
/// # Errors
///
/// Returns [`crate::error::WaymarkError::Json`] if serialization fails.
pub fn render_query_json(result: &QueryResult) -> Result<String> {
    Ok(serde_json::to_string_pretty(result)?)
}

#[cfg(test)]
mod tests;
