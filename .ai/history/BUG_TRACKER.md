# J2E Shared Out-of-Scope Bug Tracker (Active Bugs Only)

Single source of truth for **active** bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Rules:**
> 1. **Delete When Fixed**: Once a bug is fixed, verified (`cargo test` / `clippy`), and merged, **`lead-architect` MUST DELETE it completely** (both its row in the Status Summary table and its `### BUG-NNN` section below) so this file stays lean and only contains active bugs. Permanent fix history lives in Git commits and `.ai/history/SPRINT_LOG.md`.
> 2. **Conflict-Free Ownership**: Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. They report discovered bugs in their handoff report (`Out-of-Scope Bugs Discovered`), and **`lead-architect`** is the single writer on `lead/<feature>`.

---

## Active Bugs Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By |
| :--- | :--- | :--- | :--- | :--- | :--- |
| *(none — all clean)* | — | — | — | — | — |

**Severity**: `P0` (Crash/Data Loss/Zero-XY Breach) · `P1` (Incorrect EDA/ERC/Layout Output) · `P2` (Edge Case/Perf/UX) · `P3` (Minor/Tech Debt)  
**Active Status**: `OPEN` · `TRIAGED` · `IN_PROGRESS` *(delete entry once fixed & verified)*

---

## Active Bug Details

*(Add new active entries below using the template; DELETE the entry completely once fixed.)*

```markdown
### BUG-001 — <Short Title>
- **Severity**: P1 | **Status**: OPEN | **Crate**: `j2e-core`
- **Location**: `crates/j2e-core/src/file.rs:L42`
- **Discovered In**: Sprint `<feature-slug>` / Branch `agent/<role>/<task>` by `<agent-name>`
- **Repro / Evidence**: `<command or failing input>`
- **Suggested Fix**: `<concise engineering proposal>`
- **Notes**:
  - `YYYY-MM-DD`: `OPEN` — Reported by `<agent-name>`, logged by `lead-architect` on `lead/<feature-slug>`.
```
