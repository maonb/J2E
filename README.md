# J2E — AI-Native Electronic Design Automation (`.mao`)

**J2E** (*Junction-to-Engine*) is an open-source, AI-native EDA platform built in Rust.
It treats hardware design as code: circuits are described in the human-readable,
Git-friendly **`.mao`** format (YAML + a Mermaid-like wiring DSL), then automatically
laid out, checked (ERC), rendered, and exchanged with KiCad.

The core design philosophy combines **AI-First Speed** with **First-Class Human Co-Design**:
1. **Strict Zero-XY Rule**: Neither `.mao` files nor any schematic sidecar files ever store schematic coordinates or wire geometry — only semantic/electrical connectivity, design constraints, and stable UIDs belong in `.mao`. Just like Mermaid rendered from YAML/JSON, 100% of schematic placement and routing is computed deterministically (`Ctrl+S` or Refresh View regenerates the clean frame), making files ideal for `git diff`/merge, CI/CD, and AI agents.
2. **Dual-Layer Universal Component Hub (`j2e-parts` roadmap)**: AI and engineers write concise semantic `.mao` (`lib: "lcsc:C9865"`, `lib: "kicad:Device:R"`, or custom `.mao.part`) and wire by functional pin names (`U1.VIN`, `U2.PB6`), while the Rust compiler resolves authentic KiCad/LCSC symbols, exact physical pin numbers, electrical types, and PCB pad geometry underneath.
3. **100% Interactive Pin UX & Live KiCad Companion Sync**: High-pin-count ICs (64–200+ pins) expose all connected and unconnected pins cleanly via Multi-Unit banks and searchable pin inspectors in **J2E Studio**, while saving (`Ctrl+S`) keeps a companion **KiCad 8/9 project** (`kicad/`) live-synced with real symbols, real pin numbers, and footprints ready for instant `F8` PCB layout.

## Screenshots

| Buck converter (3V3) | Interactive Studio (GPU) |
|---|---|
| ![Buck 3V3](examples/out/02_buck_3v3.png) | ![Studio](examples/out/kicad_editor_ui.png) |

## Features

- **`.mao` format** — YAML declarations (rails, parts, constraints) + wiring DSL
  (`R1.2 --[LED_ANODE]--> D1.A`), hierarchical sheets, stable UIDs, zero coordinates.
- **Netlist compiler & ERC** — resolves nets, flags errors/warnings (unconnected pins,
  duplicate refs, rail misuse, …) with machine-readable JSON output.
- **Automatic schematic layout** — deterministic placer + router producing a clean
  `SchematicScene` (symbols, wires, labels) with collision-avoiding label placement.
- **KiCad bridge** — import `.kicad_sch` → `.mao` and export `.mao` → KiCad 8/9
  `.kicad_sch` (UUIDs preserved on import).
- **SVG & headless PNG rendering** — render any `.mao` to a standalone SVG diagram or a
  GPU-rendered PNG snapshot (great for CI visual diffs).
