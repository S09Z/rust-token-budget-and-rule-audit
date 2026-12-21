# Project Context

## Product Summary
- **Goal:** Lightweight offline Rust CLI (`rust-token-budget-and-rule-audit`) that inspects AI agent rule/context files, estimates token budget usage, and audits for broken references, placeholders, duplication, and bloat.
- **Core Entities:**
  - `RuleFile`: Discovered instruction/context file with path, line/byte/word counts, `@include` imports, `estimated_tokens`, and `effective_tokens`.
  - `Finding`: Single audit issue with `file`, `line`, `severity` (`error` | `warning`), `rule_id`, and concise message.
  - `BudgetReport`: Aggregated report containing unique vs. per-entrypoint effective token totals, per-file metrics, and all `Finding` items.

## Directory Map
- `Cargo.toml` — Crate manifest (binary crate, edition `2024`, zero external dependencies by default)
- `src/` — CLI implementation (`main.rs` + planned modules: `cli.rs`, `discover.rs`, `tokens.rs`, `audit.rs`, `report.rs`)
- `tests/` — Integration tests and fixture repositories (`tests/fixtures/`, `tests/audit_cli.rs`) — planned in Phase 4
- `PLAN.md` — Phased roadmap, tasks, sub-tasks, and open decisions
- `.ai/HANDOFF.md` — Escalation/handoff template between agents

## Key Business Rules
- **Read-only & offline:** Never mutate audited user files and make zero external API calls.
- **Token counting:** Do not double-count shared `@include` targets in total unique budget, while still reporting effective prompt size per entrypoint (`CLAUDE.md`, `GEMINI.md`).
- **Cycle safety:** Detect circular `@include` chains (e.g., `A -> B -> A`) and emit a finding instead of looping or overflowing the stack.
- **Exit codes:** `0` = no errors (warnings allowed unless `--strict`), `1` = audit errors (or warnings under `--strict`), `2` = invalid CLI args or unreadable target path.

## Current Focus & Known Gotchas
- **Active Sprint / Task:** Phase 0 (Task 0.2 — aligning agent template docs with Rust). Next up: Phase 1 (CLI parsing, discovery, token estimation).
- **Gotchas:**
  - Do not read or edit `.claudeignore`, `.aiignore`, or `.env*`.
  - Ask before adding any new crate to `Cargo.toml`.
  - Keep `AGENTS.md` concise (`<= 80` lines) and avoid web/Node.js boilerplate.
