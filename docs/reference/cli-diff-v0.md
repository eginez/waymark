# `git waymark diff` (v0 Specification)

Deterministic, symbol-level semantic diff and noise collapse for Git revision ranges.

## Synopsis

```text
git waymark [-C <PATH>] init
git waymark [-C <PATH>] diff [RANGE | REV] [--json] [--show-noise]
git waymark [-C <PATH>] query "<cypher>"
```

`git waymark diff` works on demand without initialization (using an ephemeral in-memory store with zero writes to `.git/`). Run `git waymark init` once per repository to persist the Relate graph in `.git/waymark/graph.rl` for cross-run caching and `git waymark query`.

## Revision Inputs

`git waymark diff` operates strictly on Git revisions (no working-tree diffing in v0):

| Invocation | Behavior |
| --- | --- |
| `git waymark diff <base>..<head>` | Diff symbols between `<base>` and `<head>` (e.g. `main..HEAD`). |
| `git waymark diff <rev>` | Diff a single commit (`<rev>^..<rev>`). |
| `git waymark diff` | Default to `HEAD~1..HEAD`. |

## Options

| Flag | Description |
| --- | --- |
| `-C <PATH>` | Run against the Git repository at `<PATH>` instead of the current working directory. |
| `--json` | Emit deterministic, machine-readable JSON output. |
| `--show-noise` | Expand collapsed `moved` / `renamed` / `cosmetic` symbols in terminal output. |

## File Scope

- Only files in supported languages are analyzed at the symbol level.
- Unsupported and non-code files (e.g., lockfiles, docs, config) are not analyzed in v0 and are reported as a single collapsed count at the bottom of the output.

## Symbol Classifications

Each touched symbol in a supported code file is classified into one of the following categories:

| Category | Meaning | Default Visibility |
| --- | --- | --- |
| `signature-changed` | Public or internal symbol signature/interface changed. | Shown (with inline signature diff) |
| `logic-changed` | Symbol body changed semantically (signature unchanged). | Shown |
| `added` | New symbol introduced in `<head>`. | Shown |
| `removed` | Existing symbol deleted from `<base>`. | Shown |
| `moved` / `renamed` | Symbol relocated or renamed without semantic body changes. | Collapsed (expandable via `--show-noise`) |
| `cosmetic` | Formatting, whitespace, or comment-only change. | Collapsed (expandable via `--show-noise`) |

## Terminal Output Layout (v0 Initial Iteration)

Output is grouped by attention tier so reviewers see high-signal changes first:

1. **Signature Changes** (with inline `-` / `+` signature diffs)
2. **Logic Changes**
3. **Added / Removed**
4. **Imports** (compact list of genuinely added/removed imports; reordering/formatting collapsed as cosmetic)
5. **Collapsed Noise Summary** (counts of moved/renamed and cosmetic symbols, plus count of non-code/unsupported files)

```text
waymark diff main..HEAD (12 code files, 48 symbols touched)

SIGNATURE CHANGES (2)
  fn auth::verify_token  src/auth.rs:42
    - pub fn verify_token(token: &str) -> Result<Claims>
    + pub fn verify_token(token: &str, strict: bool) -> Result<Claims>
  struct config::Settings  src/config.rs:15
    + field: max_retries: u32

LOGIC CHANGES (3)
  fn billing::charge_card  src/billing.rs:88
  fn auth::refresh_session  src/auth.rs:110
  fn orders::apply_discount  src/orders.rs:64

ADDED / REMOVED (2)
  + fn billing::retry_with_backoff  src/billing.rs:134
  - fn auth::legacy_verify  src/auth.rs:201

IMPORTS (2)
  + crate::retry::Backoff  src/billing.rs:4
  - crate::auth::legacy::LegacyClaims  src/auth.rs:2

COLLAPSED NOISE (41 symbols — pass --show-noise to expand)
  14 moved/renamed · 27 cosmetic/formatting
  + 5 non-code / unsupported files
```

> **Note:** Exact terminal formatting will be refined iteratively against real-world diffs.
