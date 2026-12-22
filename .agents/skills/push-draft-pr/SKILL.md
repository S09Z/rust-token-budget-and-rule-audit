---
name: push-draft-pr
description: >-
  Commits task changes, pushes them to `origin/development`, and opens a GitHub Draft PR
  into `main` titled and described with the current Phase and Task from `PLAN.md` and
  `.ai/HANDOFF.md`. Use this skill when the user asks to commit, push to development,
  or open a Draft PR to main (including Thai requests such as "commit + push เข้า
  origin development แล้วเปิด Draft PR -> main").
---

# Push & Draft PR (`development` → `main`)

Commits the current task's changes to `development`, pushes to `origin development`,
and opens a Draft Pull Request targeting `main` using the Phase + Task name and summary.

## Steps

1. **Inspect Git State**
   Run:
   ```bash
   rtk git status && git branch --show-current && rtk git diff --stat
   ```
   - Confirm the current branch is `development` (if not, ask before switching or committing).
   - Ensure no secrets (`.env*`) or unrelated files are staged/included.

2. **Gather Phase + Task Metadata**
   Read the active task summary from `.ai/HANDOFF.md` and the matching entry in `PLAN.md`.
   - **PR Title format:** `Phase <P> / Task <P.T>: <Task Title>`
     (e.g., `Phase 2 / Task 2.2: Reference & link integrity checks`)
   - **PR Body format:**
     - `## Phase <P> / Task <P.T>: <Task Title>`
     - `### Summary` — concise bullet list of what changed (`PLAN.md` sub-tasks completed + touched files).
     - `### Verification` — exact results from `fmt`, `clippy`, and `test`.

3. **Verify Before Committing**
   If any `.rs` or `Cargo.toml` files changed and were not just verified, run:
   ```bash
   rtk cargo fmt --check && rtk cargo clippy --all-targets -- -D warnings && rtk cargo test
   ```

4. **Commit Only Relevant Files**
   Stage the task's files explicitly (avoid blindly staging unrelated untracked files) and commit with a 1-line conventional commit message:
   ```bash
   git add <files...> && git commit -m "<type>(<scope>): <concise summary>"
   ```

5. **Push to `origin development`**
   ```bash
   git push origin development
   ```

6. **Create Draft PR → `main`**
   Check if an open PR from `development` to `main` already exists:
   ```bash
   gh pr list --base main --head development --state open
   ```
   - If none exists, create a Draft PR:
     ```bash
     gh pr create --draft --base main --head development \
       --title "Phase <P> / Task <P.T>: <Task Title>" \
       --body "<markdown body>"
     ```
   - If one already exists, do **not** create a duplicate; report the existing PR URL (and update its title/body with `gh pr edit` only if asked).

7. **Link & Report**
   - If `link_pull_request` tool is available in the environment, call it with the PR URL.
   - Reply concisely with the commit SHA, commit message, pushed branch (`development -> origin/development`), and the Draft PR URL.
