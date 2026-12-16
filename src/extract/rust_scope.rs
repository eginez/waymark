use crate::domain::SymbolKind;

/// Tracks nested module / impl / trait qualification prefixes during AST traversal.
#[derive(Clone)]
pub(crate) struct Scope {
    prefixes: Vec<String>,
    pub(crate) in_type_body: bool,
}

impl Scope {
    pub(crate) fn root() -> Self {
        Self {
            prefixes: Vec::new(),
            in_type_body: false,
        }
    }

    pub(crate) fn child_mod(&self, name: String) -> Self {
        let mut prefixes = self.prefixes.clone();
        prefixes.push(name);
        Self {
            prefixes,
            in_type_body: false,
        }
    }

    pub(crate) fn child_type(&self, name: String) -> Self {
        let mut prefixes = self.prefixes.clone();
        prefixes.push(name);
        Self {
            prefixes,
            in_type_body: true,
        }
    }

    pub(crate) fn qualify(&self, name: &str) -> String {
        if self.prefixes.is_empty() {
            name.to_string()
        } else {
            format!("{}::{name}", self.prefixes.join("::"))
        }
    }

    pub(crate) const fn function_kind(&self) -> SymbolKind {
        if self.in_type_body {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        }
    }
}
