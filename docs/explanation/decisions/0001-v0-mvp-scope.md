# 0001: v0 MVP Scope

- **Status:** Accepted
- **Date:** 2026-12-13

## Context

`waymark` aims to give humans a higher-level, accurate view of changes in a commit or PR. Early architectural notes envisioned a wide set of capabilities—inter-procedural call graphs, blast radius, intra-function control-flow graphs, cross-commit lineage, embedded graph storage, and Git-ref index sync.

Building all of these at once would introduce heavy upfront complexity before validating the core review experience. Following our guiding principle (**simplicity above all**), we need a minimal, high-signal v0 scope.

## Decision

The v0 MVP will focus exclusively on **`git waymark diff`** for **branch/PR review triage** with the following boundaries:

1. **Primary moment:** Reviewing a branch or PR diff (e.g. `main..HEAD`, often large or AI-generated) to decide where to focus human attention.
2. **Core capability — Symbol-level semantic diff + noise collapse only:**
   - Classify touched symbols as `signature-changed`, `logic-changed`, `added`, `removed`, `moved`/`renamed`, or `cosmetic`.
   - **Explicitly deferred past v0:** Call graphs, transitive blast radius, intra-function HCFG/flow risk analysis, and cross-commit lineage (`git waymark log`).
3. **Output organization (initial iteration):**
   - Group by attention tier (`Signature Changes` → `Logic Changes` → `Added / Removed` → `Collapsed Noise`), showing inline signature diffs for signature changes.
   - Exact presentation will be iterated on using real diffs.
4. **File scope:**
   - Analyze supported code files only; report unsupported/non-code files as a single collapsed count at the bottom.
5. **Inputs (Git revisions only):**
   - Explicit range (`<base>..<head>`), single commit (`<rev>` as `<rev>^..<rev>`), and no-arg default (`HEAD~1..HEAD`).
   - Working-tree/staged diffing is deferred.
6. **Formats & flags:**
   - Human-readable terminal output, `--json`, and `--show-noise` (to inspect collapsed items).

## Consequences

- **Simpler extraction & storage:** Because v0 requires neither cross-file call graphs nor multi-commit history, downstream decisions (semantic extraction strategy and storage/persistence) can stay minimal and avoid premature infrastructure.
- **Fast feedback loop:** We can validate the diff UX and noise-collapse accuracy on real PRs early, then layer blast radius, flow analysis, and persistence on top of a proven symbol model.
- **Clean Git-only boundary:** Operating strictly on Git revisions avoids working-tree filesystem edge cases and guarantees deterministic, reproducible output.
