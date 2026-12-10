---
description: J2E architecture, Zero-XY Rule, Human+AI Co-Design, 100% interactive pin UX, Live KiCad Sync, and 6-crate Rust boundaries
---

# J2E Architecture, Zero-XY & Human+AI Co-Design Invariants

## 1. The Immutable Zero-XY Rule (No Schematic XY / No Sidecar Files)
- **Never store schematic XY in ANY `.mao` or `.mao.part` file**: Neither `.mao` / `.mao.part` files NOR any companion/sidecar layout files (no `.j2e-layout.json` or coordinate cache) may ever persist schematic coordinates (`x`, `y`, `pos`, `position`, `coords`, `rotation`, `angle`, `wire_points`, `segments`, `bbox`).
- **Platform-computed view (Mermaid-style from YAML/JSON)**: All schematic placement, routing, and rendering belong 100% to `j2e-sch-layout` and `j2e-studio` deterministically from semantic `.mao` alone. Interactive drags/rotations are ephemeral in-memory view state; saving (`Ctrl+S`) writes pure semantic `.mao` (preserving `# comments`) and regenerates the clean deterministic frame.
- Any KiCad import (`j2e-kicad`) MUST strip schematic coordinates while preserving component/sheet UUIDs into `uid` and `sheet_uid`.

## 2. Stable UIDs & Always-In-Sync KiCad Companion (`kicad/`)
- Every part (`parts.<REF>.uid`) and sheet (`sheet_uid`) keeps a stable UID across refdes renames and KiCad round-trips. Never silently drop `uid` fields.
- Saving `.mao` in `j2e-studio` (`Ctrl+S`) or `j2e sync` keeps the companion `kicad/` project (`.kicad_pro`, `sym/fp-lib-table`, `.kicad_sch`) live-synced using authentic KiCad/LCSC symbols, real physical pin numbers, and footprints ready for KiCad PCB `F8`.
- Reverse sync (`import-kicad --sync`) matches components by `uid` so human edits made in KiCad update `.mao` without losing J2E `role`, `constraints`, wire attributes, or `# comments`.

## 3. Dual-Layer Component Hub & 100% Interactive Pin UX
- **Dual-Layer Simplicity**: Keep `.mao` concise for AI and humans (`lib: "lcsc:..."`, `kicad:...`, `mpn:...`, `local:...` + semantic pin names like `U1.VIN`), while `j2e-parts` resolves full symbols, physical pin-to-pad mappings, `PinElecType`, 15-line AI Digest Cards, and normalized PCB pad geometry `(dx, dy, w, h)` locked in `j2e.lock`.
- **Never Hide Unconnected Pins in Edit Mode**: High-pin-count ICs (64–256+ pins) MUST render 100% of connected and unconnected pins in `j2e-studio` (organized into readable Multi-Unit / Functional Banks `U1A`, `U1B`..., with searchable pin inspectors and `no_connect` `×` markers) so human engineers can wire any free pin directly. Folding unused pins is strictly an opt-in documentation view toggle.

## 4. Crate Boundaries (6-Crate Architecture — see `docs/PARTS_AND_CODESIGN_PLAN.md`)
- `j2e-core`: Pure domain logic (`.mao` YAML + wiring DSL parser, AST, netlist compiler, ERC `ERC001`–`ERC010`). No GUI or rendering dependencies.
- `j2e-parts`: Universal component resolver (`kicad:`, `lcsc:`, `mpn:`, `.mao.part`), offline `libs/` cache + `j2e.lock`, AI Digest Card, and `NormalizedFootprint` PCB pad geometry extractor. Depends on `j2e-core`.
- `j2e-kicad`: S-expression parser, authentic symbol/pin-number KiCad 8/9 `.kicad_sch` + companion project emitter, and `uid`-based `--sync` bridge. Depends on `j2e-core`, `j2e-parts`, `j2e-sch-layout`.
- `j2e-sch-layout`: Deterministic Multi-Unit placer, router, `SchematicScene`, `LayoutOptions`, symbol geometry, SVG emitter. Depends on `j2e-core` (and `j2e-parts` metadata).
- `j2e-studio`: Native GPU editor & headless PNG renderer (`anomalyco/rune`) with 100% pin wiring UX, Component Browser, and Live KiCad Companion Sync. Depends on `j2e-core`, `j2e-parts`, `j2e-sch-layout`, `j2e-kicad`.
- `j2e-cli`: Thin CLI orchestration (`init`, `parse`, `check`, `netlist`, `part`, `sync`, `layout`, `render`, `import-kicad`, `export-kicad`, `view`, `snap`).
