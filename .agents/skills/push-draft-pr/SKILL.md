---
name: push-draft-pr
description: >-
  Commits a task's changes on its own `task/<P.T>-<slug>` branch, pushes it, and opens a
  GitHub Draft PR titled and described with the current Phase and Task from `PLAN.md` and
  `.ai/HANDOFF.md`. Each task becomes one stacked Draft PR (base = the previous task's
  branch, or `main` for the first layer) so layers can be approved and merged one at a
  time. Use this skill when the user asks to commit, push, or open a Draft PR (including
  Thai requests such as "commit + push แล้วเปิด Draft PR -> main" or "stack draft PR").
---

# Push & Stacked Draft PRs (`task/<P.T>-<slug>` → `main`)

One task = one branch = one Draft PR. The first task targets `main`; every later task
targets the previous task's branch, forming a stack the reviewer can approve layer by
layer. `development` stays the integration branch and is fast-forwarded after each push.

## Steps

1. **Inspect Git State**
   Run:
   ```bash
   rtk git status && git branch --show-current && rtk git diff --stat
   ```
   - Note the current branch and the files touched by this task.
   - Ensure no secrets (`.env*`) or unrelated files are staged/included.

2. **Gather Phase + Task Metadata**
   Read the active task summary from `.ai/HANDOFF.md` and the matching entry in `PLAN.md`.
   - **Branch:** `task/<P.T>-<kebab-slug>` (e.g., `task/2.3-hygiene-checks`).
   - **PR Title:** `Phase <P> / Task <P.T>: <Task Title>`
     (e.g., `Phase 2 / Task 2.3: Template hygiene & duplication checks`).
   - **PR Body:**
     - `## Phase <P> / Task <P.T>: <Task Title>`
     - `Stacked PR <n>/<total>` line naming the base ← head branches.
     - `### Summary` — bullets from the `PLAN.md` sub-tasks + touched files.
     - `### Verification` — exact `fmt`, `clippy`, and `test` results.

3. **Verify Before Committing**
   If any `.rs` or `Cargo.toml` files changed and were not just verified, run:
   ```bash
   rtk cargo fmt --check && rtk cargo clippy --all-targets -- -D warnings && rtk cargo test
   ```

4. **Create the Task Branch on Top of the Stack**
   ```bash
   git fetch origin
   ```
   - Find the current top layer (an open PR whose base is `main` or another task branch):
     ```bash
     gh pr list --state open --json number,title,headRefName,baseRefName \
       --jq '.[] | "\(.number) \(.baseRefName) <- \(.headRefName) | \(.title)"'
     ```
   - **Base branch** = the head branch of the highest open PR in the stack
     (prefer the PR whose base is `main` as layer 1). If none is open, use `main`.
   - Create and switch to the task branch from that base (uncommitted changes follow):
     ```bash
     git switch -c task/<P.T>-<slug> origin/<base>
     ```

5. **Commit Only Relevant Files**
   Stage the task's files explicitly (never `git add -A`), then commit with a 1-line
   conventional commit message:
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
     --body "<markdown body with Stacked PR <n>/<total>>"
   ```
   - Do **not** create a PR from `development` to `main` for a single task; that collapses
     the stack. If such an open PR exists from earlier work, leave it alone and tell the
     user it is superseded by the stacked PRs (close it only with their confirmation).
   - Never reuse another task's branch; each layer must diff only its own task.

8. **Fast-Forward `development`**
   ```bash
   git switch development && git merge --ff-only task/<P.T>-<slug> && git push origin development
   ```
   - If the fast-forward fails, keep the task branch and report it; do not force-push.

9. **Link & Report**
   - Link every stack layer: `link_pull_requests({ urls: [...] })` (or
     `link_pull_request` per PR) when the tool is available.
   - Reply concisely with: commit SHA + message, branch, each stacked PR (`<base> <- <head>`,
     number, URL, Draft state), and the stack order to approve.
