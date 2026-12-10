# `.mao.part` Custom Component Specification — v0.1

**`.mao.part`** is J2E's human- and AI-friendly declarative component definition format. It allows engineers (via copy-pasting datasheet pin tables or using the Studio Part Wizard) and AI agents (`j2e part from-datasheet`) to create production-grade schematic symbols and pin-to-pad mappings — even for 100–256+ pin MCUs/FPGAs — **with zero `(x, y)` drawing coordinates**.

`j2e-parts` deterministically compiles any `.mao.part` file into:
1. A canonical `ResolvedPart` (exact `Pin Name <-> Physical Pad Number`, `PinElecType`, Multi-Unit banks, pin-swap groups).
2. A standard `100 mil (2.54mm)` grid-aligned KiCad 8/9 `(symbol ...)` S-expression inside `libs/j2e_project.kicad_sym`.
3. A compact ~15-line **AI Digest Card** (`j2e part info <part> --ai`) for fast LLM schematic reasoning.

---

## 1. Single-Unit Component Example

```yaml
mao_part: "0.1"
name: "TPS54331DR"
description: "3.5V to 28V Input, 3A Step-Down Converter"
mpn: "TPS54331DR"
manufacturer: "Texas Instruments"
lcsc: "C9865"
datasheet: "https://www.ti.com/lit/gpn/tps54331"
footprint: "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"

pins:
  power_in:
    - { num: "2", name: "VIN" }
  power_gnd:
    - { num: "6", name: "GND" }
  inputs:
    - { num: "5", name: "ENA" }
    - { num: "4", name: "VSENSE" }
    - { num: "3", name: "SS" }
    - { num: "7", name: "COMP" }
  outputs:
    - { num: "1", name: "BOOT", type: "passive" }
    - { num: "8", name: "PH",   type: "power_out" }
```

---

## 2. Multi-Unit High-Pin-Count IC Example (64–256+ Pins)

Large ICs organize pins into functional `units` so both `j2e-studio` and exported KiCad schematics display clean, readable sub-symbols (`U1A`, `U1B`, `U1C`...) with **100% of pins visible and interactive**:

```yaml
mao_part: "0.1"
name: "STM32G071CBT6"
description: "Arm Cortex-M0+ 64MHz MCU, 128KB Flash, 36KB RAM"
mpn: "STM32G071CBT6"
lcsc: "C529332"
footprint: "Package_QFP:LQFP-48_7x7mm_P0.5mm"

units:
  1:
    title: "Power & Clocks"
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
    title: "GPIO Port A"
    io:
      - { num: "10", name: "PA0", alt: ["USART2_CTS", "ADC_IN0"], swap: "GPIOA" }
      - { num: "11", name: "PA1", alt: ["USART2_RTS", "ADC_IN1"], swap: "GPIOA" }
      - { num: "30", name: "PA9", alt: ["USART1_TX", "I2C1_SCL"], swap: "GPIOA" }
      - { num: "31", name: "PA10", alt: ["USART1_RX", "I2C1_SDA"], swap: "GPIOA" }
```

---

## 3. Pin Group & Electrical Type Defaults

| Group Key | Symbol Side Placement | Default `PinElecType` |
| :--- | :--- | :--- |
| `power_in` | Top (or Left on multi-rail) | `power_in` |
| `power_gnd` | Bottom | `power_in` (reference/ground) |
| `inputs` | Left | `input` |
| `outputs` | Right | `output` |
| `io` | Right (or balanced Left/Right) | `bidirectional` |
| `passive` | Left / Right | `passive` |
| `nc` | Hidden or flagged `no_connect` | `no_connect` |

Each pin entry supports:
- `num` *(required)*: Exact physical package pin/pad identifier (`"1"`, `"8"`, `"EP"`, `"A12"`).
- `name` *(required)*: Primary semantic name used in `.mao` wiring (`U1.<name>`).
- `type` *(optional)*: Explicit `PinElecType` override (`input`, `output`, `bidirectional`, `tri_state`, `passive`, `power_in`, `power_out`, `open_collector`, `open_emitter`, `no_connect`).
- `alt` *(optional)*: Alternate function names searchable in `j2e-studio` Pinout Inspector.
- `swap` *(optional)*: Logical pin-swap group ID for future AI PCB routing optimization.

---

## 4. Validation Rules (`j2e part check`)

1. **Zero-XY Compliance:** `.mao.part` files NEVER contain `(x, y)` coordinates or graphical stroke primitives.
2. **Unique Physical Pad Numbers:** Duplicate `num` entries across units are rejected unless explicitly marked `shared: true` (e.g., shared supply pins).
3. **Footprint Pad Parity:** When the target `.kicad_mod` footprint is present, `j2e-parts` verifies every declared `num` maps to an existing physical pad on the footprint.
