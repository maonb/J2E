# J2E Shared Out-of-Scope Bug Tracker & History

Single source of truth for bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Conflict-Free Ownership Rule:**
> - Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. Instead, they report every discovered bug in their handoff report (`Out-of-Scope Bugs Discovered`).
> - **`lead-architect`** is the single writer of this file on `lead/<feature>`: assigns the next `BUG-NNN` ID, tracks status transitions (`OPEN` → `TRIAGED` → `IN_PROGRESS` → `FIXED` / `WONTFIX`), and surfaces critical (`P0`/`P1`) bugs to the User in the Release Report.

---

## Status Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By | Target / Fix Commit |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| *(none yet)* | — | — | — | — | — | — |

**Severity**: `P0` (Crash/Data Loss/Zero-XY Breach) · `P1` (Incorrect EDA/ERC/Layout Output) · `P2` (Edge Case/Perf/UX) · `P3` (Minor/Tech Debt)  
**Status**: `OPEN` · `TRIAGED` · `IN_PROGRESS` · `FIXED` · `WONTFIX`

---

## Bug Records & Lifecycle History

*(Append new entries below using the template.)*

```markdown
### BUG-001 — <Short Title>
- **Severity**: P1 | **Status**: OPEN | **Crate**: `j2e-core`
- **Location**: `crates/j2e-core/src/file.rs:L42`
- **Discovered In**: Sprint `<feature-slug>` / Branch `agent/<role>/<task>` by `<agent-name>`
- **Repro / Evidence**: `<command or failing input>`
- **Suggested Fix**: `<concise engineering proposal>`
- **History**:
  - `YYYY-MM-DD`: `OPEN` — Reported by `<agent-name>`, logged by `lead-architect` on `lead/<feature-slug>`.
  - `YYYY-MM-DD`: `FIXED` — Resolved in branch `agent/<role>/<fix>` (commit `<sha>`), verified by `cargo test -p <crate>`.
```
