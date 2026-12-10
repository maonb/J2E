mao: "0.1"
project: "Mock_ERC010_Unpowered_VDD"
sheet_uid: "a1000010-0000-4000-8000-000000000001"

rails:
  VCC_3V3: { voltage: "3.3V" }
  GND: { reference: true }

parts:
  U1:
    uid: "a1000010-0000-4000-8000-000000000002"
    type: "ic"
    lib: "local:stm32g071_64pin"
    role: "Host_MCU"
    no_connect: ["VBAT"]
  J1:
    uid: "a1000010-0000-4000-8000-000000000003"
    type: "conn"
    role: "UART_Header"
    pins: ["VCC", "GND", "TX", "RX"]

nets:
  - U1.VDD_1 --> rail(VCC_3V3)
  - U1.VDD_2 --> rail(VCC_3V3)
  - U1.VDDIO2 --> rail(VCC_3V3)
  - U1.VSSA --> rail(GND)
  - U1.VSS_1 --> rail(GND)
  - U1.VSS_2 --> rail(GND)
  - J1.VCC --> rail(VCC_3V3)
  - J1.GND --> rail(GND)
  - U1.PA9 --[UART_TX]--> J1.RX
  - U1.PA10 --[UART_RX]--> J1.TX
