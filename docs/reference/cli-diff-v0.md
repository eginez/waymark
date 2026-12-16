# `git waymark diff` (v0 Specification)

Deterministic, symbol-level semantic diff and noise collapse for Git revision ranges.

## Synopsis

```text
git waymark [-C <PATH>] init
git waymark [-C <PATH>] diff [RANGE | REV] [--json] [--show-noise] [--exports-only]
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
| `--color <auto\|always\|never>` | Control ANSI color output (defaults to `auto`, honoring TTY and `NO_COLOR`). |
| `--json` | Emit deterministic, machine-readable JSON output. |
| `--show-noise` | List collapsed `moved` / `renamed` / `cosmetic` symbols and generated file paths in terminal output. |
| `--exports-only` | In newly added files, show only exported Go symbols and unrestricted `pub` Rust symbols (including `pub use`). Does not filter modified or renamed files. |

## File Scope

- Rust (`.rs`) and Go (`.go`) files are analyzed at the symbol level. Go covers functions, receiver-qualified methods, types, top-level constants and variables, and imports. Grouping and reordering Go imports does not produce import additions or removals.
- Generated files are counted but not analyzed: `*.gen.go`, `*.pb.go`, `*.pb.gw.go`, `NOTICE.third-party`, or any file with `// Code generated … DO NOT EDIT.` in the first ten lines of either revision. JSON includes the paths in `generated_files`.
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

## Terminal Output Layout (v0)

Output groups existing files before newly added files. Within each group, files with signature changes come first, followed by logic changes, added/removed symbols, then imports-only changes. Signature diffs highlight changed spans, and the collapsed noise summary appears at the bottom. JSON identifies new code files in `added_files`.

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

> **Note:** Exact terminal formatting will be refined iteratively against real-world diffs.
