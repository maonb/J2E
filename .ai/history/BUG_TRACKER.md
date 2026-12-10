# J2E Shared Out-of-Scope Bug Tracker & History

Single source of truth for bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Conflict-Free Ownership Rule:**
> - Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. Instead, they report every discovered bug in their handoff report (`Out-of-Scope Bugs Discovered`).
> - **`lead-architect`** is the single writer of this file on `lead/<feature>`: assigns the next `BUG-NNN` ID, tracks status transitions (`OPEN` → `TRIAGED` → `IN_PROGRESS` → `FIXED` / `WONTFIX`), and surfaces critical (`P0`/`P1`) bugs to the User in the Release Report.

---

## Status Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By | Target / Fix Commit |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `BUG-001` | P3 | `j2e-kicad` | `clippy::approx_constant` deny error on `3.14` in `kicad_tests.rs:80` | `OPEN` | `lead-architect` | — |
| `BUG-002` | P3 | `j2e-core` | `clippy::useless_conversion` warning on `rp.into_iter()` in `netlist.rs:270` | `OPEN` | `layout-studio-engineer` | — |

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

### BUG-001 — Pre-existing `clippy::approx_constant` error in `j2e-kicad` test
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-kicad`
- **Location**: `crates/j2e-kicad/tests/kicad_tests.rs:80`
- **Discovered In**: Sprint `studio-edit-ux` / Branch `lead/studio-edit-ux` by `lead-architect`
- **Repro / Evidence**: `cargo clippy --workspace --all-targets` fails with `error: approximate value of f{32, 64}::consts::PI found` on `Some(3.14)`.
- **Suggested Fix**: Use a non-PI test float (e.g. `3.25`) or `#[allow(clippy::approx_constant)]` on the S-expression float parsing test.
- **History**:
  - `2026-12-10`: `OPEN` — Observed during `j2e-eda-verify` workspace clippy gate on `lead/studio-edit-ux`.

### BUG-002 — Minor `clippy::useless_conversion` warning in `j2e-core`
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-core`
- **Location**: `crates/j2e-core/src/netlist.rs:270`
- **Discovered In**: Sprint `studio-edit-ux` / Branch `agent/layout-studio/copy-paste-add-wire-refresh` by `layout-studio-engineer`
- **Repro / Evidence**: `cargo clippy -p j2e-studio --all-targets` emits `warning: explicit call to .into_iter() in function argument accepting IntoIterator` on `rp.into_iter()`.
- **Suggested Fix**: Replace `lp.into_iter().zip(rp.into_iter())` with `lp.into_iter().zip(rp)`.
- **History**:
  - `2026-12-10`: `OPEN` — Reported by `layout-studio-engineer`, logged by `lead-architect` on `lead/studio-edit-ux`.
