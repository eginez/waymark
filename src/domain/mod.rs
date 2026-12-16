use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust,
    Go,
}

impl Language {
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let ext = Path::new(path).extension()?.to_str()?;
        match ext {
            "rs" => Some(Self::Rust),
            "go" => Some(Self::Go),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Go => "go",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "rust" => Some(Self::Rust),
            "go" => Some(Self::Go),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Struct,
    Enum,
    Trait,
    TypeAlias,
    Const,
    Static,
    Import,
}

impl SymbolKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::Method => "method",
            Self::Struct => "struct",
            Self::Enum => "enum",
            Self::Trait => "trait",
            Self::TypeAlias => "type",
            Self::Const => "const",
            Self::Static => "static",
            Self::Import => "use",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "fn" | "function" => Some(Self::Function),
            "method" => Some(Self::Method),
            "struct" => Some(Self::Struct),
            "enum" => Some(Self::Enum),
            "trait" => Some(Self::Trait),
            "type" | "type_alias" => Some(Self::TypeAlias),
            "const" => Some(Self::Const),
            "static" => Some(Self::Static),
            "use" | "import" => Some(Self::Import),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_import(self) -> bool {
        matches!(self, Self::Import)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub symbol_id: String,
    pub kind: SymbolKind,
    pub qualified_name: String,
    pub signature_text: String,
    pub signature_hash: String,
    pub body_hash: String,
    pub raw_hash: String,
    pub span: Span,
}

impl Symbol {
    #[must_use]
    pub fn is_exported(&self, language: Language) -> bool {
        match language {
            Language::Rust => self.signature_text.strip_prefix("pub").is_some_and(|rest| {
                rest.starts_with(char::is_whitespace) && !rest.trim_start().starts_with('(')
            }),
            Language::Go => {
                !self.kind.is_import()
                    && self
                        .qualified_name
                        .rsplit("::")
                        .next()
                        .and_then(|name| name.chars().next())
                        .is_some_and(char::is_uppercase)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSymbols {
    pub blob_sha: String,
    pub path: String,
    pub language: Language,
    pub symbols: Vec<Symbol>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionRange {
    pub base: String,
    pub head: String,
    pub display: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    pub status: FileStatus,
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub old_blob_sha: Option<String>,
    pub new_blob_sha: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeKind {
    SignatureChanged,
    LogicChanged,
    Added,
    Removed,
    Moved,
    Renamed,
    Cosmetic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureChange {
    pub kind: SymbolKind,
    pub qualified_name: String,
    pub path: String,
    pub line: u32,
    pub lines_added: u32,
    pub lines_removed: u32,
    pub old_signature: String,
    pub new_signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolChange {
    pub kind: SymbolKind,
    pub qualified_name: String,
    pub path: String,
    pub line: u32,
    pub lines_added: u32,
    pub lines_removed: u32,
    pub change: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoiseItem {
    pub kind: SymbolKind,
    pub qualified_name: String,
    pub old_name: Option<String>,
    pub old_path: Option<String>,
    pub new_path: String,
    pub line: u32,
    pub change: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportChange {
    pub path: String,
    pub line: u32,
    pub import_path: String,
    pub added: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffReport {
    pub range: String,
    pub code_files_touched: usize,
    pub symbols_touched: usize,
    pub signature_changes: Vec<SignatureChange>,
    pub logic_changes: Vec<SymbolChange>,
    pub added_removed: Vec<SymbolChange>,
    pub imports: Vec<ImportChange>,
    pub noise: Vec<NoiseItem>,
    pub unsupported_files: usize,
    #[serde(default)]
    pub generated_files: Vec<String>,
    #[serde(default)]
    pub added_files: BTreeSet<String>,
}

impl DiffReport {
    #[must_use]
    pub fn moved_renamed_count(&self) -> usize {
        self.noise
            .iter()
            .filter(|item| matches!(item.change, ChangeKind::Moved | ChangeKind::Renamed))
            .count()
    }

    #[must_use]
    pub fn cosmetic_count(&self) -> usize {
        self.noise
            .iter()
            .filter(|item| item.change == ChangeKind::Cosmetic)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_round_trips() {
        assert_eq!(Language::from_path("src/main.rs"), Some(Language::Rust));
        assert_eq!(Language::from_path("README.md"), None);
        assert_eq!(
            Language::parse(Language::Rust.as_str()),
            Some(Language::Rust)
        );
        assert_eq!(Language::parse("unknown"), None);
    }

    #[test]
    fn symbol_kind_round_trips() {
        let all = [
            SymbolKind::Function,
            SymbolKind::Method,
            SymbolKind::Struct,
            SymbolKind::Enum,
            SymbolKind::Trait,
            SymbolKind::TypeAlias,
            SymbolKind::Const,
            SymbolKind::Static,
            SymbolKind::Import,
        ];
        for kind in all {
            assert_eq!(SymbolKind::parse(kind.as_str()), Some(kind));
        }
        assert!(SymbolKind::Import.is_import());
        assert!(!SymbolKind::Function.is_import());
        assert_eq!(SymbolKind::parse("nope"), None);
    }

    #[test]
    fn diff_report_counts_noise_categories() {
        let report = DiffReport {
            range: "main..HEAD".to_string(),
            code_files_touched: 1,
            symbols_touched: 3,
            signature_changes: Vec::new(),
            logic_changes: Vec::new(),
            added_removed: Vec::new(),
            imports: Vec::new(),
            noise: vec![
                NoiseItem {
                    kind: SymbolKind::Function,
                    qualified_name: "a".to_string(),
                    old_name: None,
                    old_path: Some("src/old.rs".to_string()),
                    new_path: "src/new.rs".to_string(),
                    line: 10,
                    change: ChangeKind::Moved,
                },
                NoiseItem {
                    kind: SymbolKind::Function,
                    qualified_name: "b_new".to_string(),
                    old_name: Some("b_old".to_string()),
                    old_path: Some("src/lib.rs".to_string()),
                    new_path: "src/lib.rs".to_string(),
                    line: 20,
                    change: ChangeKind::Renamed,
                },
                NoiseItem {
                    kind: SymbolKind::Function,
                    qualified_name: "c".to_string(),
                    old_name: None,
                    old_path: None,
                    new_path: "src/lib.rs".to_string(),
                    line: 30,
                    change: ChangeKind::Cosmetic,
                },
            ],
            unsupported_files: 2,
            generated_files: Vec::new(),
            added_files: BTreeSet::new(),
        };

        assert_eq!(report.moved_renamed_count(), 2);
        assert_eq!(report.cosmetic_count(), 1);
    }
}
