use std::collections::HashMap;

use crate::error::{Result, WaymarkError};

pub(crate) fn parse_cat_file_batch(output: &[u8]) -> Result<HashMap<String, Vec<u8>>> {
    let mut blobs = HashMap::new();
    let mut pos = 0;

    while pos < output.len() {
        let (sha, data, next_pos) = parse_cat_file_entry(output, pos)?;
        blobs.insert(sha, data);
        pos = next_pos;
    }

    Ok(blobs)
}

fn parse_cat_file_entry(output: &[u8], start: usize) -> Result<(String, Vec<u8>, usize)> {
    let rest = &output[start..];
    let nl = rest
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| WaymarkError::Git("truncated cat-file header".to_string()))?;
    let header = std::str::from_utf8(&rest[..nl])
        .map_err(|e| WaymarkError::Git(format!("invalid UTF-8 in cat-file header: {e}")))?;
    let (sha, size) = parse_cat_file_header(header)?;

    let body_start = start + nl + 1;
    let body_end = body_start + size;
    if body_end > output.len() {
        return Err(WaymarkError::Git(format!(
            "truncated cat-file body for {sha}: expected {size} bytes"
        )));
    }

    let data = output[body_start..body_end].to_vec();
    let next_pos = if output.get(body_end) == Some(&b'\n') {
        body_end + 1
    } else {
        body_end
    };

    Ok((sha, data, next_pos))
}

fn parse_cat_file_header(header: &str) -> Result<(String, usize)> {
    let mut parts = header.split_ascii_whitespace();
    let sha = parts
        .next()
        .ok_or_else(|| WaymarkError::Git(format!("empty cat-file header: {header}")))?;
    let second = parts
        .next()
        .ok_or_else(|| WaymarkError::Git(format!("malformed cat-file header: {header}")))?;

    if second == "missing" {
        return Err(WaymarkError::Git(format!("missing git object: {sha}")));
    }

    let size_str = parts
        .next()
        .ok_or_else(|| WaymarkError::Git(format!("missing size in cat-file header: {header}")))?;
    let size = size_str
        .parse::<usize>()
        .map_err(|_| WaymarkError::Git(format!("invalid size in cat-file header: {header}")))?;

    Ok((sha.to_string(), size))
}
