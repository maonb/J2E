mao: "0.1"
project: "Buck_Converter_3V3_3A"
description: "12V to 3.3V 3A synchronous buck regulator"

rails:
  VIN_12V: { voltage: "12V", max_current: "2A" }
  VCC_3V3: { voltage: "3.3V", tolerance: "3%", max_current: "3A" }
  GND:     { reference: true }

parts:
  U1: { type: "ic", lib: "mpn:TPS54331DR", pkg: "SOIC-8", role: "Buck_IC", pins: ["VIN", "PH", "GND", "VSENSE", "ENA", "COMP", "BOOT", "SS"] }
  L1: { type: "ind", val: "4.7uH", pkg: "SMD_6x6", role: "Power_Inductor", pins: ["1", "2"], attrs: { isat: "4.5A" } }
  D1: { type: "diode", val: "B340A", pkg: "SMA", role: "Catch_Diode", pins: ["A", "K"] }
  C1: { type: "cap", val: "10uF", pkg: "0805", role: "Input_Cap", pins: ["1", "2"], attrs: { volt: "25V", dielec: "X7R" } }
  C2: { type: "cap", val: "22uF", pkg: "0805", role: "Output_Cap", pins: ["1", "2"], attrs: { volt: "10V", dielec: "X5R" } }
  R1: { type: "res", val: "10k", pkg: "0402", role: "FB_Top", pins: ["1", "2"], attrs: { tol: "1%" } }
  R2: { type: "res", val: "3.16k", pkg: "0402", role: "FB_Bot", pins: ["1", "2"], attrs: { tol: "1%" } }

nets:
  - rail(VIN_12V) --> U1.VIN
  - rail(VIN_12V) --> C1.1
  - C1.2 --> rail(GND)
  - U1.PH --[SW_NODE, high_dvdt:true, short_trace:true]--> L1.1
  - U1.PH --[SW_NODE]--> D1.K
  - D1.A --> rail(GND)
  - L1.2 --> rail(VCC_3V3)
  - rail(VCC_3V3) --> C2.1
  - C2.2 --> rail(GND)
  - rail(VCC_3V3) --> R1.1
  - R1.2 --[FB_NODE, sensitive:true]--> U1.VSENSE --[FB_NODE]--> R2.1
  - R2.2 --> rail(GND)
  - U1.GND --> rail(GND)

constraints:
  - type: "decouple"
    target: "C1"
    params: { to: "U1.VIN", max_distance: "2mm" }
  - type: "loop"
    target: "SW_NODE"
    params: { minimize_area: "true" }
