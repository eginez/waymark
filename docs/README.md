# Waymark Documentation

Documentation is organized using the [Diátaxis](https://diataxis.fr/) framework:

| Quadrant | Purpose | Location |
| --- | --- | --- |
| **Tutorials** | Learning-oriented, hands-on lessons | *(added once CLI is runnable)* |
| **How-to Guides** | Goal-oriented recipes for specific tasks | *(added once CLI is runnable)* |
| **Reference** | Accurate, structured technical specifications | [`reference/`](reference/) |
| **Explanation** | Concepts, architecture, rationale, and decisions | [`explanation/`](explanation/) |

## Reference

- [v0 `git waymark diff` Specification](reference/cli-diff-v0.md) — Inputs, flags, symbol classifications, file scope, and output format.

## Explanation

- [Purpose & Goals](explanation/purpose.md) — The problem `waymark` solves and its core thesis.
- [Architecture Overview](explanation/architecture.md) — Long-term architectural direction (subject to refinement as decisions are made).
- **Decisions:**
  - [0001: v0 MVP Scope](explanation/decisions/0001-v0-mvp-scope.md) — Focusing v0 on symbol-level semantic diff and noise collapse.
  - [0002: Semantic Extraction & First Target Language](explanation/decisions/0002-semantic-extraction.md) — Embedded Tree-sitter, Rust-first extractor, normalized-AST hashing, and import handling.
  - [0003: Storage, Relate Lifecycle, and Git Access](explanation/decisions/0003-storage-and-git-access.md) — Local `.git/waymark/graph.rl`, explicit `init`/`query`, initial `:Commit`/`:Blob`/`:Symbol` schema, and `git` CLI behind a trait.
