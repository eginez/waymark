//! Pure partitioning of Git changed files into supported code blobs and unsupported counts.

use crate::domain::{ChangedFile, Language};

pub(crate) struct BlobRef {
    pub(crate) path: String,
    pub(crate) blob_sha: String,
    pub(crate) language: Language,
}

pub(crate) struct PartitionedFiles {
    pub(crate) code_files_touched: usize,
    pub(crate) unsupported_files: usize,
    pub(crate) base_refs: Vec<BlobRef>,
    pub(crate) head_refs: Vec<BlobRef>,
}

pub(crate) fn partition_changed_files(files: &[ChangedFile]) -> PartitionedFiles {
    let mut code_files_touched = 0;
    let mut unsupported_files = 0;
    let mut base_refs = Vec::new();
    let mut head_refs = Vec::new();

    for file in files {
        let old_ref = make_blob_ref(file.old_path.as_deref(), file.old_blob_sha.as_deref());
        let new_ref = make_blob_ref(file.new_path.as_deref(), file.new_blob_sha.as_deref());
        if old_ref.is_none() && new_ref.is_none() {
            unsupported_files += 1;
            continue;
        }
        code_files_touched += 1;
        if let Some(r) = old_ref {
            base_refs.push(r);
        }
        if let Some(r) = new_ref {
            head_refs.push(r);
        }
    }

    PartitionedFiles {
        code_files_touched,
        unsupported_files,
        base_refs,
        head_refs,
    }
}

fn make_blob_ref(path: Option<&str>, sha: Option<&str>) -> Option<BlobRef> {
    let path = path?;
    let sha = sha?;
    let language = Language::from_path(path)?;
    Some(BlobRef {
        path: path.to_string(),
        blob_sha: sha.to_string(),
        language,
    })
}
