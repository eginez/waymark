# Architecture Overview

## High-Level Components

1. **Embedded Graph Engine — Relate (`.git/waymark/graph.rl`)**
   - Local, materialized property graph stored inside `.git/waymark/` (automatically untracked and repo-scoped).
   - Provides sub-millisecond Cypher 25 queries (`SHORTEST`, multi-hop traversals), native vector/full-text indexes, and optional MCP access.

2. **Dolt-Inspired Sync Layer — Custom Git Ref (`refs/waymark/index`)**
   - Stores small, immutable, per-commit semantic delta bundles inside Git's object store, synced via refspec and Git hooks (`post-commit`, `pre-push`, `post-merge`).
   - **Conflict-free merges:** Never merge mutable `.rl` files directly. Every node and edge is deterministically keyed by Git SHAs and SCIP IDs (`commit_sha`, `blob_sha`, `scip_id`), so combining indexes across branches is a conflict-free set union.
   - **No repo bloat:** Only changed blobs are indexed per commit; unchanged files reuse their existing `blob_sha` facts.

3. **Two-Phase Indexing Pipeline**
   - **Phase 1 — Repo-Wide Inter-Procedural Graph (Git + LSP/SCIP):**
     - Indexes `:Commit`, `:Blob`, `:Symbol` (signatures, types, ranges), `[:CALLS]`, `[:REFERENCES]`, `[:IMPLEMENTS]`, `[:EVOLVED_TO]`, and `:Sink` tags (`DB`, `HTTP`, `FS`, `SHELL`).
     - Delivers breaking API diffs, transitive blast radius, scope-creep clustering, risk heatmaps, semantic merge hazards, and function lineage.
   - **Phase 2 — On-Demand Intra-Procedural HCFG (Tree-sitter):**
     - Runs lazily **only on functions whose body changed** in a diff.
     - Extracts a compact 5-node High-Level Control-Flow Graph (`Guard`, `Loop`, `Call`, `Write`, `Exit`) with `[:FLOW]` and `[:USES]` edges, plus a `cfg_hash` to distinguish pure refactors from behavioral changes.
     - Wires `:Flow:Call` nodes directly into Phase 1's `:Symbol` call graph to catch far-away transitive I/O inside loops, bypassed guards, and swallowed errors.

## Planned CLI Surface (`git waymark`)

- `git waymark init` — initialize `.git/waymark/graph.rl`, hooks, and `refs/waymark/*` refspec
- `git waymark index` — index or backfill commits into the local Relate graph
- `git waymark diff [base..head]` — deterministic semantic diff, risk heatmap, flow delta, and blast radius
- `git waymark log <symbol> [--mermaid]` — function lineage over time and place
- `git waymark query "<cypher>"` — direct Cypher 25 query access against the local graph
