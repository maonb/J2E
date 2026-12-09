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
