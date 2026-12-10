---
description: J2E architecture, Zero-XY Rule, stable UID invariant, and 5-crate Rust boundaries
---

# J2E Architecture & Zero-XY Invariant

## 1. The Immutable Zero-XY Rule
- `.mao` files MUST NEVER contain schematic coordinates (`x`, `y`, `pos`, `position`, `coords`, `rotation`, `angle`, `wire_points`, `segments`, `bbox`).
- All visual layout and routing belong strictly in `j2e-sch-layout` and `j2e-studio`, never persisted into `.mao`.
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
