# J2E Shared Out-of-Scope Bug Tracker (Active Bugs Only)

Single source of truth for **active** bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Rules:**
> 1. **Delete When Fixed**: Once a bug is fixed, verified (`cargo test` / `clippy`), and merged, **`lead-architect` MUST DELETE it completely** (both its row in the Status Summary table and its `### BUG-NNN` section below) so this file stays lean and only contains active bugs. Permanent fix history lives in Git commits and `.ai/history/SPRINT_LOG.md`.
> 2. **Conflict-Free Ownership**: Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. They report discovered bugs in their handoff report (`Out-of-Scope Bugs Discovered`), and **`lead-architect`** is the single writer on `lead/<feature>`.

---

## Active Bugs Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `BUG-001` | `P1` | `examples/02_buck_3v3.mao` & `j2e-sch-layout` | `02_buck_3v3.mao` edited in Studio lost `U1.VSENSE` / `FB_NODE`, breaking `test_02_buck_3v3_multi_pin_junctions` | `OPEN` | `lead-architect` |
| `BUG-002` | `P3` | `j2e-kicad` (`tests/kicad_tests.rs:L80`) | `clippy::approx_constant` (`3.14`) blocks `cargo clippy --workspace --all-targets` | `OPEN` | `lead-architect` |
| `BUG-003` | `P3` | `j2e-core` (`src/netlist.rs:L270`) | `clippy::useless_conversion` warning on `.zip(rp.into_iter())` | `OPEN` | `lead-architect` |

**Severity**: `P0` (Crash/Data Loss/Zero-XY Breach) · `P1` (Incorrect EDA/ERC/Layout Output) · `P2` (Edge Case/Perf/UX) · `P3` (Minor/Tech Debt)  
**Active Status**: `OPEN` · `TRIAGED` · `IN_PROGRESS` *(delete entry once fixed & verified)*

---

## Active Bug Details

*(Add new active entries below using the template; DELETE the entry completely once fixed.)*

### BUG-001 — `examples/02_buck_3v3.mao` missing `U1.VSENSE` (`FB_NODE`) breaks `layout_tests::test_02_buck_3v3_multi_pin_junctions`
- **Severity**: P1 | **Status**: OPEN | **Crate**: `examples/` & `j2e-sch-layout`
- **Location**: `examples/02_buck_3v3.mao:L114-L130` & `crates/j2e-sch-layout/tests/layout_tests.rs:L130`
- **Discovered In**: Sprint `philosophy-parts-live-sync` / Branch `lead/philosophy-parts-live-sync` by `lead-architect`
- **Repro / Evidence**: `cargo test -p j2e-sch-layout --test layout_tests` fails (`Expected junctions for FB_NODE net`) because commit `746754d` saved an interactive Studio edit of `examples/02_buck_3v3.mao` that disconnected `U1.VSENSE` and removed the `FB_NODE` net name.
- **Suggested Fix**: Restore `U1.VSENSE` feedback connection (`R1.2 --[FB_NODE, sensitive:true]--> U1.VSENSE --[FB_NODE]--> R2.1`) in `examples/02_buck_3v3.mao` (or isolate golden test fixture in `examples/mocks/` so interactive Studio demos on `examples/02_buck_3v3.mao` do not break `layout_tests`).
- **Notes**:
  - `2026-12-10`: `OPEN` — Discovered during workspace verification by `lead-architect`.

### BUG-002 — `clippy::approx_constant` in `crates/j2e-kicad/tests/kicad_tests.rs:L80`
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-kicad`
- **Location**: `crates/j2e-kicad/tests/kicad_tests.rs:L80`
- **Discovered In**: Sprint `philosophy-parts-live-sync` / Branch `lead/philosophy-parts-live-sync` by `lead-architect`
- **Repro / Evidence**: `cargo clippy --workspace --all-targets` fails on `Some(3.14)` (`#[deny(clippy::approx_constant)]`).
- **Suggested Fix**: Use a non-PI test float literal such as `2.54` (standard KiCad mm grid pitch) in the S-expression parser test.
- **Notes**:
  - `2026-12-10`: `OPEN` — Logged by `lead-architect`.

### BUG-003 — `clippy::useless_conversion` in `crates/j2e-core/src/netlist.rs:L270`
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-core`
- **Location**: `crates/j2e-core/src/netlist.rs:L270`
- **Discovered In**: Sprint `philosophy-parts-live-sync` / Branch `lead/philosophy-parts-live-sync` by `lead-architect`
- **Repro / Evidence**: `cargo clippy -p j2e-core` warns on `lp.into_iter().zip(rp.into_iter())`.
- **Suggested Fix**: Simplify to `lp.into_iter().zip(rp)`.
- **Notes**:
  - `2026-12-10`: `OPEN` — Logged by `lead-architect`.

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
