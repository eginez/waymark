use crate::domain::{ChangedFile, FileStatus};
use crate::error::{Result, WaymarkError};

pub(crate) use super::batch::parse_cat_file_batch;

pub(crate) fn parse_diff_raw_z(output: &[u8]) -> Result<Vec<ChangedFile>> {
    if output.is_empty() {
        return Ok(Vec::new());
    }

    let mut fields = output.split(|&b| b == 0);
    let mut files = Vec::new();

    while let Some(header_bytes) = fields.next() {
        if header_bytes.is_empty() {
            continue;
        }
        files.push(parse_diff_entry(header_bytes, &mut fields)?);
    }

    Ok(files)
}

fn parse_diff_entry<'a>(
    header_bytes: &[u8],
    fields: &mut impl Iterator<Item = &'a [u8]>,
) -> Result<ChangedFile> {
    let header = parse_utf8(header_bytes, "diff header")?;
    let stripped = header
        .strip_prefix(':')
        .ok_or_else(|| WaymarkError::Git(format!("unexpected diff header: {header}")))?;

    let mut parts = stripped.split_ascii_whitespace();
    let old_mode = parts.next();
    let new_mode = parts.next();
    let (Some(old_sha), Some(new_sha), Some(status_raw)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return Err(WaymarkError::Git(format!(
            "malformed diff header: {header}"
        )));
    };

    let old_blob_sha = blob_sha(old_mode, old_sha);
    let new_blob_sha = blob_sha(new_mode, new_sha);
    let status_code = status_raw.as_bytes().first().copied().unwrap_or(0);

    build_changed_file(status_code, old_blob_sha, new_blob_sha, fields)
}

fn build_changed_file<'a>(
    status_code: u8,
    old_blob_sha: Option<String>,
    new_blob_sha: Option<String>,
    fields: &mut impl Iterator<Item = &'a [u8]>,
) -> Result<ChangedFile> {
    let (status, old_path, new_path, old_sha, new_sha) = match status_code {
        b'A' => (
            FileStatus::Added,
            None,
            Some(next_path(fields)?),
            None,
            new_blob_sha,
        ),
        b'D' => (
            FileStatus::Deleted,
            Some(next_path(fields)?),
            None,
            old_blob_sha,
            None,
        ),
        b'M' | b'T' => {
            let path = next_path(fields)?;
            (
                FileStatus::Modified,
                Some(path.clone()),
                Some(path),
                old_blob_sha,
                new_blob_sha,
            )
        }
        b'R' => {
            let old_path = next_path(fields)?;
            let new_path = next_path(fields)?;
            (
                FileStatus::Renamed,
                Some(old_path),
                Some(new_path),
                old_blob_sha,
                new_blob_sha,
            )
        }
        b'C' => {
            let _old_path = next_path(fields)?;
            let new_path = next_path(fields)?;
            (FileStatus::Added, None, Some(new_path), None, new_blob_sha)
        }
        other => {
            return Err(WaymarkError::Git(format!(
                "unsupported git diff status: {}",
                other as char
            )));
        }
    };

    Ok(ChangedFile {
        status,
        old_path,
        new_path,
        old_blob_sha: old_sha,
        new_blob_sha: new_sha,
    })
}

fn next_path<'a>(fields: &mut impl Iterator<Item = &'a [u8]>) -> Result<String> {
    let raw = fields
        .next()
        .ok_or_else(|| WaymarkError::Git("truncated git diff output: missing path".to_string()))?;
    Ok(parse_utf8(raw, "diff path")?.to_string())
}

fn blob_sha(mode: Option<&str>, sha: &str) -> Option<String> {
    // Gitlinks record submodule commits, which may not exist in this repository.
    if mode == Some("160000") || sha.is_empty() || sha.bytes().all(|b| b == b'0') {
        None
    } else {
        Some(sha.to_string())
    }
}

fn parse_utf8<'a>(bytes: &'a [u8], label: &str) -> Result<&'a str> {
    std::str::from_utf8(bytes)
        .map_err(|e| WaymarkError::Git(format!("invalid UTF-8 in {label}: {e}")))
}
