mao: "0.1"
project: "Mock_ERC_Negative_Cases"
sheet_uid: "9f3c2a10-7b4d-4e8a-9c12-000000000901"
description: "Intentional ERC negative test mock (triggers ERC001 undeclared part & ERC002 undeclared rail & ERC006 unused part)"

rails:
  VCC_3V3: { voltage: "3.3V" }
  GND:     { reference: true }

parts:
  R1:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000902"
    type: "res"
    val: "10k"
    pkg: "0402"
    pins: ["1", "2"]
  R_UNUSED:
    uid: "9f3c2a10-7b4d-4e8a-9c12-000000000903"
    type: "res"
    val: "1k"
    pkg: "0402"
    pins: ["1", "2"]

nets:
  - rail(VCC_MISSING) --> R1.1
  - R1.2 --[BROKEN_NET]--> U_MISSING.IN
