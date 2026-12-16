# waymark

**`git waymark`** gives humans a **higher-level, accurate view of the changes in a commit** so attention goes where it is needed.

It is a deterministic, zero-token Rust CLI that pairs Git history with code semantics inside an embedded **[Relate](https://github.com/relatedb/relate)** graph database—mapping code across **time and place** without requiring an LLM or external infrastructure.

## What It Does

- **High-signal semantic diffs (`git waymark diff`):** Collapses mechanical noise (formatting, pure moves/renames, caller ripples) and surfaces breaking API changes, transitive blast radius, scope-creep clusters, and a risk-ordered review plan.
- **Function-level flow analysis:** Lazily extracts compact control-flow graphs on changed functions and links them to the repo-wide call graph to flag bypassed guards, swallowed errors, and hidden transitive I/O inside loops (even several hops away in untouched files).
- **Function lineage (`git waymark log`):** Tracks how functions move, rename, split, and change behavior across commits, with terminal and Mermaid diagram output.
- **Zero-infrastructure sync:** Stores immutable, SHA-keyed per-commit index deltas under a custom Git ref (`refs/waymark/index`) so indexes sync with `git push`/`git pull` and merge conflict-free into `.git/waymark/graph.rl`.

## Install

```bash
curl -fsSL https://github.com/eginez/waymark/releases/latest/download/install.sh | sh
```

Or install from source with Cargo:

```bash
cargo install --git https://github.com/eginez/waymark --locked
```

Both install `waymark` and `git-waymark` (so `git waymark ...` works natively).

## Examples

### Semantic diff of a branch or PR (zero setup)

```bash
git waymark diff main..HEAD
```

```text
waymark diff main..HEAD (12 code files, 48 symbols touched)

────────────────────────────────────────────────────────────
src/auth.rs
  signatures:
    fn auth::verify_token
      - pub fn verify_token(token: &str) -> Result<Claims>
      + pub fn verify_token(token: &str, strict: bool) -> Result<Claims>
  logic:
    fn auth::refresh_session  +5 -3
  added / removed:
    - fn auth::legacy_verify  -9
  imports:
    - crate::auth::legacy::LegacyClaims

────────────────────────────────────────────────────────────
src/billing.rs
  logic:
    fn billing::charge_card  +4 -2
  added / removed:
    + fn billing::retry_with_backoff  +12
  imports:
    + crate::retry::Backoff

COLLAPSED NOISE (41 symbols — pass --show-noise to expand)
  14 moved/renamed · 27 cosmetic/formatting
  + 5 non-code / unsupported files
```

Files are ordered by highest attention tier first (`signatures` → `logic` → `added / removed` → `imports`). In a terminal, changed spans in signatures are highlighted inline (`--color auto|always|never`).

### Diff another repository on demand

```bash
git waymark -C ../other-repo diff HEAD~10..main
```

### Expand collapsed noise or emit JSON

```bash
git waymark diff main..HEAD --show-noise
git waymark diff main..HEAD --json
```

### Persist locally and query with Cypher

```bash
git waymark init
git waymark diff main..HEAD
git waymark query "MATCH (b:Blob)-[:CONTAINS]->(s:Symbol) RETURN s.kind AS kind, count(s) AS symbols"
```

```text
kind   | symbols
-------+--------
fn     | 42
struct | 8
use    | 31
```

## CLI (v0)

```bash
git waymark diff [base..head]           # on-demand semantic diff (no init required)
git waymark diff --show-noise           # list collapsed symbols and generated files
git waymark diff --exports-only        # hide private symbols in newly added files
git waymark diff --json                 # deterministic JSON output
git waymark -C <path> diff [base..head] # diff another repository on demand
git waymark init                        # persist local Relate graph at .git/waymark/graph.rl
git waymark query "<cypher>"            # run Cypher queries against the local graph
```

## Documentation

Organized using [Diátaxis](https://diataxis.fr/) — see [docs/README.md](docs/README.md):

- [Purpose & Goals](docs/explanation/purpose.md)
- [Architecture Overview](docs/explanation/architecture.md)
- [v0 `git waymark diff` Specification](docs/reference/cli-diff-v0.md)
- [Decision 0001: v0 MVP Scope](docs/explanation/decisions/0001-v0-mvp-scope.md)
- [Decision 0002: Semantic Extraction & First Target Language](docs/explanation/decisions/0002-semantic-extraction.md)
- [Decision 0003: Storage, Relate Lifecycle, and Git Access](docs/explanation/decisions/0003-storage-and-git-access.md)

## Development

> **Status:** `v0.1.0` — Rust and Go symbol-level semantic diff, noise collapse, embedded Relate graph, and Cypher queries.

```bash
cargo fmt --check
cargo check --all-targets
cargo test
cargo clippy --all-targets -- -D warnings
rustqual --format ai
```
