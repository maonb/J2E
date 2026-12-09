mao: "0.1"
project: "MCU_USB_SRAM_Bus"
description: "MCU with USB 2.0 differential pair and 8-bit parallel SRAM bus"

rails:
  VBUS_5V: { voltage: "5V", max_current: "500mA" }
  VCC_3V3: { voltage: "3.3V", tolerance: "3%", max_current: "1A" }
  GND:     { reference: true }

parts:
  U1:
    type: "ic"
    lib: "lcsc:C2040"
    pkg: "QFN-56"
    role: "MCU"
    pins: ["VDD1", "VDD2", "GND1", "GND2", "EPAD", "USB_DP", "USB_DN", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"]
  U2:
    type: "ic"
    lib: "mpn:IS62WV5128BLL"
    pkg: "TSOP-32"
    role: "SRAM"
    pins: ["VDD", "GND", "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"]
  J1:
    type: "conn"
    lib: "kicad:Connector_USB:USB_C_Receptacle_USB2.0"
    pkg: "USB_C_SMD"
    role: "USB_IO"
    pins: ["VBUS", "GND", "DP", "DN"]
  C1: { type: "cap", val: "100nF", pkg: "0402", role: "Decoupling", pins: ["1", "2"] }
  C2: { type: "cap", val: "100nF", pkg: "0402", role: "Decoupling", pins: ["1", "2"] }

nets:
  - rail(VBUS_5V) --> J1.VBUS
  - rail(VCC_3V3) --> U1.{VDD1, VDD2}
  - rail(VCC_3V3) --> U2.VDD
  - rail(VCC_3V3) --> C1.1
  - C1.2 --> rail(GND)
  - rail(VCC_3V3) --> C2.1
  - C2.2 --> rail(GND)
  - U1.{GND1, GND2, EPAD} --> rail(GND)
  - U2.GND --> rail(GND)
  - J1.GND --> rail(GND)
  - J1.DP --[USB_DP, diff:USB, Z0:90ohm]--> U1.USB_DP
  - J1.DN --[USB_DN, diff:USB, Z0:90ohm]--> U1.USB_DN
  - U1.D[0..7] ==[SRAM_DATA, match:0.15mm]==> U2.D[0..7]

constraints:
  - type: "diff_pair"
    target: "USB"
    params: { positive: "USB_DP", negative: "USB_DN", impedance: "90ohm", max_skew: "0.15mm" }
  - type: "decouple"
    target: "C1"
    params: { to: "U1.VDD1", max_distance: "1.5mm" }
