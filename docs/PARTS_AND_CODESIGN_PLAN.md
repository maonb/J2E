# Universal Component Hub (`j2e-parts`), Human+AI Co-Design & Live KiCad Companion Plan

> **Purpose:** Detailed architecture and phased engineering execution plan aligning J2E around **Human + AI Co-Design**, **Global & Custom Component Libraries (`kicad:`, `lcsc:`, `mpn:`, `local:`)**, **100% Interactive Pin Visibility for High-Pin-Count ICs in `j2e-studio`**, **Always-In-Sync KiCad Companion Projects**, and **Physical Pad Geometry Readiness for AI PCB Layout**.

---

## 1. Updated Core Philosophy (The 4 Co-Design Invariants)

J2E is no longer just an "AI circuit generator with a manual KiCad exporter." It is a **Human + AI Co-Design Platform** governed by four working principles that complement the **Strict Zero-XY Rule** and **Stable UIDs**:

1. **Dual-Layer Representation (Thin Semantic `.mao` for AI & Humans, Thick Physical Cache Under the Compiler):**
   - `.mao` remains ultra-concise, comment-preserving, and **100% Zero-XY**. AI agents and engineers wire pins by semantic function (`U1.VIN`, `U1.PH`, `U2.PB6`, `Q1.G`) without ever pasting 100-pin lists or S-expression graphics into `.mao`.
   - Underneath, `j2e-parts` resolves every component against cached real-world symbols and footprints (`.kicad_sym`, `.kicad_mod`, `.step`, `.mao.part`), exposing a **15-line AI Digest Card** to LLMs while feeding exact pin numbers, electrical types, symbol vector graphics, and physical PCB pad coordinates `(dx, dy, w, h)` to ERC, Studio, KiCad, and future AI PCB solvers.
2. **100% Interactive Pin Accessibility in `j2e-studio` (Never Hide Unconnected Pins in Edit Mode):**
   - An engineer dropping or editing a 64-, 100-, or 256-pin MCU/FPGA in `j2e-studio` MUST see and be able to wire **every single pin** (connected and unconnected alike).
   - High-pin-count ICs scale cleanly via **Multi-Unit / Functional Banks** (`U1A` Power, `U1B` Port A/B, `U1C` Comms/Analog), explicit **`no_connect` (`×`) markers**, a searchable **Pinout Inspector** in the sidebar, and an *opt-in* `Fold Unused Pins` view toggle for documentation snapshots (never silently pruning unconnected pins in interactive mode).
3. **Always-In-Sync Live KiCad Companion Project (`Ctrl+S` Updates Both `.mao` and `kicad/`):**
   - A J2E project workspace maintains a live `kicad/` companion folder (`.kicad_pro`, `sym-lib-table`, `fp-lib-table`, `.kicad_sch`) backed by project-local `libs/` and `j2e.lock`.
   - Every save in `j2e-studio` (or `j2e sync`) regenerates `kicad/<project>.kicad_sch` using **authentic embedded KiCad/LCSC `(lib_symbols ...)` graphics, real physical pin numbers, real footprint IDs, `(no_connect ...)` markers, and `(instances ...)` blocks** — ready for instant `F8` (*Update PCB from Schematic*) in KiCad 8/9.
   - Conversely, if an engineer edits `.kicad_sch` in KiCad, **UUID-anchored round-trip sync (`import-kicad --sync`)** merges net/part edits back into `.mao` without wiping J2E-specific `role`, `constraints`, wire attributes, or human `# comments`.
4. **AI PCB Layout Readiness (`NormalizedFootprint` + Human `locked: true` Anchors):**
   - `j2e-parts` extracts normalized physical footprint tensors (courtyard bounding box, pad `(dx, dy)` offsets from component origin, pad dimensions/layers, thermal pads, and pin-swap groups) so future RL/algorithmic PCB engines compute real pad-to-pad physics while respecting human-placed **`locked: true`** anchors.

---

