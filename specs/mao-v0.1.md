# `.mao` File Format Specification — v0.1

**`.mao` (*Modular Autonomous Open-circuit*)** is an AI-native, human-readable, Git-friendly circuit description format combining **YAML** for structured declarations with a **Mermaid-like Wiring DSL** for connectivity and electrical constraints.

> **Core Design Invariants:**
> 1. **Zero-XY Rule:** `.mao` files MUST NEVER store schematic `(x, y)` coordinates, symbol placement positions, or wire segment geometry. UI edits only map semantic & electrical connectivity back into `.mao`.
> 2. **Stable UIDs (`uid` / `sheet_uid`):** Every schematic sheet and every component carries a stable `uid` (preserving KiCad UUIDs on import or deterministically generated) to enable cross-sheet linking, multi-board references, and safe refdes renaming.

---

## 1. Top-Level Structure

```yaml
mao: "0.1"
project: "Project_Name"
sheet_uid: "a1b2c3d4-..."  # optional stable sheet UID for multi-sheet linking
description: "Optional description"

rails:
  <RAIL_NAME>:
    voltage: "3.3V"        # optional
    tolerance: "3%"        # optional
    max_current: "3A"      # optional
    reference: false       # true for GND / reference rail

parts:
  <REFDES>:
    uid: "e5f6a7b8-..."    # stable unique ID across sheets/boards/KiCad
    type: "res"            # passive/generic type: res, cap, ind, diode, led, mosfet, ic, conn, mechanical...
    lib: "mpn:TPS54331DR"  # optional universal component ID (mpn:, lcsc:, kicad:, custom:)
    val: "10k"             # optional value
    pkg: "0402"            # optional package / footprint hint
    role: "Pullup"         # optional semantic role for AI & Auto-Layout
    pins: [1, 2]           # optional explicit pin list for ERC validation
    attrs:                 # optional arbitrary key-value properties (volt, tol, isat, dielec...)
      tol: "1%"

nets:
  - "<wiring statement>"

constraints:
  - type: "decouple"       # decouple, diff_pair, length_match, loop, impedance, clearance
    target: "C1"
    params:
      to: "U1.VDD"
      max_distance: "2mm"
```

---

## 2. Mermaid-like Wiring DSL (`nets`)

Each entry in `nets:` is a single wiring statement describing one or more electrical connections:

### 2.1. Endpoints
| Syntax | Meaning | Example |
| :--- | :--- | :--- |
| `REF.PIN` | Single component pin | `U1.TX`, `R1.1`, `D1.K` |
| `rail(NAME)` | Global power/ground rail | `rail(VCC_3V3)`, `rail(GND)` |
| `REF.{P1, P2, ...}` | Multi-pin group on same part (all shorted to the net) | `U1.{GND1, GND2, EPAD}` |
| `REF.PREFIX[START..END]` | Inclusive bus pin range | `U1.DQ[0..7]` (expands to `DQ0..DQ7`) |

### 2.2. Wire Operators (Edges)
| Operator | Meaning | Example |
| :--- | :--- | :--- |
| `-->` | Direct unnamed net connection | `R1.2 --> D1.A` |
| `--[NET_NAME]-->` | Named net connection | `U1.PA9 --[UART_TX]--> J1.2` |
| `--[NET_NAME, k:v, ...]-->` | Named net with electrical attributes | `J1.DP --[USB_DP, diff:USB, Z0:90ohm]--> U1.DP` |
| `--[k:v, ...]-->` | Unnamed net with attributes | `U1.SW --[high_dvdt:true]--> L1.1` |
| `==[BUS_NAME]==>` | Parallel bus connection (1-to-1 pin mapping) | `U1.D[0..7] ==[DATA_BUS]==> U2.D[0..7]` |
| `==[BUS_NAME, k:v, ...]==>` | Parallel bus with attributes | `U1.DQ[0..15] ==[DDR_DQ, match:0.1mm]==> U3.DQ[0..15]` |

### 2.3. Chaining
Wire statements may chain multiple segments in series:
```text
rail(VCC_3V3) --> R1.1 --> U1.VSENSE --[FB_NODE, sensitive:true]--> R2.1 --> rail(GND)
```
Each operator creates or merges a net between its left and right endpoints. If a named net appears in multiple statements, all endpoints attached to that net name are merged into the same electrical net.

---

## 3. Built-in ERC Rules (v0.1)

| Rule Code | Severity | Description |
| :--- | :--- | :--- |
| `ERC001` | Error | Reference designator in `nets` is not declared in `parts` |
| `ERC002` | Error | `rail(NAME)` is not declared in `rails` |
| `ERC003` | Error | Pin name not found in part's explicit `pins` list (when `pins` is provided) |
| `ERC004` | Error | Bus width mismatch across `==[...]=>` (e.g. `[0..7]` connected to `[0..3]`) |
| `ERC005` | Warning | Floating / single-pin net (net has fewer than 2 connected pins) |
| `ERC006` | Warning | Unused part declared in `parts` with zero connected pins |
| `ERC007` | Warning | No reference rail (`reference: true`, e.g. `GND`) declared in `rails` |
| `ERC008` | Error | Constraint references an unknown part or net |
