---
description: Mandatory Git branch isolation per subagent, anti-duplication lock, history preservation, Lead Architect review/merge flow, and main branch protection
---

# Git Branching, History & Lead-Architect Merge Policy

## 1. Strict Branch Topology (Zero Direct Commits to `main`)
- **`main` is protected & human-owned**: NO agent (neither subagents nor `lead-architect`) may commit directly to `main`, merge into `main`, or push to `main` without explicit User approval.
- **Lead Architect integration branch**: Every sprint/feature starts by creating a Lead integration branch from `main`:
  - Naming: `lead/<sprint-or-feature-slug>` (e.g., `lead/phase1-erc-v2`)
- **Isolated Subagent branches**: Every subagent MUST work on its own dedicated branch cut from `lead/<sprint-or-feature-slug>` inside an isolated workspace/worktree:
  - `agent/layout-studio/<task-slug>` (Engineer 2)
  - `agent/qa-local/<task-slug>` (Engineer 3)
  - `agent/lead-core/<task-slug>` (Engineer 1, when splitting core work)
  - **Antigravity**: Always invoke subagents with `Workspace: "branch"` (or `"share"` + dedicated `git checkout -b`).
  - **Claude Code**: Always launch subagents with `isolation: "worktree"` (or `git worktree add`).

## 2. Anti-Duplication & Task Ownership Lock
- Before spawning parallel subagents, `lead-architect` MUST define a disjoint **Task & File-Ownership Manifest** (branch name, crate/file paths, acceptance criteria) and record it in `.ai/history/`.
- No two subagents may claim the same task, branch name, or edit overlapping `.rs` / `.mao` files.
- Before starting work, each subagent verifies `git branch --show-current` and confirms its assigned paths do not overlap with sibling branches.

## 3. Clean Git History & Sprint Audit Log
- Every subagent commits atomically using Conventional Commits:
  - `feat(<crate>): <summary>` / `fix(<crate>): <summary>` / `test(<crate>): <summary>` / `chore(<scope>): <summary>`
  - Commit body includes: Agent role, files/tests verified, and `claude_worker` Audit Card status if used.
- When `lead-architect` merges a subagent branch into `lead/<feature>`, it MUST use **`git merge --no-ff <agent-branch>`** so full branch & commit history is preserved in `git log --graph`.
- `lead-architect` appends a concise review & merge entry to `.ai/history/SPRINT_LOG.md`.
- **Out-of-Scope Bug Tracking (`.ai/history/BUG_TRACKER.md`)**: If any subagent discovers a bug outside its assigned scope, it MUST NOT edit unrelated files or modify `.ai/history/BUG_TRACKER.md` concurrently from a parallel branch. Instead, it reports the bug (`Location`, `Severity`, `Repro`, `Suggested Fix`) in its handoff report, and `lead-architect` logs it in `.ai/history/BUG_TRACKER.md` on `lead/<feature>`. **Once a bug is fixed and verified, `lead-architect` MUST delete that bug entry completely from `.ai/history/BUG_TRACKER.md`** (keeping only active bugs; fix history stays in Git + `SPRINT_LOG.md`).

## 4. Review, Integration & User Handoff to `main`
1. Subagents finish on their own branch, run crate-level verification, commit cleanly, and report their branch name + commit hash to `lead-architect`. Subagents NEVER merge into `lead/*` or `main`.
2. `lead-architect` reviews each subagent branch (`git diff <lead-branch>...<agent-branch>`, Zero-XY compliance, `cargo test`, `cargo clippy`).
3. If approved, `lead-architect` merges into `lead/<feature>` via `git merge --no-ff` and runs full workspace verification (`j2e-eda-verify`).
4. Once new features/updates are verified on `lead/<feature>`, `lead-architect` **STOPS and reports to the User** with:
   - Summary of new features/changes & merged subagent branches
   - `git log --oneline --graph main..lead/<feature>`
   - Verification results (`cargo test --workspace`, `clippy`, `j2e check`, Zero-XY)
   - Exact command for the User to inspect & merge `lead/<feature>` into `main`.
