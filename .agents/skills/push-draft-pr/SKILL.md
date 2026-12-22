---
name: push-draft-pr
description: >-
  Commits a task's changes on its own `task/<P.T>-<slug>` branch, pushes it, and opens a
  GitHub Draft PR titled and described with the current Phase and Task from `PLAN.md` and
  `.ai/HANDOFF.md`. Each task becomes one stacked Draft PR (base = the previous task's
  branch, or `main` for the first layer) so layers can be approved and merged one at a
  time, bottom-up. Use this skill when the user asks to commit, push, or open a Draft PR
  (including Thai requests such as "commit + push แล้วเปิด Draft PR -> main", "stack draft
  PR", or "ทยอย approve").
---

# Push & Stacked Draft PRs (`task/<P.T>-<slug>` → `main`)

One task = one branch = one Draft PR. The first task targets `main`; every later task
targets the previous task's branch, forming a stack the reviewer approves layer by layer.
`development` stays the integration branch and is fast-forwarded after each push.

```
main
 └── task/2.2-reference-checks      PR #2  (Phase 2 / Task 2.2)  ← approve first
      └── task/2.3-hygiene-checks   PR #3  (Phase 2 / Task 2.3)  ← approve after #2
```

## Invariants

- One task per branch; a layer's PR diff must contain **only** that task's changes.
- Base of layer *n* = head branch of layer *n−1*; base of layer 1 = `main`.
- PRs stay **Draft** until the user approves that layer; merge order is always bottom-up.
- Never open a per-task PR `development → main` — it collapses the stack.
- Never force-push a layer whose upper layers are already open; rebase the uppers instead.

## Steps

1. **Inspect Git State**
   ```bash
   rtk git status && git branch --show-current && rtk git diff --stat
   ```
   - Note the current branch, the task's touched files, and whether the work is already
     committed on `development` (retroactive case in step 4B).
   - Ensure no secrets (`.env*`) or unrelated files are staged/included.

2. **Gather Phase + Task Metadata**
   Read the active task summary from `.ai/HANDOFF.md` and the matching entry in `PLAN.md`.
   - **Branch:** `task/<P.T>-<kebab-slug>` (e.g., `task/2.3-hygiene-checks`).
   - **PR Title:** `Phase <P> / Task <P.T>: <Task Title>`
     (e.g., `Phase 2 / Task 2.3: Template hygiene & duplication checks`).
   - **PR Body:** use the template below.
   - **Stack position:** count open task PRs to get `<n>/<total>`.

3. **Verify Before Committing**
   If any `.rs` or `Cargo.toml` files changed and were not just verified, run:
   ```bash
   rtk cargo fmt --check && rtk cargo clippy --all-targets -- -D warnings && rtk cargo test
   ```

4. **Determine the Base Layer and Create the Branch**
   ```bash
   git fetch origin
   gh pr list --state open --json number,title,headRefName,baseRefName \
     --jq '.[] | "\(.number) \(.baseRefName) <- \(.headRefName) | \(.title)"'
   ```
   - **Base** = head branch of the highest open task PR in the stack; if none, `main`.

   **4A — work is still uncommitted** (normal case):
   ```bash
   git switch -c task/<P.T>-<slug> origin/<base>
   ```
   Uncommitted changes follow the switch; commit them in step 5.

   **4B — work is already committed on `development`** (retroactive, as in Phase 2):
   ```bash
   git branch task/<P.T>-<slug> <task-commit-sha>
   git push -u origin task/<P.T>-<slug>
   ```
   Point each layer at its own task commit (e.g., `2.2 → fa02ca7`, `2.3 → 9564488`) so the
   per-layer diff stays clean. Skip step 5; continue at step 7.

5. **Commit Only Relevant Files**
   Stage explicitly (never `git add -A`), then commit with a 1-line conventional message:
   ```bash
   git add <files...> && git commit -m "<type>(<scope>): <concise summary>"
   ```

6. **Push the Task Branch**
   ```bash
   git push -u origin task/<P.T>-<slug>
   ```

7. **Open the Stacked Draft PR**
   ```bash
   gh pr create --draft \
     --base <base> --head task/<P.T>-<slug> \
     --title "Phase <P> / Task <P.T>: <Task Title>" \
     --body "<body from the template>"
   ```

   **PR body template:**
   ```markdown
   ## Phase <P> / Task <P.T>: <Task Title>

   Stacked PR **<n>/<total>** (`<base>` ← `task/<P.T>-<slug>`).

   ### Summary
   - <sub-task 1 outcome / touched file>
   - <sub-task 2 outcome / touched file>

   ### Verification
   - `cargo fmt --check`: passed
   - `rtk cargo clippy --all-targets -- -D warnings`: No issues found
   - `rtk cargo test`: <N> passed (1 suite, <t>s)
   ```

8. **Replace Any Superseded `development → main` PR**
   ```bash
   gh pr list --state open --base main --head development
   ```
   - If such a PR exists (created before the stack), **close** it so it cannot collapse the
     stack, with a comment naming the new layers:
     `gh pr close <n> --comment "Superseded by stacked Draft PRs: #<a> (layer 1) and #<b> (layer 2)."`
   - Do not delete its branch or rewrite history; the task branches already contain the
     same commits.

9. **Keep `development` in Sync**
   ```bash
   git switch development && git merge --ff-only task/<P.T>-<slug> && git push origin development
   ```
   - If the fast-forward fails, keep the task branch and report it; do not force-push.
   - If commits were made directly on `development` (case 4B), it is already in sync.

10. **Link & Report**
    - Link every stack layer: `link_pull_requests({ urls: [...] })` (or
      `link_pull_request` per PR) when the tool is available.
    - Reply concisely with: commit SHA + message, branch, and a stack table:

    | Layer | PR | Base ← Head | Status |
    |---|---|---|---|
    | 1/2 | #<a> | `main` ← `task/2.2-...` | Draft, open |
    | 2/2 | #<b> | `task/2.2-...` ← `task/2.3-...` | Draft, open |

    - State the approval order: merge layer 1 into `main` first, then layer 2.

## After Approval (bottom-up merge)

1. Merge layer 1 (`gh pr merge <a> --squash` or the PR tool) and delete its branch.
2. GitHub auto-retargets layer 2's base to `main`; verify with `gh pr view <b>`.
3. Approve/merge layer 2, then repeat upward.
4. Rebase upper layers onto the updated lower layer only if the base did not auto-retarget
   or a conflict appears; never squash a lower layer locally.
