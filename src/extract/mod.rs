mod go;
pub mod hash;
mod rust;
mod rust_scope;
mod rust_use;
mod syntax;
#[cfg(test)]
mod tests;

use crate::domain::{BlobSymbols, Language};
use crate::error::Result;

pub use go::GoExtractor;
pub use hash::{hash_bytes, hash_normalized_node, hash_normalized_slice};
pub use rust::RustExtractor;

/// Language-specific extractor that parses raw Git blob bytes into normalized symbols.
pub trait LanguageExtractor {
    fn language(&self) -> Language;
    fn extract(&self, blob_sha: &str, path: &str, source: &[u8]) -> Result<BlobSymbols>;
}

/// Returns the registered extractor for the given language.
#[must_use]
pub fn extractor_for(lang: Language) -> Box<dyn LanguageExtractor> {
    match lang {
        Language::Rust => Box::new(RustExtractor),
        Language::Go => Box::new(GoExtractor),
    }
}
