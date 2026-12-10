mao: "0.1"
project: "Mock_ERC009_Output_Conflict"
sheet_uid: "a1000009-0000-4000-8000-000000000001"

rails:
  VCC_3V3: { voltage: "3.3V" }
  GND: { reference: true }

parts:
  U1:
    uid: "a1000009-0000-4000-8000-000000000002"
    type: "ic"
    lib: "local:stm32g071_64pin"
    role: "Primary_MCU"
    no_connect: ["VBAT"]
  U2:
    uid: "a1000009-0000-4000-8000-000000000003"
    type: "ic"
    lib: "local:stm32g071_64pin"
    role: "Secondary_MCU"
    no_connect: ["VBAT"]

nets:
  - rail(VCC_3V3) --> U1.{VDDA, VDD_1, VDD_2, VDDIO2}
  - U1.{VSSA, VSS_1, VSS_2} --> rail(GND)
  - rail(VCC_3V3) --> U2.{VDDA, VDD_1, VDD_2, VDDIO2}
  - U2.{VSSA, VSS_1, VSS_2} --> rail(GND)
  - U1.PF1 --[OSC_CONFLICT]--> U2.PF1
