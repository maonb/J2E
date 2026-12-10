# J2E Shared Out-of-Scope Bug Tracker (Active Bugs Only)

Single source of truth for **active** bugs discovered by any engineer/subagent **outside the scope of their current session/task**.

> **Rules:**
> 1. **Delete When Fixed**: Once a bug is fixed, verified (`cargo test` / `clippy`), and merged, **`lead-architect` MUST DELETE it completely** (both its row in the Status Summary table and its `### BUG-NNN` section below) so this file stays lean and only contains active bugs. Permanent fix history lives in Git commits and `.ai/history/SPRINT_LOG.md`.
> 2. **Conflict-Free Ownership**: Subagents (`layout-studio-engineer`, `qa-local-worker`) **DO NOT** fix out-of-scope bugs in their current branch and **DO NOT** edit this file concurrently from parallel branches. They report discovered bugs in their handoff report (`Out-of-Scope Bugs Discovered`), and **`lead-architect`** is the single writer on `lead/<feature>`.

---

## Active Bugs Summary

| ID | Severity | Crate / Area | Summary | Status | Reported By |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `BUG-004` | `P2` | `j2e-parts` (`src/mao_part.rs`) | `.mao.part` parser ignores `pins:` single-unit wrapper and per-pin `type:` override documented in `specs/mao-part-v0.1.md`, and does not reject duplicate physical `num` across units | `OPEN` | `qa-local-worker` |
| `BUG-005` | `P3` | `j2e-core` (`src/erc.rs`) | `ERC003` does not validate `PartDef.no_connect` entries against `pins:` / catalog, so typos in `no_connect` pass silently | `OPEN` | `layout-studio-engineer` |
| `BUG-006` | `P2` | `j2e-cli` (`src/main.rs`) | `j2e check` / `layout` / `render` do not yet wire `PartResolver` + `run_erc_with_catalog` + `LayoutOptions.resolved_parts` | `OPEN` | `qa-local-worker` & `layout-studio-engineer` |

**Severity**: `P0` (Crash/Data Loss/Zero-XY Breach) · `P1` (Incorrect EDA/ERC/Layout Output) · `P2` (Edge Case/Perf/UX) · `P3` (Minor/Tech Debt)  
**Active Status**: `OPEN` · `TRIAGED` · `IN_PROGRESS` *(delete entry once fixed & verified)*

---

## Active Bug Details

*(Add new active entries below using the template; DELETE the entry completely once fixed.)*

### BUG-004 — `.mao.part` parser misses `pins:` wrapper, per-pin `type:` override, and duplicate `num` check
- **Severity**: P2 | **Status**: OPEN | **Crate**: `j2e-parts`
- **Location**: `crates/j2e-parts/src/mao_part.rs:L23-L73` vs `specs/mao-part-v0.1.md:L24-L37`
- **Discovered In**: Sprint `parts-core-and-full-pin-ux` / Branch `agent/qa-local/parts-and-100pin-tests` by `qa-local-worker`
- **Repro / Evidence**: Single-unit `.mao.part` files wrapping pin groups under `pins:` or overriding a pin's electrical type via `type: "power_out"` silently drop `pins:`/`type:` instead of parsing them; duplicate physical `num` entries across units are not rejected.
- **Suggested Fix**: Add `#[serde(rename = "type", default)] elec_type: Option<PinElecType>` to `MaoPartPinEntry`, optional `pins: Option<MaoPartUnit>` to `MaoPartDoc`, and a `HashSet` pad-number uniqueness check (unless `shared: true`).
- **Notes**:
  - `2026-12-10`: `OPEN` — Reported by `qa-local-worker`, logged by `lead-architect`.

### BUG-005 — `ERC003` does not validate `PartDef.no_connect` entries against `pins:` / catalog
- **Severity**: P3 | **Status**: OPEN | **Crate**: `j2e-core`
- **Location**: `crates/j2e-core/src/erc.rs:L127-L195`
- **Discovered In**: Sprint `parts-core-and-full-pin-ux` / Branch `agent/layout-studio/full-pins-and-multi-unit` by `layout-studio-engineer`
- **Repro / Evidence**: A typo in `parts.<REF>.no_connect` (e.g. `"PA99"`) passes `run_erc_with_catalog` without triggering `ERC003`.
- **Suggested Fix**: Validate each entry in `part_def.no_connect` against `part_def.pins` / `catalog` with `ERC003`.
- **Notes**:
  - `2026-12-10`: `OPEN` — Reported by `layout-studio-engineer`, logged by `lead-architect`.

### BUG-006 — `j2e-cli` `check` / `layout` / `render` do not yet wire `PartResolver`
- **Severity**: P2 | **Status**: OPEN | **Crate**: `j2e-cli`
- **Location**: `crates/j2e-cli/src/main.rs`
- **Discovered In**: Sprint `parts-core-and-full-pin-ux` by `qa-local-worker` & `layout-studio-engineer`
- **Repro / Evidence**: `j2e check` calls `j2e_core::check_mao_file` (empty catalog), so `ERC009`/`ERC010` and `local:` multi-unit banks only surface in `j2e-studio` and crate tests, not `j2e-cli` yet.
- **Suggested Fix**: Add `j2e-parts` dependency to `j2e-cli` and wire `PartResolver::for_mao_path` into `check`, `layout`, and `render` (scheduled alongside Sprint 2/3 CLI upgrades).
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
