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
