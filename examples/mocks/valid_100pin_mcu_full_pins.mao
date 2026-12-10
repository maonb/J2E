mao: "0.1"
project: "Mock_100Pin_MCU_Full_Pins"
sheet_uid: "a1000100-0000-4000-8000-000000000001"

rails:
  VCC_3V3:
    voltage: "3.3V"
    tolerance: "3%"
    max_current: "1A"
  VBUS_5V:
    voltage: "5V"
    max_current: "500mA"
  GND:
    reference: true

parts:
  U1:
    uid: "a1000100-0000-4000-8000-000000000101"
    type: "ic"
    lib: "local:mcu_100pin_lqfp"
    pkg: "LQFP-100"
    role: "Main_MCU"
    no_connect: ["VBAT", "PE0", "PE1"]
  U2:
    uid: "a1000100-0000-4000-8000-000000000102"
    type: "ic"
    role: "SPI_Flash"
    pins: ["VCC", "GND", "SCK", "MISO", "MOSI", "CS"]
  J1:
    uid: "a1000100-0000-4000-8000-000000000103"
    type: "conn"
    role: "USB_FS_Port"
    pins: ["VBUS", "GND", "DP", "DN"]
  Y1:
    uid: "a1000100-0000-4000-8000-000000000104"
    type: "crystal"
    val: "8MHz"
    role: "HSE_Crystal"
    pins: ["XIN", "GND1", "XOUT", "GND2"]
  C1:
    uid: "a1000100-0000-4000-8000-000000000105"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
    pins: ["1", "2"]
  C2:
    uid: "a1000100-0000-4000-8000-000000000106"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
    pins: ["1", "2"]
  C3:
    uid: "a1000100-0000-4000-8000-000000000107"
    type: "cap"
    val: "100nF"
    pkg: "0402"
    role: "Decoupling"
    pins: ["1", "2"]
  C4:
    uid: "a1000100-0000-4000-8000-000000000108"
    type: "cap"
    val: "2.2uF"
    pkg: "0402"
    role: "VCAP_Filter"
    pins: ["1", "2"]

nets:
  - rail(VCC_3V3) --> U1.{VDDA, VREF_P, VDD_1, VDD_2, VDD_3, VDD_4, VDD_5}
  - U1.{VSSA, VREF_N, VSS_1, VSS_2, VSS_3, VSS_4, VSS_5} --> rail(GND)
  - U1.VCAP_1 --> C4.1
  - C4.2 --> rail(GND)
  - U1.PH0 --[HSE_IN]--> Y1.XIN
  - U1.PH1 --[HSE_OUT]--> Y1.XOUT
  - Y1.{GND1, GND2} --> rail(GND)
  - rail(VCC_3V3) --> U2.VCC
  - U2.GND --> rail(GND)
  - U1.SPI1_SCK --[SPI1_SCK]--> U2.SCK
  - U1.SPI1_MOSI --[SPI1_MOSI]--> U2.MOSI
  - U2.MISO --[SPI1_MISO]--> U1.SPI1_MISO
  - U1.SPI1_NSS --[SPI1_CS]--> U2.CS
  - rail(VBUS_5V) --> J1.VBUS
  - J1.GND --> rail(GND)
  - J1.DP --[USB_DP, diff:USB_FS, Z0:90ohm]--> U1.USB_OTG_FS_DP
  - J1.DN --[USB_DN, diff:USB_FS, Z0:90ohm]--> U1.USB_OTG_FS_DM
  - rail(VCC_3V3) --> C1.1
  - C1.2 --> rail(GND)
  - rail(VCC_3V3) --> C2.1
  - C2.2 --> rail(GND)
  - rail(VCC_3V3) --> C3.1
  - C3.2 --> rail(GND)

constraints:
  - type: "diff_pair"
    target: "USB_FS"
    params:
      positive: "USB_DP"
      negative: "USB_DN"
      impedance: "90ohm"
  - type: "decouple"
    target: "C1"
    params:
      to: "U1.VDD_1"
      max_distance: "2mm"