## 2. Target 6-Crate Workspace & Project Directory Layout

### 2.1. Rust Workspace Topology (6 Crates)

```mermaid
flowchart TB
    subgraph CoreLayer["1. Language & Universal Component Layer"]
        Core["j2e-core\n.mao AST (no_connect, comments), Wiring DSL,\nNetlist Compiler, ERC (ERC001-ERC010)"]
        Parts["j2e-parts (NEW CRATE)\nURI Resolver (kicad: | lcsc: | mpn: | local:)\n.kicad_sym/.kicad_mod reader, LCSC/EasyEDA fetcher,\n.mao.part compiler, j2e.lock, AI Digest, NormalizedFootprint"]
    end

    subgraph EngineLayer["2. Deterministic Layout & Live KiCad Bridge"]
        Layout["j2e-sch-layout\nLayoutOptions (ShowAllPins default vs FoldUnused),\nMulti-Unit IC Banks (U1A/U1B...), No-Connect (x) markers"]
        KiCad["j2e-kicad\nFull Companion Project (.kicad_pro, lib-tables, .kicad_sch),\nAuthentic lib_symbols + real Pin Numbers + UID --sync merge"]
    end

    subgraph AppLayer["3. Human & AI Interfaces"]
        Studio["j2e-studio (GPU Editor)\n100% interactive pin wiring, Component Picker (A),\n100-pin Search Inspector, Live KiCad Sync on Ctrl+S"]
        Cli["j2e-cli\nj2e init | part search/add/import/info --ai | sync | check | view"]
    end

    Core --> Parts
    Core --> Layout
    Parts --> Layout
    Parts --> KiCad
    Layout --> KiCad
    Layout --> Studio
    Parts --> Studio
    KiCad --> Studio
    KiCad --> Cli
    Parts --> Cli
```

### 2.2. Standard J2E Project Workspace on Disk

Single standalone `.mao` files continue to work effortlessly (using system KiCad libraries + built-in standard passives), while multi-part boards initialize a reproducible workspace (`j2e init`):

```text
my_board/
├── my_board.mao                 # Canonical Zero-XY source of truth (AI + Human + Git)
├── j2e.lock                     # Deterministic lockfile (part URIs, SHA-256, pin/pad hashes)
├── parts/                       # User-authored custom semantic parts (*.mao.part)
│   └── custom_asic.mao.part
├── libs/                        # Auto-managed offline KiCad-compatible cache
│   ├── j2e_project.kicad_sym    # Aggregated symbols from LCSC / SnapEDA / .mao.part
│   ├── j2e_project.pretty/      # Aggregated footprints (*.kicad_mod)
│   └── 3dmodels/                # Optional *.step / *.wrl models from LCSC/EasyEDA
└── kicad/                       # LIVE COMPANION PROJECT (auto-updated on Studio Ctrl+S / CLI)
    ├── my_board.kicad_pro       # KiCad 8/9 project config
    ├── sym-lib-table            # Maps project libs/ + system KiCad symbol libraries
    ├── fp-lib-table             # Maps project libs/ + system KiCad footprint libraries
    ├── my_board.kicad_sch       # Authentic symbols, real pin numbers, deterministic UUIDs
    └── my_board.kicad_pcb       # Engineer's/AI's PCB file (F8 syncs seamlessly via stable UUIDs)
```

---

## 3. Deep Technical Design by Subsystem

### 3.1. `crates/j2e-parts` — Universal Component Model & Multi-Source Resolver

