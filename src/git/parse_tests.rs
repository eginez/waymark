use crate::domain::{ChangedFile, FileStatus};
use crate::git::cli_store::dedup_shas;
use crate::git::parse::{parse_cat_file_batch, parse_diff_raw_z};
use crate::git::range::{RangeSpec, split_range_spec};

const ZERO_SHA: &str = "0000000000000000000000000000000000000000";
const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

#[test]
fn split_range_spec_handles_all_forms() {
    assert_eq!(split_range_spec(None), RangeSpec::Default);
    assert_eq!(split_range_spec(Some("   ")), RangeSpec::Default);
    assert_eq!(
        split_range_spec(Some("abc123")),
        RangeSpec::Single { rev: "abc123" }
    );
    assert_eq!(
        split_range_spec(Some("main..HEAD")),
        RangeSpec::TwoDot {
            base: "main",
            head: "HEAD",
            display: "main..HEAD",
        }
    );
    assert_eq!(
        split_range_spec(Some("main..")),
        RangeSpec::TwoDot {
            base: "main",
            head: "HEAD",
            display: "main..",
        }
    );
    assert_eq!(
        split_range_spec(Some("main...feature")),
        RangeSpec::ThreeDot {
            left: "main",
            right: "feature",
            display: "main...feature",
        }
    );
}

#[test]
fn dedup_shas_preserves_order_and_removes_duplicates() {
    let input = vec![
        SHA_A.to_string(),
        SHA_B.to_string(),
        SHA_A.to_string(),
        SHA_B.to_string(),
    ];
    assert_eq!(dedup_shas(&input), vec![SHA_A, SHA_B]);
    assert!(dedup_shas(&[]).is_empty());
}

#[test]
fn parse_diff_raw_z_handles_empty_output() {
    let files = parse_diff_raw_z(b"").expect("empty diff should succeed");
    assert!(files.is_empty());
}

#[test]
fn parse_diff_raw_z_parses_added_modified_deleted_renamed() {
    let raw = format!(
        ":000000 100644 {ZERO_SHA} {SHA_A} A\0src/added.rs\0\
         :100644 100644 {SHA_A} {SHA_B} M\0src/mod.rs\0\
         :100644 000000 {SHA_B} {ZERO_SHA} D\0src/del.rs\0\
         :100644 100644 {SHA_A} {SHA_B} R095\0src/old name.rs\0src/new name.rs\0"
    );

    let files = parse_diff_raw_z(raw.as_bytes()).expect("valid diff output");
    assert_eq!(
        files,
        vec![
            ChangedFile {
                status: FileStatus::Added,
                old_path: None,
                new_path: Some("src/added.rs".to_string()),
                old_blob_sha: None,
                new_blob_sha: Some(SHA_A.to_string()),
            },
            ChangedFile {
                status: FileStatus::Modified,
                old_path: Some("src/mod.rs".to_string()),
                new_path: Some("src/mod.rs".to_string()),
                old_blob_sha: Some(SHA_A.to_string()),
                new_blob_sha: Some(SHA_B.to_string()),
            },
            ChangedFile {
                status: FileStatus::Deleted,
                old_path: Some("src/del.rs".to_string()),
                new_path: None,
                old_blob_sha: Some(SHA_B.to_string()),
                new_blob_sha: None,
            },
            ChangedFile {
                status: FileStatus::Renamed,
                old_path: Some("src/old name.rs".to_string()),
                new_path: Some("src/new name.rs".to_string()),
                old_blob_sha: Some(SHA_A.to_string()),
                new_blob_sha: Some(SHA_B.to_string()),
            },
        ]
    );
}

#[test]
fn gitlinks_do_not_have_blob_shas() {
    let raw = format!(":160000 160000 {SHA_A} {SHA_B} M\0vendor\0");
    let files = parse_diff_raw_z(raw.as_bytes()).expect("valid gitlink diff");
    assert_eq!(files[0].status, FileStatus::Modified);
    assert_eq!(files[0].old_blob_sha, None);
    assert_eq!(files[0].new_blob_sha, None);
}

#[test]
fn parse_diff_raw_z_rejects_malformed_input() {
    assert!(parse_diff_raw_z(b"not-a-header\0path\0").is_err());
    assert!(parse_diff_raw_z(b":100644 100644\0path\0").is_err());
    assert!(parse_diff_raw_z(format!(":100644 100644 {SHA_A} {SHA_B} M").as_bytes()).is_err());
    assert!(
        parse_diff_raw_z(format!(":100644 100644 {SHA_A} {SHA_B} X\0a.rs\0").as_bytes()).is_err()
    );
}

#[test]
fn parse_cat_file_batch_parses_multiple_blobs_including_binary() {
    let mut raw = Vec::new();
    raw.extend_from_slice(format!("{SHA_A} blob 12\nhello\nworld\n\n").as_bytes());
    let bin = [0u8, b'\n', 255u8, b'x'];
    raw.extend_from_slice(format!("{SHA_B} blob {}\n", bin.len()).as_bytes());
    raw.extend_from_slice(&bin);
    raw.push(b'\n');

    let blobs = parse_cat_file_batch(&raw).expect("valid cat-file output");
    assert_eq!(blobs.len(), 2);
    assert_eq!(blobs[SHA_A], b"hello\nworld\n");
    assert_eq!(blobs[SHA_B], bin);
}

#[test]
fn parse_cat_file_batch_rejects_missing_or_truncated() {
    assert!(parse_cat_file_batch(format!("{SHA_A} missing\n").as_bytes()).is_err());
    assert!(parse_cat_file_batch(format!("{SHA_A} blob 10\nshort").as_bytes()).is_err());
    assert!(parse_cat_file_batch(b"no-newline-header").is_err());
}
