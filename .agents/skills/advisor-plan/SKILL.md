---
name: advisor-plan
description: >-
  Executes a single PLAN.md task using the repository's 3-tier AGENTS.md Model Routing
  via delegated tasks: Tier 3 (`opencode/deepseek-v4.1-flash-free`) inspects files with
  `rtk`, Main (`antigravity/gemini-helium`) implements and verifies only that task, and
  Tier 3 marks the task `[x]` in `PLAN.md`, updates `.ai/HANDOFF.md`, and drafts a
  1-line commit message. Use this skill when the user asks to run/implement a task
  (e.g., `T2.3`, `T3.1`) with the `advisor-plan` workflow or delegated 3-tier routing.
---

# Advisor Plan (3-Tier Delegated Task Workflow)

Runs exactly **one** task `<TASK_ID>` from `PLAN.md` following `AGENTS.md` Model Routing.
If the user did not specify a `<TASK_ID>`, pick the next unchecked task from `PLAN.md` (and
`.ai/HANDOFF.md`) and state it clearly before starting.

## Hard Constraints
- Never read or edit `.claudeignore`, `.aiignore`, or `.env*`.
- Do not add new crates to `Cargo.toml` without asking the user first.
- Keep edits surgical and scoped strictly to `<TASK_ID>`.

## Steps

### 1. Inspect — `[Delegate → opencode/deepseek-v4.1-flash-free]`
Call `orchestrator_capabilities` once per thread if not already called, then call
`delegate_task` (`mode: "wait"`, `role: "research"`,
`target: { providerInstanceId: "opencode", model: "opencode/deepseek-v4.1-flash-free" }`).

Brief:
- Read-only (do **not** modify any files).
- Run `rtk` commands to inspect files relevant to `<TASK_ID>` in `PLAN.md` (plus related
  `src/*.rs`, `CONTEXT.md`, `DESIGN.md`).
- Return a concise summary with exact file paths, line numbers, all sub-tasks of
  `<TASK_ID>`, existing types/signatures, and constraints.

If `wait` times out, end the turn and wait for the completion wakeup (do not poll).

### 2. Implement & Verify — `[Main → antigravity/gemini-helium]`
- Implement **only** `<TASK_ID>` based on the Step 1 brief.
- Follow pure `std` baseline, `DESIGN.md` conventions (no `unwrap()`/`expect()` on user
  input or FS I/O, errors to `stderr`), and add focused unit tests.
- Verify with:
  ```bash
  cargo fmt && rtk cargo fmt --check && rtk cargo clippy --all-targets -- -D warnings && rtk cargo test
  ```
- Fix all warnings/failures before moving to Step 3.

### 3. Update Docs & Handoff — `[Delegate → opencode/deepseek-v4.1-flash-free]`
Call `delegate_task` (`mode: "wait"`, `role: "implementation"`,
`target: { providerInstanceId: "opencode", model: "opencode/deepseek-v4.1-flash-free" }`).

Brief:
- In `PLAN.md`: mark `<TASK_ID>` and all of its sub-tasks as `[x]`. Do **not** touch any
  other tasks.
- Update `.ai/HANDOFF.md` with: Task, Status (`Done`), Current → Next, Context Summary,
  Changed Files, Plan / Decisions, Verified results, Failed Attempts, and Next Step.
- Draft a 1-line conventional commit message (do **not** run `git commit`).
- Do **not** modify any `.rs` files or `Cargo.toml`.

## Final Reply
- Summarize Steps 1–3 concisely with verbatim links to both delegated threads.
- Include changed files, test/clippy/fmt summary, and the drafted 1-line commit message.
