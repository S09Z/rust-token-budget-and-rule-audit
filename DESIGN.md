# System & Design Standards

## Architecture & Data Flow
`main.rs -> cli.rs -> discover.rs -> tokens.rs -> audit.rs -> report.rs`

- Keep modules single-purpose, deterministic, and unit-testable without subprocesses.
- Never mutate audited target files.

## Error Handling & Exit Codes
- Return `Result<T, E>`; avoid `unwrap()`/`expect()` on user input or filesystem I/O.
- Handle empty files, CRLF, circular `@include`, and non-UTF-8 bytes without panicking.
- Fatal CLI/runtime errors go to `stderr`; reports go to `stdout`.
- Exit `0` (clean / warnings without `--strict`), `1` (errors or `--strict` warnings), `2` (invalid args or unreadable path).

## Output & Discovery
- **Text:** per-file summary table, grouped findings (`line`, `severity`, `rule_id`, `message`), unique vs. per-entrypoint budget summary.
- **JSON (`--format json`):** compact object with `version`, `summary`, `files`, `findings`.
- **Targets:** `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, `.ai/rules/*.md`; skips `.git`, `target`, `node_modules`, `.next`, `dist`, and repo-root `tests/fixtures`.

## Verification
- Run `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, and `rtk cargo test`.
