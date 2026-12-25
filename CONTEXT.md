# Project Context

## Product Summary
- **Goal:** Offline Rust CLI (`rust-token-budget-and-rule-audit`) that inspects AI rule/context files, estimates token budgets, and audits broken references, placeholders, duplication, and bloat.
- **Core Entities:**
  - `RuleFile` / `FileMetrics`: path, byte/line/word counts, `@include` imports, `estimated_tokens`, `effective_tokens`.
  - `Finding`: `file`, `line`, `severity` (`error` | `warning`), `rule_id`, `message`.
  - `BudgetReport`: unique vs. per-entrypoint effective token totals, file metrics, and findings.

## Directory Map
- `Cargo.toml` — binary crate (edition `2024`, pure `std`)
- `src/` — `main.rs`, `cli.rs`, `discover.rs`, `tokens.rs`, `audit.rs`, `report.rs`
- `tests/` — `tests/exit_codes.rs`, `tests/audit_cli.rs`, `tests/fixtures/`
- `PLAN.md` & `.ai/HANDOFF.md` — roadmap and agent handoff state

## Key Rules
- Read-only & offline: never mutate target files or make network calls.
- Token budget: count shared `@include` targets once in total unique budget; report per-entrypoint effective tokens.
- Cycles: detect circular `@include` chains and emit an error finding without looping.
- Exit codes: `0` pass, `1` audit errors (or warnings with `--strict`), `2` invalid CLI args or unreadable path.

## Current Status & Gotchas
- **Active Sprint:** Phase 4 (Task 4.2 — quality gates & self-audit).
- **Gotchas:** Do not read/edit `.claudeignore`, `.aiignore`, or `.env*`; ask before adding crates; keep `AGENTS.md` `<= 80` lines.
