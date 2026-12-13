# 0002: Semantic Extraction & First Target Language

- **Status:** Accepted
- **Date:** 2026-12-13

## Context

To deliver v0's symbol-level semantic diff and noise collapse ([0001-v0-mvp-scope.md](0001-v0-mvp-scope.md)), `waymark` must parse raw Git blobs into structured symbols, separate signature changes from body changes, ignore cosmetic edits, and detect moved/renamed symbols deterministically.

## Decision

1. **Extraction engine — Embedded Tree-sitter:**
   - Use `tree-sitter` and language grammar crates compiled directly into the Rust binary.
   - This preserves a single self-contained binary with zero external toolchains, sub-millisecond parsing on arbitrary historical Git blobs, and a clean path to future languages and Phase 2 control-flow graphs.
2. **First target language — Rust only in v0:**
   - Implement `tree-sitter-rust` first so we can dogfood `waymark` on its own repository.
   - Keep all diffing, hashing, classification, and rendering logic strictly language-agnostic behind a `LanguageExtractor` trait and shared `Symbol` IR.
3. **Symbol granularity (Rust v0):**
   - Extract: functions, methods (inside `impl` and `trait` blocks), structs, enums, traits, type aliases, constants/statics, and normalized `use`/import statements.
   - Skip in v0: local closures and inner anonymous expressions.
   - Present genuinely added/removed imports in a dedicated compact `IMPORTS` section; collapse import reordering and formatting as `cosmetic`.
4. **Classification & move/rename matching — Exact normalized-AST hashing:**
   - Walk each symbol's signature AST and body AST separately, stripping whitespace and comments, and compute deterministic `signature_hash` and `body_hash`.
   - Classification rules (highest tier wins):
     - Different `signature_hash` → `signature-changed`
     - Same `signature_hash`, different `body_hash` → `logic-changed`
     - Same `signature_hash` and `body_hash`, raw bytes differ → `cosmetic`
     - Unmatched removal + addition of the same symbol kind with identical `body_hash` → `moved` / `renamed`
   - Zero fuzzy heuristics in v0 so results remain 100% deterministic.

## Consequences

- **Zero setup friction:** Works on any Git commit without compiling the target repository or running an LSP.
- **No cross-file type resolution in v0:** Acceptable because v0 intentionally defers call graphs and blast radius; SCIP/LSP can be layered later without replacing Tree-sitter.
- **Moved-and-edited symbols:** Under exact `body_hash` matching, a symbol that is both moved and edited will appear as `removed` + `added` in v0 rather than `moved`; fuzzy matching can be evaluated later if real diffs warrant it.