#### Library URI Schemes (`parts.<REF>.lib`)
| URI Prefix | Source & Behavior | Example |
| :--- | :--- | :--- |
| *(omitted)* | **Smart Passive/Discrete Defaults** inferred from `type` + `pkg` (`res` + `0402` → `Device:R` + `Resistor_SMD:R_0402_1005Metric`) | `type: res, val: 10k, pkg: 0402` |
| `kicad:<Lib>:<Sym>` | Reads directly from installed KiCad 8/9 symbol libraries (`/usr/share/kicad/symbols`, `KICAD8_SYMBOL_DIR`, `KICAD9_SYMBOL_DIR`) or bundled standard `Device` fallback | `kicad:Regulator_Switching:TPS54331D` |
| `lcsc:C<digits>` | Fetches JSON symbol + footprint + 3D model metadata from LCSC/EasyEDA API, converts cleanly into `libs/j2e_project.kicad_sym` & `.pretty/*.kicad_mod`, records in `j2e.lock` | `lcsc:C9865`, `lcsc:C2040` |
| `local:<name>` | Compiles a human- or AI-authored `parts/<name>.mao.part` YAML definition into canonical symbol + KiCad `.kicad_sym` | `local:tps54331_custom` |
| `mpn:<MPN>` | Resolves via `j2e.lock` alias table, local project index, or KiCad/LCSC search (`j2e part add mpn:STM32G071CBT6`) | `mpn:TPS54331DR` |

