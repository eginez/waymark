# 0003: Storage, Relate Lifecycle, and Git Access

- **Status:** Accepted
- **Date:** 2026-12-13

## Context

`waymark` plans to use an embedded Relate property graph (`.git/waymark/graph.rl`) as its local queryable index and eventually share immutable deltas via Git custom refs (`refs/waymark/index`). For v0, we want to validate Relate's Rust integration early without taking on the complexity of Git hooks and multi-developer ref sync.

## Decision

1. **Local Relate graph in v0 (`.git/waymark/graph.rl`):**
   - Persist indexed facts locally in `.git/waymark/graph.rl` and reuse cached `blob_sha` facts across runs.
   - Defer `refs/waymark/index` sync and Git hooks (`post-commit`, `pre-push`, `post-merge`) until after v0.
2. **Explicit initialization for persistence, ephemeral fallback for `diff`:**
   - `git waymark init` explicitly creates `.git/waymark/graph.rl` (no surprise writes to `.git/`).
   - `git waymark diff` runs on demand using an ephemeral in-memory store when `.git/waymark/graph.rl` does not exist, and automatically uses the persistent Relate cache once initialized.
   - `git waymark query "<cypher>"` requires an initialized `.git/waymark/graph.rl`.
3. **Initial v0 graph schema:**
   - `:Commit { commit_sha }`
   - `:Blob { blob_sha, language }`
   - `:Symbol { blob_sha, symbol_id, kind, qualified_name, signature_text, signature_hash, body_hash, start_line, end_line }`
   - `(:Commit)-[:HAS_BLOB { path }]->(:Blob)`
   - `(:Blob)-[:CONTAINS]->(:Symbol)`
   - *Follow-up tracked in Beads:* Review and validate this schema thoroughly before expanding to call graphs and HCFG.
4. **Git access layer — `git` CLI behind a thin trait in v0:**
   - Read revisions, changed file lists, and blob contents via the `git` CLI (`rev-parse`, `diff --raw -z`, `cat-file --batch`) behind a small `GitStore` trait.
   - *Follow-up tracked in Beads:* Migrate the `GitStore` implementation to `git2` (`libgit2`) in a later milestone.

## Consequences

- **Early de-risking of Relate:** Validates the embedded Rust crate API, persistence model, and Cypher query ergonomics on a small, focused schema before adding call graphs.
- **Fast v0 builds & simple Git handling:** Shelling out to `git` avoids C build dependencies while keeping `GitStore` cleanly swappable to `git2` later.
- **Explicit local state:** Users opt in via `git waymark init`, and `.git/waymark/graph.rl` remains untracked and repo-scoped.
