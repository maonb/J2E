---
description: J2E architecture, Zero-XY Rule, stable UID invariant, and 5-crate Rust boundaries
---

# J2E Architecture & Zero-XY Invariant

## 1. The Immutable Zero-XY Rule (No Schematic XY / No Sidecar Files)
- **Never store schematic XY in ANY file**: Neither `.mao` files NOR any companion/sidecar layout files (no `.j2e-layout.json` or coordinate cache) may ever persist schematic coordinates (`x`, `y`, `pos`, `position`, `coords`, `rotation`, `angle`, `wire_points`, `segments`, `bbox`).
- **Platform-computed view (Mermaid-style from YAML/JSON)**: All schematic placement, routing, and rendering belong 100% to `j2e-sch-layout` and `j2e-studio` deterministically from semantic `.mao` alone. Interactive drags/rotations are ephemeral in-memory view state; saving (`Ctrl+S`) writes pure semantic `.mao` and regenerates the clean deterministic frame (same as explicit Refresh View).
- Any KiCad import (`j2e-kicad`) MUST strip schematic coordinates while preserving component/sheet UUIDs into `uid` and `sheet_uid`.

## 2. Stable UIDs
- Every part (`parts.<REF>.uid`) and sheet (`sheet_uid`) keeps a stable UID across refdes renames and KiCad round-trips.
- Never silently drop `uid` fields when transforming AST or exporting.

## 3. Crate Boundaries
- `j2e-core`: Pure domain logic (`.mao` YAML + wiring DSL parser, AST, netlist compiler, ERC `ERC001`–`ERC008`). No GUI or rendering dependencies.
- `j2e-kicad`: S-expression parser & bidirectional KiCad 8/9 `.kicad_sch` bridge. Depends on `j2e-core`.
- `j2e-sch-layout`: Deterministic placer, router, `SchematicScene`, symbol geometry, SVG emitter. Depends on `j2e-core`.
- `j2e-studio`: Native GPU viewer & headless PNG renderer (`anomalyco/rune`). Depends on `j2e-core`, `j2e-sch-layout`.
- `j2e-cli`: Thin CLI orchestration (`parse`, `check`, `netlist`, `layout`, `render`, `import-kicad`, `export-kicad`, `view`, `snap`).
