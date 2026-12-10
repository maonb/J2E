mao: "0.1"
project: "Mock_SPI_Sensor_3V3"
sheet_uid: "9f3c2a10-7b4d-4e8a-9c12-000000000101"
description: "Zero-XY valid mock: MCU connected to SPI IMU sensor with decoupling and CS pull-up"

rails:
  VCC_3V3: { voltage: "3.3V", tolerance: "3%", max_current: "200mA" }
  GND:     { reference: true }

parts:
  U1:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000201"
    type: "ic"
    lib: "mpn:STM32G031F8P6"
    role: "Host_MCU"
    pins: ["VDD", "VSS", "SCK", "MOSI", "MISO", "CS"]
  U2:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000202"
    type: "ic"
    lib: "mpn:BMI270"
    role: "SPI_IMU"
    pins: ["VDD", "GND", "SCK", "SDI", "SDO", "CSB"]
  C1:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000203"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
    pins: ["1", "2"]
  C2:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000204"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
    pins: ["1", "2"]
  R1:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000205"
    type: "res"
    val: "10k"
    pkg: "0402"
    role: "CS_Pullup"
    pins: ["1", "2"]

nets:
  - rail(VCC_3V3) --> U1.VDD
  - rail(VCC_3V3) --> U2.VDD
  - rail(VCC_3V3) --> C1.1
  - rail(VCC_3V3) --> C2.1
  - rail(VCC_3V3) --> R1.1
  - U1.VSS --> rail(GND)
  - U2.GND --> rail(GND)
  - C1.2 --> rail(GND)
  - C2.2 --> rail(GND)
  - U1.SCK --[SPI_SCK]--> U2.SCK
  - U1.MOSI --[SPI_MOSI]--> U2.SDI
  - U2.SDO --[SPI_MISO]--> U1.MISO
  - U1.CS --[SPI_CS_N]--> U2.CSB
  - R1.2 --[SPI_CS_N]--> U2.CSB

constraints:
  - type: "decouple"
    target: "C1"
    params:
      to: "U1.VDD"
      max_distance: "2mm"
  - type: "decouple"
    target: "C2"
    params:
      to: "U2.VDD"
      max_distance: "2mm"