- **J2E Studio** — native GPU-rendered interactive schematic viewer/editor built on
  [anomalyco/rune](https://github.com/anomalyco/rune) (Wayland/X11), with zoom,
  spotlight, selection, and hover.

## Architecture

| Crate | Description |
|---|---|
| `j2e-core` | `.mao` parser (AST), netlist compiler, ERC (`ERC001`–`ERC010`), wiring DSL |
| `j2e-parts` *(Phase 2)* | Universal component resolver (`kicad:`, `lcsc:`, `mpn:`, `.mao.part`), `j2e.lock`, AI Digest Card & PCB pad geometry |
| `j2e-kicad` | KiCad `.kicad_sch` S-expression import/export & live companion project sync |
| `j2e-sch-layout` | Deterministic schematic auto-layout (Multi-Unit IC banks, placer, router, scene, SVG) |
| `j2e-studio` | GPU interactive editor + headless PNG renderer (`anomalyco/rune`) |
| `j2e-cli` | `j2e` command-line interface tying it all together |

## Quick Start

### Prerequisites

- Rust (stable, edition 2021)
- For `j2e-studio` (GUI): Linux with Wayland or X11 + a GPU (Vulkan);
  the CLI / SVG / PNG headless paths work anywhere.

### Build

```bash
# Whole workspace (CLI + Studio)
cargo build --release

# Or just the interactive viewer (recommended for smooth 60fps on large schematics)
cargo build --release -p j2e-studio
```

### Run

```bash
# Open a .mao file in the interactive GPU viewer
./target/release/j2e-studio examples/02_buck_3v3.mao

# Or via the CLI
cargo run -p j2e -- view examples/02_buck_3v3.mao

# Quick debug build & run while developing
cargo run -p j2e-studio -- examples/02_buck_3v3.mao
```

### CLI

```bash
j2e parse       <file.mao>            # parse & show AST summary (--json)
j2e check       <file.mao>            # compile netlist + run ERC (--json)
j2e netlist     <file.mao>            # inspect resolved electrical netlist (--json)
j2e layout      <file.mao>            # compute auto layout (--json for full scene)
j2e render      <file.mao> -o out.svg # render standalone SVG diagram
j2e import-kicad in.kicad_sch -o out.mao
j2e export-kicad in.mao -o out.kicad_sch
j2e view        <file.mao>            # open interactive GPU viewer
j2e snap        <file.mao> -o out.png # headless GPU PNG snapshot
```

### Example `.mao`

```yaml
mao: "0.1"
project: "LED_Indicator_5V"
description: "Simple 5V power indicator LED with current-limiting resistor"

rails:
  VCC_5V: { voltage: "5V", max_current: "100mA" }
  GND:    { reference: true }

parts:
  R1: { type: "res", val: "330", pkg: "0603", role: "Current_Limit", pins: ["1", "2"] }
  D1: { type: "led", val: "Green", pkg: "0603", role: "Power_LED", pins: ["A", "K"] }

nets:
  - rail(VCC_5V) --> R1.1
  - R1.2 --[LED_ANODE]--> D1.A
  - D1.K --> rail(GND)
```

See [`specs/mao-v0.1.md`](specs/mao-v0.1.md) and [`specs/mao-part-v0.1.md`](specs/mao-part-v0.1.md) for format specifications,
[`docs/PARTS_AND_CODESIGN_PLAN.md`](docs/PARTS_AND_CODESIGN_PLAN.md) for the Universal Component Hub & Human+AI Co-Design blueprint, and
[`docs/MASTER_PLAN.md`](docs/MASTER_PLAN.md) for the long-term roadmap.

## Examples

- [`examples/`](examples/) — small circuits (`01_led_blink`, `02_buck_3v3`, `03_usb_mcu`)
  with rendered SVG/PNG outputs in `examples/out/`.

## Development

```bash
# Run all tests
cargo test --workspace

# Run tests for a single crate
cargo test -p j2e-core

# Lint
cargo clippy --workspace
```

## Roadmap

J2E is currently in **Phase 1 (Foundation & Schematic MVP)** of a 36-month,
6-phase plan. See [`docs/MASTER_PLAN.md`](docs/MASTER_PLAN.md) for the full
long-term strategy: `.mao.pcb` high-speed PCB engine, physics sign-off
(SI/PI/Thermal/SPICE/EMC), RL layout gym, and the Open Circuit Registry.

## Contributing

Contributions are welcome! Please:

1. Fork the repository and create a feature branch.
2. Keep the **Strict Zero-XY Rule** intact — never store schematic coordinates in `.mao` or any schematic sidecar file.
3. Add tests for new functionality (`cargo test --workspace` must pass).
4. Open a Pull Request with a clear description of the change.

## License

Apache-2.0 — see [LICENSE](LICENSE).
