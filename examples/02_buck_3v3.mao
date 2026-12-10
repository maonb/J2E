mao: '0.1'
project: Buck_Converter_3V3_3A
sheet_uid: 358cc197-2cb7-45a3-b752-96015e094c86
description: 12V to 3.3V 3A synchronous buck regulator
rails:
  VIN_12V:
    voltage: 12V
    tolerance: null
    max_current: 2A
    reference: false
  VCC_3V3:
    voltage: 3.3V
    tolerance: 3%
    max_current: 3A
    reference: false
  GND:
    voltage: null
    tolerance: null
    max_current: null
    reference: true
parts:
  U1:
    uid: e9bfde99-6a52-4845-9ab7-7443dfdfee90
    type: ic
    lib: mpn:TPS54331DR
    pkg: SOIC-8
    role: Buck_IC
    pins:
    - VIN
    - PH
    - GND
    - VSENSE
    - ENA
    - COMP
    - BOOT
    - SS
  L1:
    uid: 7ccb9d3f-7cc8-40f1-883a-9aab8349d83a
    type: ind
    val: 4.7uH
    pkg: SMD_6x6
    role: Power_Inductor
    pins:
    - '1'
    - '2'
    attrs:
      isat: 4.5A
  D1:
    uid: 7932432f-315b-41f2-b98e-0bd82b29d481
    type: diode
    val: B340A
    pkg: SMA
    role: Catch_Diode
    pins:
    - A
    - K
  C1:
    uid: 9d8a3f17-9d6d-4f6f-89c7-bd76d51a1556
    type: cap
    val: 10uF
    pkg: '0805'
    role: Input_Cap
    pins:
    - '1'
    - '2'
    attrs:
      volt: 25V
      dielec: X7R
  C2:
    uid: 0eebb31e-2af6-4551-b315-f0ac4c8c0414
    type: cap
    val: 22uF
    pkg: '0805'
    role: Output_Cap
    pins:
    - '1'
    - '2'
    attrs:
      volt: 10V
      dielec: X5R
  R1:
    uid: 423853de-cefa-4b79-97fa-411f6331543a
    type: res
    val: 10k
    pkg: '0402'
    role: FB_Top
    pins:
    - '1'
    - '2'
    attrs:
      tol: 1%
  R2:
    uid: d4d25eae-e5af-4f8f-99bb-e8298accde62
    type: res
    val: 3.16k
    pkg: '0402'
    role: FB_Bot
    pins:
    - '1'
    - '2'
    attrs:
      tol: 1%
  R3:
    uid: c94ce4c8-fbd9-4600-a79a-d8211332482a
    type: res
    val: 3.16k
    pkg: '0402'
    role: FB_Bot
    pins:
    - '1'
    - '2'
    attrs:
      tol: 1%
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
- R2.2 --> rail(GND)
- U1.GND --> rail(GND)
- R2.1 --> R1.2
- R2.2 --> R3.2
- R3.1 --> R2.1
constraints:
- type: decouple
  target: C1
  params:
    to: U1.VIN
    max_distance: 2mm
- type: loop
  target: SW_NODE
  params:
    minimize_area: 'true'
