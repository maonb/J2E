# J2E Shared Out-of-Scope Bug Tracker (Active Bugs Only)

Single source of truth for **active** bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Rules:**
> 1. **Delete When Fixed**: Once a bug is fixed, verified (`cargo test` / `clippy`), and merged, **`lead-architect` MUST DELETE it completely** (both its row in the Status Summary table and its `### BUG-NNN` section below) so this file stays lean and only contains active bugs. Permanent fix history lives in Git commits and `.ai/history/SPRINT_LOG.md`.
> 2. **Conflict-Free Ownership**: Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. They report discovered bugs in their handoff report (`Out-of-Scope Bugs Discovered`), and **`lead-architect`** is the single writer on `lead/<feature>`.

---

## Active Bugs Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `BUG-007` | `P2` | `j2e-kicad` (`src/import.rs`) | Multi-unit `PartDef.uid` takes whichever unit appears first in `.kicad_sch` instead of preferring `(unit 1)` UUID | `OPEN` | `qa-local-worker` |
| `BUG-008` | `P3` | `j2e-parts` (`src/mao_part.rs`) | Duplicate physical `num` check is order-dependent when `shared: true` precedes a non-`shared` duplicate | `OPEN` | `qa-local-worker` |

**Severity**: `P0` (Crash/Data Loss/Zero-XY Breach) · `P1` (Incorrect EDA/ERC/Layout Output) · `P2` (Edge Case/Perf/UX) · `P3` (Minor/Tech Debt)  
**Active Status**: `OPEN` · `TRIAGED` · `IN_PROGRESS` *(delete entry once fixed & verified)*

---

## Active Bug Details

*(Add new active entries below using the template; DELETE the entry completely once fixed.)*

### BUG-007 — Multi-unit `PartDef.uid` in `import_kicad_sch_str` depends on unit ordering
- **Severity**: P2 | **Status**: OPEN | **Crate**: `j2e-kicad`
- **Location**: `crates/j2e-kicad/src/import.rs:L455-L460`
- **Discovered In**: Sprint `authentic-kicad-live-sync` / Branch `agent/qa-local/kicad-roundtrip-suite` by `qa-local-worker`
- **Repro / Evidence**: `export.rs` assigns `part.uid` to `(unit 1)` and synthetic UUIDs to `(unit 2+)`, whereas `import.rs` keeps whichever unit appears first in `.kicad_sch`. If KiCad reorders `(unit 2)` before `(unit 1)`, `existing.uid` gets unit 2's synthetic UUID and breaks `uid` matching in `import_kicad_sch_sync`.
- **Suggested Fix**: Prefer `placed_unit == 1`'s `uuid` when merging multi-unit placements of the same `refdes` in `import_kicad_sch_str`.
- **Notes**:
  - `2026-12-10`: `OPEN` — Reported by `qa-local-worker`, logged by `lead-architect`.

### BUG-008 — Order-dependent `shared: true` duplicate physical `num` check in `mao_part.rs`
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-parts`
- **Location**: `crates/j2e-parts/src/mao_part.rs:L116-L119`
- **Discovered In**: Sprint `authentic-kicad-live-sync` / Branch `agent/qa-local/kicad-roundtrip-suite` by `qa-local-worker`
- **Repro / Evidence**: If a pin with `shared: true` is declared before a second pin with the same `num` that omits `shared: true`, `seen_nums` does not reject the second non-`shared` entry.
- **Suggested Fix**: Record all declared `num` values in `seen_nums` and validate `shared` flags uniformly across colliding entries.
- **Notes**:
  - `2026-12-10`: `OPEN` — Reported by `qa-local-worker`, logged by `lead-architect`.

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
