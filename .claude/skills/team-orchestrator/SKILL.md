---
name: team-orchestrator
description: >-
  Orchestrate J2E's 3-person AI engineering team (lead-architect, layout-studio-engineer,
  qa-local-worker) in parallel using isolated Git branches/worktrees and local claude_worker
  GPUs. Lead Architect reviews and merges subagent branches into lead/<feature> with --no-ff
  history, then reports to the User to merge into main.
---

# J2E 3-Person Team Orchestrator (Isolated Branch & Lead Review Flow)

Coordinate **3 specialized engineers** working in parallel on **isolated Git branches**, backed by free local GPU workers (`claude_worker` on 2x RTX PRO 4500), with **`lead-architect`** acting as Reviewer & Integration Owner and the **User** owning the final merge into `main`.

## 1. Branch Topology & Non-Overlapping Ownership

```text
main  (PROTECTED — User merges only!)
 └── lead/<sprint-or-feature>           ← lead-architect owns, reviews & integrates here
      ├── agent/layout-studio/<task>    ← Engineer 2 (isolated branch/worktree)
      └── agent/qa-local/<task>         ← Engineer 3 (isolated branch/worktree)
```

| Engineer | Agent Name | Branch Pattern | Owns | Must NOT Edit Simultaneously |
| :--- | :--- | :--- | :--- | :--- |
| **Engineer 1** | `lead-architect` | `lead/<feature>` | `crates/j2e-core/`, `crates/j2e-parts/`, `crates/j2e-kicad/`, `specs/`, review & `--no-ff` merges | `j2e-sch-layout`, `j2e-studio` while E2 works |
| **Engineer 2** | `layout-studio-engineer` | `agent/layout-studio/<task>` | `crates/j2e-sch-layout/`, `crates/j2e-studio/`, `crates/j2e-cli/` | `j2e-core`, `j2e-parts`, `j2e-kicad`, `examples/mocks/` |
| **Engineer 3** | `qa-local-worker` | `agent/qa-local/<task>` | `crates/*/tests/`, `examples/mocks/`, `claude_worker` batch jobs | `crates/*/src/` (unless assigned isolated fix) |

## 2. Step-by-Step Execution Playbook

### Phase A — Lead Branch Setup & Anti-Duplication Lock (`lead-architect`)
1. Ensure clean base and cut the Lead integration branch from `main` (NEVER commit on `main`):
   ```bash
   git checkout -b lead/<feature-slug> main
   ```
2. Freeze any cross-crate `j2e-core` API/type changes first and commit them on `lead/<feature-slug>`.
3. Assign a disjoint **Task & File-Ownership Manifest** (unique branch name + disjoint file paths per engineer) and record the sprint header in `.ai/history/SPRINT_LOG.md`.

### Phase B — Parallel Isolated Execution
- **In Antigravity**:
  1. Read `.agents/agents/<role>.md` for needed roles.
  2. Call `define_subagent` (`EnableWriteTools: true`, `EnableMCPTools: true`) and launch via `invoke_subagent` with **`Workspace: "branch"`**.
  3. Instruct each subagent to create/commit on its assigned `agent/<role>/<task>` branch, verify its crate, and return branch name + commit hash (NEVER merge).
- **In Claude Code**:
  1. Spawn `layout-studio-engineer` and `qa-local-worker` (both configured with `isolation: worktree` in `.claude/agents/`) in parallel from `lead/<feature-slug>`.
  2. Each subagent works on `agent/<role>/<task>`, commits cleanly with Conventional Commits, and reports back without merging.

### Phase C — Local GPU Acceleration (Continuous)
While Engineers 1 & 2 implement core Rust logic:
- Engineer 3 (`qa-local-worker`) uses `claude_worker:generate_code_or_tests` and `claude_worker:delegate_to_local_agent` on its own `agent/qa-local/<task>` branch to build Rust tests and Zero-XY `.mao` mocks on local GPUs.
- Large build/test logs (>100 lines) are triaged via `claude_worker:analyze_large_files_or_logs`.

### Phase D — `lead-architect` Review & `--no-ff` Merge into `lead/<feature>`
For each completed subagent branch:
1. Inspect diff & history:
   ```bash
   git log --oneline lead/<feature-slug>..<agent-branch>
   git diff --stat lead/<feature-slug>...<agent-branch>
   ```
2. Verify **code quality, minimalism & scale readiness** (reject unnecessary code, bloat, speculative wrappers, or O(N²) hot paths), Zero-XY compliance, and crate tests. Review each subagent's **Engineering Opinion & Proposals**. If issues exist, send feedback back to that subagent to fix on its branch.
3. Merge approved branches into `lead/<feature-slug>` preserving full branch history:
   ```bash
   git checkout lead/<feature-slug>
   git merge --no-ff <agent-branch> -m "merge(<role>): integrate <task> into lead/<feature-slug>"
   ```
4. Run the full `j2e-eda-verify` skill (`cargo test --workspace`, `cargo clippy --workspace --all-targets`, `j2e check`, deterministic SVG diff, Zero-XY audit).
5. Append the review, merge record, and curated constructive proposals to `.ai/history/SPRINT_LOG.md`, and update `.ai/history/BUG_TRACKER.md` (add newly reported active `BUG-NNN` entries, and **DELETE any bug entries that were fixed & verified**), then commit on `lead/<feature-slug>`.

### Phase E — Release & Merge Report to User (STOP Before `main`)
**NEVER merge into `main` automatically.** Report to the User using this format:
- **Lead Branch Ready**: `lead/<feature-slug>`
- **New Features & Updates**: concise bullet list of user-facing / technical changes
- **Merged Subagent Branches & History**: output of `git log --oneline --graph main..lead/<feature-slug>`
- **Verification Gate**: `cargo test --workspace`, `clippy`, `j2e check`, SVG diff, Zero-XY status
- **Team Engineering Opinions & Proposals**: curated constructive feedback from `lead-architect`, `layout-studio-engineer`, and `qa-local-worker` (scalability, simplifications, trade-offs, next high-leverage improvements)
- **Out-of-Scope Bugs Logged**: new/updated `BUG-NNN` entries in `.ai/history/BUG_TRACKER.md` (highlight `P0`/`P1`)
- **Next Step for User**:
  ```bash
  git checkout main && git merge --no-ff lead/<feature-slug>
  ```
