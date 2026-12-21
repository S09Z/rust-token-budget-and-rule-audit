# System & Design Standards

## Architecture & Data Flow
`main.rs (CLI entrypoint & exit codes) -> cli.rs (parse & validate args) -> discover.rs (find files & resolve @include) -> tokens.rs (estimate metrics) -> audit.rs (budget, link, placeholder & duplicate checks) -> report.rs (text / JSON formatter)`

- Keep each module focused on a single responsibility; avoid unnecessary abstractions or premature trait hierarchies.
- Keep audit logic pure and deterministic so modules can be unit-tested without spawning subprocesses.
- Never mutate files in the target repository during an audit.

## Error Handling & Exit Code Contract
- Return typed `Result<T, E>` from library/module functions; do not use `unwrap()` / `expect()` on user input or filesystem I/O.
- Handle empty files, CRLF line endings, circular `@include` directives, and non-UTF-8 files gracefully without panicking.
- Emit fatal CLI/runtime errors to `stderr` only; keep `stdout` clean for the report.
- Exit codes:
  - `0`: Audit passed with zero errors (warnings allowed unless `--strict`).
  - `1`: Audit completed with one or more errors (or warnings when `--strict` is set).
  - `2`: Invalid CLI arguments, invalid thresholds, or unreadable target path.

## Output & CLI Conventions
- **Default text mode:** Compact per-file summary table (file, lines, est. tokens, imports, status), findings grouped by file (`severity`, `rule_id`, `line`, concise message), and total budget summary (unique vs. per-entrypoint effective tokens).
- **JSON mode (`--format json`):** Stable machine-readable object written to `stdout` with keys: `version`, `summary`, `files`, `findings`.
- **Rule targets:** Default discovery covers `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `CONTEXT.md`, `DESIGN.md`, and `.ai/rules/*.md`, skipping `.git`, `target`, `node_modules`, `.next`, and `dist`.

## Verification Standards
- Every new module/behavior should include focused unit tests (and fixture-based integration tests in `tests/` for CLI flows).
- Run `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, and `rtk cargo test` before marking a phase complete.
