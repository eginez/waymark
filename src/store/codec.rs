use std::collections::BTreeMap;
use std::sync::Arc;

use relate::{QueryResult as RelateResult, Value};

use crate::domain::{BlobSymbols, Language, Span, Symbol, SymbolKind};
use crate::error::{Result, WaymarkError};
use crate::store::QueryResult;

pub(crate) fn sha_params(blob_sha: &str) -> BTreeMap<String, Value> {
    BTreeMap::from([("blob_sha".to_string(), string_val(blob_sha))])
}

pub(crate) fn blob_params(blob: &BlobSymbols) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("blob_sha".to_string(), string_val(&blob.blob_sha)),
        ("language".to_string(), string_val(blob.language.as_str())),
    ])
}

pub(crate) fn symbol_params(blob_sha: &str, symbol: &Symbol) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("blob_sha".to_string(), string_val(blob_sha)),
        ("symbol_id".to_string(), string_val(&symbol.symbol_id)),
        ("kind".to_string(), string_val(symbol.kind.as_str())),
        (
            "qualified_name".to_string(),
            string_val(&symbol.qualified_name),
        ),
        (
            "signature_text".to_string(),
            string_val(&symbol.signature_text),
        ),
        (
            "signature_hash".to_string(),
            string_val(&symbol.signature_hash),
        ),
        ("body_hash".to_string(), string_val(&symbol.body_hash)),
        ("raw_hash".to_string(), string_val(&symbol.raw_hash)),
        (
            "start_line".to_string(),
            Value::Int(i64::from(symbol.span.start_line)),
        ),
        (
            "end_line".to_string(),
            Value::Int(i64::from(symbol.span.end_line)),
        ),
    ])
}

pub(crate) fn link_commit_blob_params(
    commit_sha: &str,
    path: &str,
    blob_sha: &str,
) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("commit_sha".to_string(), string_val(commit_sha)),
        ("path".to_string(), string_val(path)),
        ("blob_sha".to_string(), string_val(blob_sha)),
    ])
}

pub(crate) fn parse_blob_language(rows: &[Vec<Value>]) -> Result<Option<Language>> {
    let Some(first_row) = rows.first() else {
        return Ok(None);
    };
    let [language_val] = first_row.as_slice() else {
        return Err(WaymarkError::Store(format!(
            "expected single language column, got {}",
            first_row.len()
        )));
    };
    let language_name = expect_string(language_val, "language")?;
    let language = Language::parse(language_name)
        .ok_or_else(|| WaymarkError::Store(format!("unknown stored language: {language_name}")))?;
    Ok(Some(language))
}

pub(crate) fn parse_symbols(rows: &[Vec<Value>]) -> Result<Vec<Symbol>> {
    rows.iter().map(|row| parse_symbol_row(row)).collect()
}

pub(crate) fn convert_query_result(result: RelateResult) -> QueryResult {
    let rows = result
        .rows
        .iter()
        .map(|row| row.iter().map(format_value).collect())
        .collect();
    QueryResult {
        columns: result.header.columns,
        rows,
    }
}

fn parse_symbol_row(row: &[Value]) -> Result<Symbol> {
    let [
        symbol_id,
        kind,
        qualified_name,
        signature_text,
        signature_hash,
        body_hash,
        raw_hash,
        start_line,
        end_line,
    ] = row
    else {
        return Err(WaymarkError::Store(format!(
            "unexpected symbol row column count: {}",
            row.len()
        )));
    };

    let kind_str = expect_string(kind, "kind")?;
    let parsed_kind = SymbolKind::parse(kind_str)
        .ok_or_else(|| WaymarkError::Store(format!("unknown stored symbol kind: {kind_str}")))?;

    Ok(Symbol {
        symbol_id: expect_string(symbol_id, "symbol_id")?.to_string(),
        kind: parsed_kind,
        qualified_name: expect_string(qualified_name, "qualified_name")?.to_string(),
        signature_text: expect_string(signature_text, "signature_text")?.to_string(),
        signature_hash: expect_string(signature_hash, "signature_hash")?.to_string(),
        body_hash: expect_string(body_hash, "body_hash")?.to_string(),
        raw_hash: expect_string(raw_hash, "raw_hash")?.to_string(),
        span: Span {
            start_line: expect_u32(start_line, "start_line")?,
            end_line: expect_u32(end_line, "end_line")?,
        },
    })
}

fn string_val(value: &str) -> Value {
    Value::String(Arc::from(value))
}

fn expect_string<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    match value {
        Value::String(text) => Ok(text.as_ref()),
        other => Err(WaymarkError::Store(format!(
            "expected string for {field}, got {other}"
        ))),
    }
}

fn expect_u32(value: &Value, field: &str) -> Result<u32> {
    let Value::Int(raw) = value else {
        return Err(WaymarkError::Store(format!(
            "expected integer for {field}, got {value}"
        )));
    };
    u32::try_from(*raw).map_err(|_| WaymarkError::Store(format!("invalid u32 for {field}: {raw}")))
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Int(num) => num.to_string(),
        Value::Float(num) => num.to_string(),
        Value::String(text) => text.to_string(),
        other => other.to_string(),
    }
}
