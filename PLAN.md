# Project Plan: `rust-token-budget-and-rule-audit`

## Overview
A lightweight Rust CLI tool that inspects AI agent instruction/context files (e.g., `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, `.ai/rules/*`), estimates their token budget usage, and audits them for broken references, unfilled placeholders, and bloat.

> **Assumptions (confirm before implementation):**
> - Single Rust binary crate (`src/` + `tests/`), keeping the structure minimal (no multi-crate workspace until needed).
> - Read-only audit by default (never mutates user files).
> - Works offline with zero external API calls.
> - Default verification commands: `cargo check`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test`.
> - New crates will be confirmed before adding to `Cargo.toml` (candidate minimal stack: `std` where practical; optionally `clap` for CLI flags, `serde`/`serde_json` for JSON output, `walkdir` or custom directory walker).

## Proposed Directory Layout
```text
.
├── Cargo.toml
├── src/
│   ├── main.rs        # CLI entrypoint & exit codes
│   ├── cli.rs         # Argument parsing & options
│   ├── discover.rs    # Rule/context file discovery & @include resolution
│   ├── tokens.rs      # Token estimation / counting
│   ├── audit.rs       # Budget, link/reference, placeholder & duplicate checks
│   └── report.rs      # Human-readable & JSON formatters
├── tests/
│   ├── fixtures/      # Sample clean/broken repos for integration tests
│   └── audit_cli.rs   # End-to-end CLI tests
├── AGENTS.md
├── CLAUDE.md
├── CONTEXT.md
├── DESIGN.md
├── GEMINI.md
└── PLAN.md
```

---

## Phase 0: Project Bootstrap & Documentation Alignment
Goal: Initialize the repository and align existing template docs with a Rust CLI project.

- [x] **Task 0.1: Initialize Git & Rust crate**
  - [x] 0.1.1 Run `git init` and create `.gitignore` (ignore `/target`, `.env*`, `.DS_Store`, logs).
  - [x] 0.1.2 Confirm minimal dependencies and run `cargo init --name rust-token-budget-and-rule-audit`.
  - [x] 0.1.3 Create `.claudeignore` and `.aiignore` tailored to Rust (build artifacts, lockfiles, secrets, binary assets).
  - [x] 0.1.4 Verify baseline with `cargo check` and `git status`.

- [x] **Task 0.2: Align AI agent template files with Rust**
  - [x] 0.2.1 Update `AGENTS.md` to Rust commands (`cargo test`, `cargo clippy`, `cargo fmt --check`), keep Karpathy Guidelines / RTK rule / 3-tier routing, remove broken `frontend.md`/`backend.md` links, target `<= 80` lines.
  - [x] 0.2.2 Update `CONTEXT.md` with actual product summary, core entities (`RuleFile`, `Finding`, `BudgetReport`), directory map, and key rules (no `[...]` placeholders).
  - [x] 0.2.3 Update `DESIGN.md` with Rust CLI architecture, error handling, exit code contract, and output conventions (remove web/REST/DB sections).
  - [x] 0.2.4 Leave `CLAUDE.md` and `GEMINI.md` pointing to `@AGENTS.md` and add clean `.ai/HANDOFF.md` if needed.

---

## Phase 1: File Discovery & Token Estimation
Goal: Reliably find rule/context files, resolve imports, and estimate token counts.

- [x] **Task 1.1: Define CLI options & config parsing**
  - [x] 1.1.1 Define `CliOptions` struct (`path`, `max_tokens`, `max_lines`, `format`, `strict`).
  - [x] 1.1.2 Implement argument parsing with sensible defaults and `--help` / `--version`.
  - [x] 1.1.3 Validate invalid paths and negative/zero thresholds with clear error messages (exit code `2`).
  - [x] 1.1.4 Add unit tests for CLI flag parsing and defaults.

- [x] **Task 1.2: Implement rule & context file discovery**
  - [x] 1.2.1 Define default target file patterns (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, `.ai/rules/*.md`).
  - [x] 1.2.2 Skip ignored/build directories (`.git`, `target`, `node_modules`, `.next`, `dist`).
  - [x] 1.2.3 Parse `@path/to/file.md` import directives (as used in `CLAUDE.md` and `GEMINI.md`).
  - [x] 1.2.4 Detect circular imports (e.g., `A -> B -> A`) and prevent infinite loops.
  - [x] 1.2.5 Add unit tests for discovery, ignore filtering, and circular `@include` detection.

- [x] **Task 1.3: Implement token estimation engine**
  - [x] 1.3.1 Define a clean `estimate_tokens(text: &str) -> usize` function (fast offline heuristic, e.g., char/word-aware estimate supporting both ASCII and Unicode/Thai text).
  - [x] 1.3.2 Track per-file metrics: `bytes`, `lines`, `words`, `estimated_tokens`, and `effective_tokens` (including resolved `@include` imports).
  - [x] 1.3.3 Handle empty files, CRLF line endings, and non-UTF-8 files gracefully.
  - [x] 1.3.4 Add unit tests covering English, Thai/multibyte UTF-8, code blocks, and empty input.

---

## Phase 2: Rule & Reference Auditing Engine
Goal: Catch bloat, broken paths, stale templates, and redundant instructions.

- [x] **Task 2.1: Budget & size checks**
  - [x] 2.1.1 Implement per-file line limit check (e.g., warn/error when `AGENTS.md` exceeds configured `max_lines`).
  - [x] 2.1.2 Implement per-file and total effective token budget checks (`--max-tokens`).
  - [x] 2.1.3 Account for shared imports without double-counting when computing total unique budget, while still reporting effective prompt size per entry file (`CLAUDE.md`, `GEMINI.md`).
  - [x] 2.1.4 Add unit tests for exact boundary conditions (under, equal, over budget).

- [x] **Task 2.2: Reference & link integrity checks**
  - [x] 2.2.1 Detect broken `@import` directives pointing to missing files.
  - [x] 2.2.2 Extract and validate relative file/path references in markdown (e.g., `.ai/rules/frontend.md`, `.ai/HANDOFF.md`, inline code paths).
  - [x] 2.2.3 Ignore external URLs (`http://`, `https://`), anchor-only links (`#...`), and glob placeholders where appropriate.
  - [x] 2.2.4 Record exact file path, line number, and severity (`error` vs `warning`) for each finding.
  - [x] 2.2.5 Add unit tests for valid links, broken links, external URLs, and line-number accuracy.

- [ ] **Task 2.3: Template hygiene & duplication checks**
  - [ ] 2.3.1 Detect unfilled template placeholders (e.g., `[อธิบาย ...]`, `[TODO]`, placeholder brackets outside code blocks).
  - [ ] 2.3.2 Detect exact duplicate non-trivial lines/sections repeated across rule files.
  - [ ] 2.3.3 Flag suspicious stack mismatches when a repo has e.g. `Cargo.toml` without `package.json` while rules reference `pnpm` / `Next.js` / `apps/web` (warning level).
  - [ ] 2.3.4 Add unit tests for placeholder detection, duplicate lines, and false-positive avoidance inside fenced code blocks.

---

## Phase 3: Reporting, CLI UX & Exit Codes
Goal: Output actionable results for both humans and CI pipelines.

- [ ] **Task 3.1: Human-readable terminal report**
  - [ ] 3.1.1 Format a compact per-file summary table (file, lines, est. tokens, imports, status).
  - [ ] 3.1.2 Print findings grouped by file with `severity`, `rule_id`, `line`, and concise message.
  - [ ] 3.1.3 Show total token budget summary (unique vs per-entrypoint effective tokens).
  - [ ] 3.1.4 Add snapshot/string unit tests for report formatting.

- [ ] **Task 3.2: Machine-readable JSON output**
  - [ ] 3.2.1 Define serializable report schema (`version`, `summary`, `files`, `findings`).
  - [ ] 3.2.2 Implement `--format json` output to stdout (keeping logs/errors on stderr).
  - [ ] 3.2.3 Add tests verifying valid JSON structure and field consistency with text mode.

- [ ] **Task 3.3: Exit code contract**
  - [ ] 3.3.1 Return `0` when no errors are found (and warnings allowed unless `--strict`).
  - [ ] 3.3.2 Return `1` when audit errors exist (or warnings exist with `--strict`).
  - [ ] 3.3.3 Return `2` for invalid CLI arguments or unreadable target paths.

---

## Phase 4: Testing, Verification & Polish
Goal: Verify reliability, keep code clean, and dogfood the tool on this repository.

- [ ] **Task 4.1: Fixture-based integration tests**
  - [ ] 4.1.1 Create fixture: clean minimal Rust repo (expect exit `0`, zero findings).
  - [ ] 4.1.2 Create fixture: over-budget `AGENTS.md` + broken `@include` + dangling `.ai/rules/*` ref (expect exit `1`).
  - [ ] 4.1.3 Create fixture: circular `@include` (`CLAUDE.md` ↔ `AGENTS.md`) (expect graceful error finding, no stack overflow).
  - [ ] 4.1.4 Create fixture: warnings-only repo tested with and without `--strict`.

- [ ] **Task 4.2: Quality gates & self-audit**
  - [ ] 4.2.1 Run `cargo fmt --check`.
  - [ ] 4.2.2 Run `cargo clippy --all-targets -- -D warnings`.
  - [ ] 4.2.3 Run `cargo test`.
  - [ ] 4.2.4 Run `cargo run -- .` against this repository itself to confirm it reports clean after Phase 0 updates.

- [ ] **Task 4.3: Documentation & CI**
  - [ ] 4.3.1 Write concise `README.md` with install, usage examples, rule IDs, and exit codes.
  - [ ] 4.3.2 (Optional) Add `.github/workflows/ci.yml` running `fmt`, `clippy`, and `test`.

---

## Open Decisions to Confirm Before Coding
1. **Dependencies:** Pure `std` only, or approve adding `clap` + `serde` + `serde_json`?
2. **Tokenizer:** Offline heuristic only in v1, or add an optional exact tokenizer crate (e.g., `tiktoken-rs`) behind a feature flag later?
3. **Default thresholds:** What default `--max-lines` and `--max-tokens` limits should trigger warnings/errors (e.g., `AGENTS.md` <= 80 lines, total unique <= 2,000 tokens)?
4. **Scope of `@include` checks:** Check only top-level rule files (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, `.ai/rules/*`), or accept custom `--include` globs as well?
