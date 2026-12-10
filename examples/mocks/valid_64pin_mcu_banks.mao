mao: "0.1"
project: "Mock_64Pin_MCU_Banks"
sheet_uid: "a1000064-0000-4000-8000-000000000001"

rails:
  VCC_3V3:
    voltage: "3.3V"
    tolerance: "3%"
    max_current: "500mA"
  GND:
    reference: true

parts:
  U1:
    uid: "a1000064-0000-4000-8000-000000000101"
    type: "ic"
    lib: "local:stm32g071_64pin"
    pkg: "LQFP-64"
    role: "Host_MCU"
    no_connect: ["VBAT", "PC0", "PC1"]
  J1:
    uid: "a1000064-0000-4000-8000-000000000102"
    type: "conn"
    role: "SWD_UART_Header"
    pins: ["VCC", "GND", "SWDIO", "SWCLK", "NRST", "TX", "RX"]
  U2:
    uid: "a1000064-0000-4000-8000-000000000103"
    type: "ic"
    role: "I2C_Sensor"
    pins: ["VCC", "GND", "SCL", "SDA"]
  R1:
    uid: "a1000064-0000-4000-8000-000000000104"
    type: "res"
    val: "4.7k"
    pkg: "0402"
    role: "I2C_Pullup"
  R2:
    uid: "a1000064-0000-4000-8000-000000000105"
    type: "res"
    val: "4.7k"
    pkg: "0402"
    role: "I2C_Pullup"
  C1:
    uid: "a1000064-0000-4000-8000-000000000106"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
  C2:
    uid: "a1000064-0000-4000-8000-000000000107"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"

nets:
  - rail(VCC_3V3) --> U1.{VDDA, VDD_1, VDD_2, VDDIO2}
  - U1.{VSSA, VSS_1, VSS_2} --> rail(GND)
  - rail(VCC_3V3) --> J1.VCC
  - J1.GND --> rail(GND)
  - rail(VCC_3V3) --> U2.VCC
  - U2.GND --> rail(GND)
  - rail(VCC_3V3) --> C1.1
  - C1.2 --> rail(GND)
  - rail(VCC_3V3) --> C2.1
  - C2.2 --> rail(GND)
  - U1.SWDIO --[SWDIO]--> J1.SWDIO
  - U1.PA14 --[SWCLK]--> J1.SWCLK
  - U1.NRST --[NRST]--> J1.NRST
  - U1.PA9 --[UART1_TX]--> J1.RX
  - U1.PA10 --[UART1_RX]--> J1.TX
  - rail(VCC_3V3) --> R1.1
  - R1.2 --[I2C1_SCL]--> U1.PB6
  - U1.PB6 --[I2C1_SCL]--> U2.SCL
  - rail(VCC_3V3) --> R2.1
  - R2.2 --[I2C1_SDA]--> U1.PB7
  - U1.PB7 --[I2C1_SDA]--> U2.SDA

constraints:
  - type: "decouple"
    target: "C1"
    params:
      to: "U1.VDD_1"
      max_distance: "2mm"
