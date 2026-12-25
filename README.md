# rust-token-budget-and-rule-audit

A lightweight, offline, read-only Rust CLI (pure `std`, zero external dependencies) that inspects AI agent rule/context files, estimates token budgets, and audits for broken references, placeholders, duplication, and bloat.

## Install

```bash
# Install locally from source
cargo install --path .

# Or build a release binary
cargo build --release
```

## Usage

```bash
# Audit the current repository (text table + findings + budget summary)
rust-token-budget-and-rule-audit .

# Fail on warnings as well as errors (CI mode)
rust-token-budget-and-rule-audit --strict .

# Custom line/token thresholds
rust-token-budget-and-rule-audit --max-lines 100 --max-tokens 3000 .

# Machine-readable JSON output
rust-token-budget-and-rule-audit --format json .

# Audit a single rule file
rust-token-budget-and-rule-audit AGENTS.md
```

### Options

| Flag | Default | Description |
|---|---|---|
| `[PATH]` | `.` | Target directory or file to audit |
| `--max-tokens <N>` | `2000` | Maximum token budget (`N > 0`) |
| `--max-lines <N>` | `80` | Maximum line limit per file (`N > 0`) |
| `--format <text\|json>` | `text` | Output format |
| `--strict` | `false` | Treat warnings as errors (exit code `1`) |
| `-h, --help` | — | Print help and exit `0` |
| `-V, --version` | — | Print version and exit `0` |

## Discovered Files & Imports

- **Targets:** `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, and `.ai/rules/*.md`
- **Skipped directories:** `.git`, `target`, `node_modules`, `.next`, `dist`, and repo-root `tests/fixtures`
- **`@import` directives:** Lines starting with `@path/to/file.md` (outside fenced code blocks) are resolved transitively. Shared imports are included in each entrypoint's `effective_tokens` without being double-counted in `total_unique_tokens`.

## Rule IDs

| Rule ID | Severity | Description |
|---|---|---|
| `max-lines` | `error` | File line count exceeds `--max-lines` |
| `max-tokens-file` | `error` | Per-file effective tokens (including imports) exceed `--max-tokens` |
| `max-tokens-total` | `error` | Total unique tokens across all files exceed `--max-tokens` |
| `broken-import` | `error` | `@import` directive points to a missing file |
| `circular-import` | `error` | Circular `@import` chain detected (e.g., `A -> B -> A`) |
| `broken-reference` | `warning` | Broken relative markdown link or inline-code path reference |
| `placeholder` | `warning` | Unfilled template placeholder (`[TODO]`, `[TBD]`, `[...]`, Thai prompts) outside code blocks |
| `duplicate-line` | `warning` | Exact duplicate non-trivial line repeated across rule files |
| `stack-mismatch` | `warning` | JS/Node stack terms referenced in a Rust-only repo (`Cargo.toml` without `package.json`) |

## Exit Codes

- `0` — Audit passed with zero errors (warnings allowed unless `--strict` is set); also `--help` / `--version`.
- `1` — One or more audit errors found (or warnings when `--strict` is enabled).
- `2` — Invalid CLI arguments, invalid thresholds, unreadable target path, or runtime I/O error.
