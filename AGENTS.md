# AGENTS.md

**waymark** (`git waymark`) is a Rust CLI that gives humans a higher-level, accurate view of the changes in a commit so attention goes where it is needed. Read `docs/README.md`, `docs/explanation/purpose.md`, and `docs/explanation/architecture.md` before making architectural decisions.

## Guiding Principle

**Simplicity above all.** Always ask yourself *"can this be simpler?"* when designing or implementing a feature.

## Required Checks

Run before finishing any code change:

```bash
cargo fmt --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
rustqual --format ai
```

`rustqual` iteration flags: `--findings`, `--suggestions`, `--explain <RULE-ID|allow>`.

## Engineering Rules

- **Respect `rustqual.toml`:** Separate pure logic from I/O/orchestration (IOSP), keep functions/files small, keep Git transport, indexers, Relate storage, and CLI rendering cleanly separated, and avoid `qual:allow` suppressions unless strictly justified.
- **Immutable, deterministic facts:** Key all persisted graph nodes/edges by Git SHAs (`commit_sha`, `blob_sha`) and symbol IDs so branch index merges are conflict-free set unions.
- **Deterministic, zero-token core:** No LLM calls in the core indexing/diff pipeline; outputs (CLI, JSON, Mermaid) must be reproducible.
- **Keep docs in sync:** Update `docs/` when changing schemas, CLI subcommands, or architectural invariants.

## Task Tracking (`bd`)

Use **beads (`bd`)** for task tracking (`bd ready`, `bd show <id>`, `bd update <id> --claim`, `bd close <id>`). Run `bd prime` for full workflow context, and use `bd remember` for persistent project knowledge.
