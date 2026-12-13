# Purpose of `waymark`

> **Core Purpose:** Give humans a **higher-level, accurate view of the changes in a commit** so their attention goes where it is actually needed.

## The Problem

Modern codebases—especially those with large AI-agent-generated PRs—create a severe review bottleneck:
- **Git only sees lines of text.** A 2,000-line diff treats formatting/renames, mechanical caller updates, and a subtle bypassed auth check with equal visual weight.
- **LSP only sees a single point in time.** It knows types and call sites today, not how a function evolved, moved, or split across commits.
- **LLM-based review is probabilistic and expensive.** Agents can piece together blast radius and history via repeated `grep` and `git log` calls, but it burns tokens, takes time, and can miss indirect callers or far-away side effects.

## Core Thesis

**`waymark`** provides **deterministic, zero-token access** to code semantics across **time and place**:
- **Place:** Where a function sits in the codebase—its call graph, transitive blast radius, internal guards/loops, and far-away I/O sinks (`DB`, `HTTP`, `FS`, `SHELL`).
- **Time:** How a function moves, renames, splits, and changes behavior across Git commits.

It runs locally in milliseconds with no LLM dependency, producing reproducible output suitable for human PR triage, hard CI gates, and compact context for AI agents (via Relate's MCP / `--toon` output).

## Primary Goals

1. **Fast human triage of large diffs (`git waymark diff`):**
   - Collapse mechanical noise (pure moves/renames, formatting, caller ripples).
   - Surface API/contract changes and exact transitive blast radius (callers → entrypoints → tests).
   - Highlight risk heatmaps, scope-creep clusters, and a topological review order.
   - Detect intra-function flow regressions on changed functions: bypassed guards, swallowed errors, and hidden transitive I/O inside loops (even several hops away in untouched files).
2. **Function lineage across history (`git waymark log`):**
   - Track functions across renames, file moves, and helper extractions (`MOVED`, `MODIFIED`, `EXTRACTED`), with CLI and Mermaid diagram output.
3. **Zero-infrastructure Git integration:**
   - Work as a native Git subcommand (`git waymark ...`) with fast `push`/`pull` sync of immutable index deltas via a custom Git ref (`refs/waymark/index`), inspired by Dolt's UX and content-addressed sharing.

## Non-Goals (For Now)

- Replacing Git as the source-code VCS.
- Full compiler-level IR / Sea-of-Nodes optimization graphs (too low-level for human diff triage).
- Replacing dedicated security SAST suites (CodeQL, Joern) for deep whole-program taint verification.