#### Core Rust Data Structures (`crates/j2e-parts/src/model.rs`)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinElecType {
    Input,
    Output,
    Bidirectional,
    TriState,
    Passive,
    Free,
    Unspecified,
    PowerIn,
    PowerOut,
    OpenCollector,
    OpenEmitter,
    NoConnect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedPin {
    /// Physical pad/pin number on the package (e.g. "1", "8", "A4", "EP").
    pub number: String,
    /// Primary semantic function name used in `.mao` (e.g. "VIN", "PH", "PA9").
    pub name: String,
    /// Optional alternate function aliases (e.g. ["USART1_TX", "TIM1_CH2", "I2C1_SCL"]).
    pub alt_names: Vec<String>,
    pub elec_type: PinElecType,
    /// 1-based functional unit/bank index (`1` for single-unit; `1..=N` for multi-unit ICs).
    pub unit: u32,
    pub unit_title: Option<String>,
    /// Optional logical pin-swap group for future AI PCB routing optimization.
    pub swap_group: Option<String>,
    /// Optional side hint (`left`, `right`, `top`, `bottom`) from `.mao.part` or native symbol.
    pub preferred_side: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadGeometry {
    pub number: String,
    pub dx_mm: f64,
    pub dy_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub is_smd: bool,
    pub is_thermal_pad: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedFootprint {
    pub footprint_id: String,
    pub courtyard_w_mm: f64,
    pub courtyard_h_mm: f64,
    pub pads: IndexMap<String, PadGeometry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedPart {
    pub canonical_uri: String,
    pub kicad_lib_id: String,
    pub mpn: Option<String>,
    pub lcsc: Option<String>,
    pub datasheet: Option<String>,
    pub default_footprint: Option<String>,
    pub unit_count: u32,
    pub pins: Vec<ResolvedPin>,
    /// Raw KiCad `(symbol ...)` S-expression text ready for lossless embedding into `.kicad_sch`.
    pub raw_kicad_symbol_sexpr: Option<String>,
    /// Normalized physical pad coordinates for future AI PCB placement/routing.
    pub footprint_geom: Option<NormalizedFootprint>,
}
```

#### `.mao.part` — Human & AI Custom Component Format (`specs/mao-part-v0.1.md`)
Creating a 100-pin MCU or custom ASIC requires **zero `(x, y)` drawing math** — only grouped pin tables (copy-pasted from a datasheet or extracted by `claude_worker` local GPU):

```yaml
mao_part: "0.1"
name: "STM32G071CBT6"
mpn: "STM32G071CBT6"
lcsc: "C529332"
footprint: "Package_QFP:LQFP-48_7x7mm_P0.5mm"
datasheet: "https://www.st.com/resource/en/datasheet/stm32g071cb.pdf"

units:
  1:
    title: "Power & System"
    power_in:
      - { num: "9",  name: "VDDA" }
      - { num: "24", name: "VDD" }
    power_gnd:
      - { num: "8",  name: "VSSA" }
      - { num: "23", name: "VSS" }
    inputs:
      - { num: "7",  name: "NRST" }
      - { num: "5",  name: "PF0", alt: ["OSC_IN"] }
    outputs:
      - { num: "6",  name: "PF1", alt: ["OSC_OUT"] }
  2:
    title: "GPIO Bank A"
    io:
      - { num: "10", name: "PA0", alt: ["ADC_IN0", "USART2_CTS"], swap: "GPIOA" }
      - { num: "11", name: "PA1", alt: ["ADC_IN1", "USART2_RTS"], swap: "GPIOA" }
      # ... remaining pins ...
```

#### AI Digest Card (`j2e part info <query> --ai`)
Instead of dumping 4,000 lines of `.kicad_sym` coordinates into an LLM's context window, `j2e-parts` generates a ~15-line semantic card:
- Canonical `lib` URI, package summary, pin count, unit breakdown, grouped pin names + electrical roles, and suggested design constraints (`decouple`, `loop`, `diff_pair`).

---

### 3.2. `.mao` Evolution — `no_connect`, Pin Resolution & Comment Preservation (`j2e-core`)

1. **Explicit `no_connect` (`nc`) Support without Breaking Conciseness:**
   - Engineers and AI can mark intentionally unused pins on any component cleanly:
     ```yaml
     parts:
       U2:
         uid: "..."
         lib: "lcsc:C529332"
         role: "Main_MCU"
         no_connect: ["PC13", "PF2"]   # Renders `×` in Studio and `(no_connect ...)` in KiCad!
     ```
2. **Library-Backed Pin & Electrical ERC (`ERC003`, `ERC009`, `ERC010`):**
   - When `PartDef.pins` is omitted in `.mao` (the new default when `lib:` is resolved!), `j2e-core` automatically validates net endpoints against `ResolvedPart.pins` (matching either semantic `pin.name`, physical `pin.number`, or configured alias).
   - **`ERC009` (Error — Pin Electrical Conflict)**: Two `Output` or two `PowerOut` pins shorted on the same net.
   - **`ERC010` (Warning — Unpowered `PowerIn` / Unhandled Required Pin)**: A `PowerIn` pin on an active IC is left completely unconnected (neither wired to a rail/net nor marked in `no_connect`).
3. **Human Comment & Layout Order Preservation:**
   - Add surgical YAML patching / comment preservation when `j2e-studio` or `import-kicad --sync` updates an existing `.mao` file so `# human engineering notes` are never stripped on `Ctrl+S`.

---

### 3.3. High-Pin-Count IC UX in `j2e-sch-layout` & `j2e-studio`

1. **Eliminate Blind Pin Pruning in Interactive Mode (`crates/j2e-sch-layout/src/symbol.rs`):**
   - Replace hardcoded `if part.pins.len() > 16 { prune NC }` with explicit `LayoutOptions`:
     ```rust
     pub struct LayoutOptions {
         /// Default `false` for Studio & KiCad (100% of pins visible & interactive!).
         /// Optional `true` only when user explicitly toggles "Compact Doc View".
         pub fold_unconnected_pins: bool,
         /// Split multi-unit parts (`unit_count > 1` or >32 pins auto-banked) into clean sub-boxes (`U1A`, `U1B`...).
         pub split_multi_unit: bool,
     }
     ```
   - **Auto-Banking for Large Flat Pinouts**: If a 64- or 100-pin IC does not define explicit units, `j2e-sch-layout` deterministically partitions pins into readable functional sub-units (`U1A: Power & Clocks`, `U1B: Port A/B`, `U1C: Signals`, max ~24–28 pins per bank) so no symbol ever becomes an unreadable tower, while **every single unconnected pin has a visible stub, pin number badge, pin name, and clickable snap target**.
2. **Interactive Studio Enhancements (`crates/j2e-studio`):**
   - **Visual Pin States**: Connected pins (solid wire + net highlight), Unconnected free pins (subtle open circle target at pin tip that lights up on hover in `W`/`L`/`P` mode), and `No-Connect` pins (`×` badge toggleable via `X` or right-click).
   - **Sidebar Pinout Search & Quick-Connect (for 100+ Pin Chips)**: Clicking `U1` opens a filterable pin list (`Search: "SPI" / "PA9" / "Free"`). Engineers can click a pin row to pan/zoom straight to that pin on canvas, toggle `No-Connect (×)`, or attach a Net Label / Power Rail directly.
   - **Visual Component Browser (`A` Tool)**: Search installed KiCad libraries, project `libs/`, and cached LCSC parts by keyword/MPN/package with instant pinout preview before dropping onto the canvas.

---

### 3.4. Authentic KiCad Export & Always-In-Sync Companion (`j2e-kicad` + `j2e-studio`)

1. **Authentic `(lib_symbols ...)` & Real Pin Numbers:**
   - When `ResolvedPart` provides `raw_kicad_symbol_sexpr` (from KiCad `.kicad_sym`, LCSC converter, SnapEDA import, or `.mao.part` compiler), `j2e-kicad` embeds the **exact authentic KiCad symbol S-expression** (standard IEEE resistor zig-zag/box, capacitor plates, MOSFET gate/arrow, diode triangle, multi-unit IC graphics, standard `power:GND` / `power:+3V3` symbols).
   - Every wire stub / wire route attaches to the **exact transformed `(lx, ly)` coordinate of the real pin number** on a strict `1.27mm / 2.54mm` (50/100 mil) KiCad grid — zero off-grid warnings in KiCad ERC!
   - Emits complete `(instances (project "..." (path "/<root_uuid>" (reference "U1") (unit 1))))`, `Footprint`, `Datasheet`, `MPN`, and `LCSC` properties, plus `(no_connect (at x y))` for pins in `part.no_connect`.
2. **Full Companion Project Generator (`kicad/`):**
   - Generates/updates `kicad/<project>.kicad_pro`, `kicad/sym-lib-table`, `kicad/fp-lib-table`, and `kicad/<project>.kicad_sch` deterministically.
3. **Live Sync in `j2e-studio`:**
   - On every `Ctrl+S` (and optionally on `.mao` external reload when AI edits `.mao`), `j2e-studio` writes `.mao` AND immediately syncs the companion `.kicad_sch` in `< 20ms`, displaying a status badge `KiCad Synced ✓` in the top bar.
   - **Reverse Sync (`KiCad -> .mao`)**: Watching `kicad/<project>.kicad_sch` detects external KiCad saves and invokes `import_kicad_sch_sync(&existing_mao, &kicad_sch)` — matching components by `uid` (KiCad `uuid`) so human edits made inside KiCad update `.mao` parts/nets while preserving J2E `role`, `constraints`, wire attributes, and `# comments`.

---

## 4. Phased Implementation Plan (4 Sprints — Minimal, Incremental, Zero Bloat)

Each sprint follows J2E's 3-person AI team workflow (`lead/<sprint>` + isolated `agent/<role>/<task>` branches + local GPU `claude_worker` test/mock generation + User merge gate to `main`).

### Sprint 1: `lead/parts-core-and-full-pin-ux` (Foundation & Immediate UX Fix)
**Goal:** Never hide unconnected pins in Studio/KiCad; introduce `j2e-parts` with system KiCad `.kicad_sym` reader, Smart Passive Defaults, and `.mao.part` custom format.

| Owner | Branch | Scope & Deliverables |
| :--- | :--- | :--- |
| **`lead-architect`** | `lead/parts-core-and-full-pin-ux` | 1. Create `crates/j2e-parts`: `ResolvedPart`, `ResolvedPin`, `PinElecType`, `.mao.part` YAML parser/compiler, system KiCad `.kicad_sym` discovery & reader, Smart Defaults (`res`, `cap`, `ind`, `diode`, `led`, `mosfet`, `conn` → authentic KiCad `Device:*` + standard SMD footprints), and `ai_digest()`.<br>2. Update `j2e-core`: add `PartDef.no_connect: Vec<String>`, library-resolved pin validation, and `ERC009` / `ERC010`. |
| **`layout-studio-engineer`** | `agent/layout-studio/full-pins-and-multi-unit` | 1. Refactor `j2e-sch-layout`: add `LayoutOptions` (`fold_unconnected_pins: false` default), Multi-Unit / Auto-Bank rendering (`U1A`, `U1B`...) for 32–200+ pin ICs, pin number + name badges, and `no_connect` (`×`) geometry.<br>2. Upgrade `j2e-studio`: render 100% of unconnected pins with interactive wire/label/power snap targets, `X` shortcut to toggle `no_connect`, optional `Fold Unused` view toggle, and searchable Pinout Inspector in sidebar. |
| **`qa-local-worker`** | `agent/qa-local/parts-and-100pin-tests` | Use `claude_worker` local GPUs to generate:<br>1. `crates/j2e-parts/tests/` (`.mao.part`, `.kicad_sym` parsing, Smart Passive Defaults, AI Digest Card tests).<br>2. 64-pin & 100-pin MCU `.mao` / `.mao.part` mocks verifying 100% pin visibility, multi-unit banking, `no_connect`, and `ERC009`/`ERC010`. |

---

### Sprint 2: `lead/authentic-kicad-live-sync` (True KiCad Parity & Live Companion Sync)
**Goal:** `.mao` edits in Studio or CLI always keep a complete KiCad 8/9 project (`kicad/`) in sync with authentic symbols, real physical pin numbers, and lossless `uid`-based round-trip sync.

| Owner | Branch | Scope & Deliverables |
| :--- | :--- | :--- |
| **`lead-architect`** | `lead/authentic-kicad-live-sync` | 1. Upgrade `j2e-kicad/src/export.rs`: embed authentic `(symbol ...)` S-expressions from `j2e-parts`, map semantic pin names to real physical pin numbers & transformed `(lx, ly)` coordinates on `1.27mm` grid, emit `(instances ...)`, `(no_connect ...)`, `Footprint`/`MPN`/`LCSC` properties, and generate companion `.kicad_pro` + `sym-lib-table` + `fp-lib-table`.<br>2. Add `import_kicad_sch_sync()` in `j2e-kicad/src/import.rs` (UUID-matched diff merge into existing `MaoDocument`, preserving `role`, `constraints`, net attrs) + surgical comment preservation. |
| **`layout-studio-engineer`** | `agent/layout-studio/live-kicad-companion` | 1. Wire Live KiCad Companion Sync into `j2e-studio` (`Ctrl+S` and file reload automatically update companion `.kicad_sch`; watch `.kicad_sch` mtime for one-click/auto reverse sync into `.mao`).<br>2. Map `j2e-sch-layout` ranked topology onto KiCad `2.54mm` grid coordinates so exported schematics reflect clean left-to-right signal flow. |
| **`qa-local-worker`** | `agent/qa-local/kicad-roundtrip-suite` | Build comprehensive round-trip tests (`mao -> kicad_sch -> human edit in kicad_sch -> sync back to mao`), grid-alignment audits (0 off-grid pins), and KiCad 8/9 ERC compatibility fixtures via `claude_worker`. |

---

### Sprint 3: `lead/global-libs-lcsc-and-picker` (500,000+ Global Parts & Studio Part Picker)
**Goal:** Unlock global supplier libraries (`lcsc:Cxxxx`, SnapEDA/UltraLibrarian `.zip`, `j2e.lock`) and visual component picking/creation for humans and AI.

| Owner | Branch | Scope & Deliverables |
| :--- | :--- | :--- |
| **`lead-architect`** | `lead/global-libs-lcsc-and-picker` | 1. Implement LCSC/EasyEDA fetcher & Rust converter in `j2e-parts` (`lcsc:Cxxxx` → `.kicad_sym` + `.kicad_mod` + 3D model metadata cached in `libs/` + `j2e.lock` SHA-256 verification).<br>2. Implement `j2e part import <zip/dir>` for SnapEDA / UltraLibrarian / SamacSys downloads.<br>3. Add `NormalizedFootprint` pad extractor (`dx, dy, w, h`, courtyard, thermal pad) from `.kicad_mod`. |
| **`layout-studio-engineer`** | `agent/layout-studio/part-browser-and-wizard` | 1. Add CLI subcommands in `j2e-cli`: `j2e init`, `j2e part search`, `j2e part add`, `j2e part info --ai`, `j2e sync`.<br>2. Upgrade `j2e-studio` `Place (A)` tool into an interactive Component Picker (search local KiCad + project `libs/` + LCSC cache with live symbol/pin preview) + quick Custom Part Table modal (`.mao.part`). |
| **`qa-local-worker`** | `agent/qa-local/lcsc-converter-fixtures` | Recorded offline LCSC/EasyEDA JSON fixtures (buck IC, RP2040/STM32, USB-C connector, MOSFETs) + `.kicad_mod` pad geometry extraction test suites on `claude_worker`. |

---

### Sprint 4: `lead/ai-datasheet-and-pcb-bridge` (Datasheet-to-Part AI & `.mao.pcb` Prep)
**Goal:** Instant custom IC creation from PDF/text pin tables using local GPUs + physical netlist handoff for AI PCB layout.

| Owner | Branch | Scope & Deliverables |
| :--- | :--- | :--- |
| **`lead-architect`** | `lead/ai-datasheet-and-pcb-bridge` | 1. `j2e part from-datasheet`: structured prompt + deterministic validator (pin count vs footprint pad count, duplicate pad check, power/GND sanity check) generating verified `.mao.part` files.<br>2. Physical PCB handoff graph (`PhysicalBoardGraph` combining `Netlist` constraints + `NormalizedFootprint` pad offsets + `locked: true` human anchor schema for Phase 3 `.mao.pcb`). |
| **`layout-studio-engineer`** | `agent/layout-studio/footprint-preview` | Footprint pad & courtyard preview widget inside `j2e-studio` Inspector so engineers visually verify pin-to-pad mapping (`Pin Name -> Pad #`) right inside the schematic studio. |
| **`qa-local-worker`** | `agent/qa-local/e2e-iot-benchmark` | Full Phase 2 benchmark board (`ESP32-S3 / STM32 + USB-C + Buck 3V3 + I2C Sensors`) tested end-to-end across `.mao`, `j2e-studio` headless PNG, and synced KiCad project (`ERC + PCB F8 netlist parity`). |

---

## 5. Acceptance Criteria for the New Philosophy

1. **AI Speed & Simplicity Preserved:** Writing a 50-part MCU + Buck schematic in `.mao` stays `< 150` lines of clean semantic YAML + wiring DSL, with zero coordinates and zero manual 100-pin lists in `.mao`.
2. **Human First-Class Usability:** Dropping a 100-pin MCU in `j2e-studio` displays every single unconnected pin cleanly across readable functional banks (`U1A`, `U1B`...), searchable and clickable with the Wire (`W`), Label (`L`), Power (`P`), and No-Connect (`X`) tools.
3. **100% KiCad Parity & Live Sync:** Saving in `j2e-studio` (`Ctrl+S`) updates `kicad/<project>.kicad_sch` automatically with genuine KiCad/LCSC symbols, exact physical pin numbers, and real footprints so opening KiCad and pressing `F8` into PCB Editor works identically to a hand-drawn KiCad project.
4. **Lossless Human Round-Trip:** Editing parts/wires in KiCad and syncing back updates `.mao` accurately via `uid` without losing J2E `role`, `constraints`, wire attributes, or human `# comments`.
