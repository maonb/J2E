# J2E Platform (`.mao`) — Master Plan & Chiến Lược Dài Hạn (Enterprise-Grade AI-Native EDA)

> **Tầm nhìn dài hạn:** Xây dựng **J2E (*Junction-to-Engine / Just-in-Time Electronic Engine*)** trở thành nền tảng EDA mã nguồn mở thế hệ mới — có năng lực kỹ thuật tương đương các hệ thống thương mại hàng đầu (Cadence Allegro, Siemens Xpedition, Altium 365, Ansys SI/PI), nhưng được kiến trúc lại hoàn toàn từ gốc bằng **Rust + GPU (`anomalyco/rune`) + AI/RL** để biến thiết kế phần cứng từ quy trình thủ công kéo thả chậm chạp thành **quy trình kỹ thuật tự động hóa, kiểm chứng bằng vật lý, và quản trị như phần mềm (Hardware-as-Code)**.

---

## 1. Triết lý & 5 Trụ cột công nghệ của J2E

Để làm được những bo mạch phức tạp cấp tập đoàn (Mainboard PC, Server Motherboard, Card tăng tốc AI, Bo mạch Automotive/Aerospace, Hệ thống Multi-Board 12–32 lớp), J2E đặt cược vào 5 trụ cột công nghệ không thỏa hiệp:

1. **AI-First Semantic IR (`.mao` & `.mao.pcb`) & Nguyên tắc Zero-XY + UID:**
   - **Nguyên tắc bất di bất dịch (Zero-XY Principle):** File `.mao` **KHÔNG BAO GIỜ** lưu tọa độ `(x, y)` vị trí linh kiện, góc xoay hiển thị hay tọa độ từng đoạn dây nguyên lý. Mọi chỉnh sửa trên UI chỉ ánh xạ **ngữ nghĩa và sự liên kết điện học** vào `.mao`; việc hiển thị & bố trí sơ đồ hoàn toàn do Engine/UI đảm nhiệm.
   - **Định danh duy nhất (`uid`):** Mọi linh kiện (`parts.<REF>.uid`) và bản vẽ (`sheet_uid`) đều mang **UID duy nhất** (giữ nguyên UUID từ KiCad khi import hoặc tự sinh tất định) để liên kết nhiều schematic/multi-board với nhau, bảo toàn danh tính linh kiện ngay cả khi đổi `Refdes`, và đồng bộ 1-1 với PCB/PLM.
   - Tách biệt hoàn toàn *ý định kỹ thuật* khỏi *hình học tọa độ*, giúp AI Agent và kỹ sư làm việc chung trên một chuẩn văn bản sạch, hỗ trợ Git diff/merge/CI-CD.
2. **Pure Rust High-Performance Core:** Toàn bộ Parser, Netlist Graph, Spatial R-Tree, Physics Solver, DRC/ERC và RL Environment viết bằng Rust — đạt hiệu năng tính toán song song đa nhân (Rayon/SIMD) và an toàn bộ nhớ tuyệt đối.
3. **Native GPU UI & Deterministic Headless (`anomalyco/rune`):** Một codebase UI duy nhất chạy mượt 120fps+ trên Linux/macOS/Windows/Web, đồng thời chạy Headless để AI tự "nhìn" (render PNG) và chạy kiểm thử giao diện tự động trong CI/CD.
4. **Physics-Grounded Sign-Off (SI / PI / Thermal / SPICE / EMC):** Không chỉ "đi dây cho thông", J2E tích hợp bộ giải vật lý để đảm bảo mạch chạy thật ở tốc độ cao (DDR5, PCIe Gen5/6, 100G SerDes, nguồn VRM trăm Ampe).
5. **Hybrid RL + Exact Deterministic Solvers:** Dùng Reinforcement Learning (tương tự kiến trúc AlphaChip / Circuit Training) cho các bài toán tổ hợp siêu lớn (Macro Floorplanning, Pin-Swapping, Congestion Routing), kết hợp với thuật toán hình học chính xác của Rust để đảm bảo 0 lỗi DRC.

---

## 2. Kiến trúc hệ thống cấp Tập đoàn (Enterprise Full-Stack Architecture)

```mermaid
flowchart TB
    subgraph Interface["1. Giao diện & Tương tác (Human + AI)"]
        Studio["J2E Studio (Rust + anomalyco/rune)\nDesktop / Web / Headless PNG"]
        MCP["j2e-mcp & Agent SDK\n(Claude, Gemini, Local LLM)"]
        GitCI["Hardware CI/CD CLI\n(PR Visual Diff, Auto ERC/DRC/BOM)"]
    end

    subgraph Language["2. Tầng Ngôn ngữ & Dữ liệu (.mao Ecosystem)"]
        MAO_SCH["Schematic IR (.mao)\nHierarchical, Multi-channel, Variants"]
        MAO_PCB["PCB Spatial IR (.mao.pcb)\nStackup, Zones, High-Speed Rules"]
        MAO_SYS["System Multi-Board IR (.mao.sys)\nBoard-to-Board, Rigid-Flex, Harness"]
        Parts["Universal Component & PLM Hub\n(KiCad, LCSC, DigiKey, AVL, Lifecycle)"]
    end

    subgraph Engines["3. Lõi Tính toán Thuần Rust (Core Engines)"]
        SchEngine["Schematic Core\n(Parser, ERC, Auto-Layout)"]
        PcbEngine["High-Speed PCB Engine\n(HDI, BGA Fanout, Push&Shove, Phase Tuning)"]
        SimEngine["Physics & Sign-Off Engine\n(SPICE, 2.5D Field Solver SI/PI, Thermal, EMC)"]
        RLEngine["Vectorized RL Layout Gym\n(Placement, Pin-Swap, Global Routing AI)"]
    end

    subgraph Fab["4. Sản xuất & Tích hợp Công nghiệp"]
        EDA_Bridge["Bidirectional Bridges\n(KiCad, Altium/Specctra DSN, OrCAD)"]
        FabOut["Manufacturing Sign-Off\n(IPC-2581, ODB++, Gerber X3, STEP, BOM/CPL)"]
        DFM["DFM / DFA / DFT Rule Packs\n(JLCPCB, TTM, AT&S, IPC-2221/6012)"]
    end

    Interface <--> Language
    Language <--> Engines
    Engines --> Fab
```

---

## 3. Phân tích chuyên sâu các năng lực cấp Tập đoàn (Enterprise Capabilities)

### 3.1. Quản trị Hệ thống & Đa Bo mạch (System-Level & Multi-Board Design)
Các sản phẩm lớn (PC, Server, Robot, Xe điện) không bao giờ chỉ có 1 tấm PCB đơn lẻ:
- **Hierarchical & Multi-Channel Reuse:** Khai báo 1 lần khối `VRM_Phase` hoặc `DDR5_Channel`, nhân bản 8–16 kênh với tự động đánh số tham chiếu và kế thừa toàn bộ layout mẫu (layout room copy).
- **Variant Management (EVT / DVT / PVT):** Hỗ trợ biến thể lắp ráp (DNP — Do Not Populate, thay thế giá trị linh kiện theo vùng thị trường/cấu hình RAM) ngay trong cùng 1 file `.mao`.
- **Multi-Board & Rigid-Flex (`.mao.sys`):** Mô tả kết nối giữa Mainboard ↔ Daughterboard ↔ Backplane ↔ Dây cáp (Harness). Tự động kiểm tra chéo chân connector (pin-to-pin mating check), tránh lỗi cắm ngược TX/RX hay chập nguồn giữa hai bo mạch khác nhau.
- **MCAD Co-Design (3D Mechanical Sync):** Đồng bộ 2 chiều với hệ thống cơ khí (STEP AP242 / IDX) để kiểm tra va chạm vỏ máy, tản nhiệt, vị trí ốc vít và cổng I/O.

### 3.2. Động cơ Layout PCB Tốc độ cao & Mật độ cao (HDI & High-Speed Engine)
Để thiết kế được Mainboard PC / Card đồ họa / Server:
- **Advanced Stackup & HDI (4 → 32+ lớp):** Hỗ trợ Blind/Buried/Stacked Microvias, Via-in-Pad (VIPPO), Backdrilling (khoan bỏ stub via cho tín hiệu 28G–112G PAM4), quản lý vật liệu cao tần (FR4, Megtron 6/7, Rogers).
- **Delay-Based Tuning (Không chỉ đo độ dài mm):** Ở tốc độ DDR5/PCIe Gen5, khớp chiều dài hình học là chưa đủ. Engine phải tính **thời gian truyền sóng (propagation delay theo picosecond)** dựa trên hằng số điện môi $D_k$ từng lớp, bù độ trễ qua via, và hỗ trợ đi dây góc nghiêng (zig-zag) chống hiệu ứng sợi thủy tinh (*fiber-weave skew*).
- **Automated BGA Escape & Pin-Swapping:** Tự động bứt dây (fanout) cho BGA pitch 0.35mm–0.8mm; tích hợp thuật toán tối ưu **hoán đổi chân (Pin/Gate/Byte-Lane Swapping)** với FPGA/SoC để giảm số lớp PCB và gỡ rối chéo dây.
- **Push-and-Shove Gridless Router + Copper Planes:** Bộ đi dây không lưới (gridless) có khả năng đẩy dạt dây/via xung quanh theo thời gian thực, hỗ trợ cặp vi sai (differential pair dynamic phase tuning), tự động chèn via khâu đất (ground stitching/via fencing cho RF), teardrop và dynamic copper pour.

### 3.3. Động cơ Mô phỏng Vật lý & Kiểm chứng (SI / PI / Thermal / EMC)
Sự khác biệt lớn nhất giữa mạch "chạy hên xui" và mạch "công nghiệp chạy ổn định hàng triệu bản":
- **SPICE & Mixed-Signal Simulation (`j2e-sim`):** Tự động biên dịch khối mạch `.mao` sang netlist cho **ngspice / Xyce** (mô phỏng song song), hỗ trợ quét Monte Carlo (phân tích sai số linh kiện 1%/5%), phân tích điểm làm việc DC/AC/Transient.
- **Signal Integrity (SI — 2D/2.5D Field Solver viết bằng Rust):**
  - Giải phương trình Maxwell mặt cắt (BEM/FEM) tính chính xác trở kháng đơn $Z_0$, vi sai $Z_{\text{diff}}$, ma trận RLCG.
  - Mô phỏng xuyên âm (Crosstalk NEXT/FEXT), suy hao chèn/phản xạ ($S_{21}, S_{11}$), hỗ trợ mô hình **IBIS** để dựng **Eye Diagram** (biểu đồ mắt) trước khi đi in mạch.
- **Power Integrity (PI):**
  - **DC IR-Drop Solver:** Tính bản đồ sụt áp và mật độ dòng điện trên các mặt phẳng nguồn (Power Planes) và từng lỗ Via, cảnh báo điểm nóng cháy mạch ở đường nguồn 50A–200A.
  - **PDN Impedance Optimizer:** Tự động chọn tổ hợp tụ lọc nguồn (0201/0402/MLCC/Bulk) sao cho trở kháng mạng nguồn $Z_{\text{PDN}}(f) < Z_{\text{target}}$ trên toàn dải tần số.
- **Thermal & EMC Pre-Compliance:**
  - Bộ giải truyền nhiệt 3D (đồng dẫn nhiệt + mảng thermal via + đối lưu) ước lượng nhiệt độ bề mặt IC.
  - **Return Path Discontinuity (RPD) Detector:** Tự động bắt lỗi đường tín hiệu tốc độ cao đi cắt ngang khe hở của mặt phẳng tham chiếu (split plane) gây nhiễu EMI.

### 3.4. Hệ sinh thái AI & Reinforcement Learning (`j2e-rl-env` & `j2e-mcp`)
Biến J2E thành nền tảng đi trước thị trường 3–5 năm:
- **Vectorized RL Layout Environment (Thuần Rust):**
  - Thiết kế chuẩn Gymnasium/PettingZoo API nhưng chạy lõi Rust đa luồng (hàng chục nghìn bước/giây).
  - Hàm thưởng (Reward Function) tổng hợp từ vật lý thật: *Half-Perimeter Wirelength (HPWL) + Routing Congestion + DRC Violations + SI Skew + Thermal Balance + Via Count*.
  - Huấn luyện các mô hình chuyên biệt: **GNN (Graph Neural Network) + PPO** cho Macro Floorplanning & Placement; **Diffusion / Transformer** cho gợi ý tuyến dây toàn cục (Global Routing).
- **Synthetic Hardware Data Factory:** Sinh hàng trăm nghìn mạch `.mao` + layout chuẩn hóa từ các quy tắc kỹ thuật để huấn luyện **Open-Weights Foundation Model cho Thiết kế Mạch Điện** (cộng đồng có thể fine-tune bằng GPU cá nhân).
- **Autonomous Hardware Agent Loop:** AI đọc tài liệu yêu cầu (PRD) → chọn linh kiện tối ưu giá/tồn kho → viết `.mao` → chạy ERC & SPICE → viết `.mao.pcb` → gọi RL Placer + Rust Router → chạy SI/PI/DRC → xuất ảnh qua Rune Headless để tự kiểm tra → nộp Pull Request kèm báo cáo kiểm chứng đầy đủ.

### 3.5. Chuỗi cung ứng, Sản xuất (DFM/DFA/DFT) & Hardware DevOps
- **Hardware CI/CD (GitOps cho Phần cứng):**
  - Mỗi commit/PR tự động chạy `j2e ci`: kiểm tra ERC, DRC, DFM, diff hình ảnh sơ đồ & từng lớp PCB (xuất PNG từ Rune Headless), ước tính giá BOM & cảnh báo linh kiện hết hàng (EOL/NRND).
- **Chuẩn xuất sản xuất công nghiệp:** Hỗ trợ đầy đủ **IPC-2581** (chuẩn đơn file hiện đại thay thế Gerber), **ODB++**, Gerber X2/X3, Excellon, BOM (kèm Approved Vendor List — AVL), Pick-and-Place (CPL), IPC-D-356 (test điện), bản vẽ lắp ráp PDF/SVG.
- **Enterprise Governance & Air-Gapped Mode:** Chạy 100% offline/on-premise (kết hợp Local LLM) cho các tập đoàn quốc phòng, bán dẫn, ô tô yêu cầu bảo mật thiết kế tuyệt đối.

---

## 4. Lộ trình phát triển 36 tháng (6 Giai đoạn & Mạch Benchmark)

Mỗi giai đoạn đều được đo lường bằng **một bo mạch thật (Benchmark Hardware)** thiết kế hoàn toàn trên J2E, đem đi gia công và chạy thực tế:

| Giai đoạn | Thời gian | Trọng tâm kỹ thuật | Bo mạch Benchmark kiểm chứng |
| :--- | :--- | :--- | :--- |
| **Phase 1: Foundation & Schematic MVP** | Tháng 1–3 | Spec `.mao` v0.1, `j2e-core` (Parser/AST/ERC), KiCad Bridge (`.kicad_sch`), Auto-Schematic Layout, `j2e-studio` trên `anomalyco/rune` (Desktop/Web/Headless PNG). | Mạch nguồn Buck 3.3V 3A + MCU STM32/RP2040 cơ bản (mở & kiểm tra chéo được trong KiCad). |
| **Phase 2: AI Agent, Parts Hub & SPICE** | Tháng 4–6 | `j2e-mcp` (MCP Server cho AI), Universal `.mao.part` (KiCad + LCSC + Datasheet-to-Part AI), Hierarchical Blocks & Variants, tích hợp mô phỏng **ngspice**, Hardware CI/CD cơ bản. | Bo mạch IoT hoàn chỉnh (ESP32-S3 + USB-C PD + Cảm biến + Bảo vệ ESD) có báo cáo mô phỏng SPICE & CI tự động. |
| **Phase 3: `.mao.pcb` & 2–4 Layer Engine** | Tháng 7–12 | Spec `.mao.pcb` v1.0, Stackup & IPC-2141 Impedance Calculator, R-Tree Spatial Engine, Placement Solver, tích hợp Router + Copper Pour + DRC, xuất KiCad PCB & Gerber/IPC-2581. | **Bo mạch 4 lớp thực tế** (USB High-Speed, Buck-Boost, Ethernet RMII) tự động layout bởi AI + Solver, đặt in chạy thật. |
| **Phase 4: RL Layout Gym & High-Speed 6–8L** | Tháng 13–20 | `j2e-rl-env` (Vectorized RL Placement/Pin-Swap), Rust Gridless Push-and-Shove Router, BGA Fanout (0.5mm–0.8mm), Differential Phase/Delay Tuning, 2.5D SI/PI & RPD Checker. | **Linux SBC / Compute Module Carrier 6–8 lớp** (HDMI, MIPI CSI/DSI, Gigabit Ethernet, PCIe Gen3, nguồn đa pha). |
| **Phase 5: Desktop-Class & Multi-Board Pro** | Tháng 21–30 | HDI 12–16+ lớp (Microvias, Backdrilling), DDR4/DDR5 & PCIe Gen4/5 Sign-off, DC IR-Drop & 3D Thermal Solver, `.mao.sys` Multi-Board & STEP MCAD Sync, DFM/DFA/DFT Rule Packs. | **Bo mạch cỡ Mainboard Mini-ITX / FPGA SoC + DDR4/5** (10–12 lớp) đạt 0 lỗi DRC/SI/PI. |
| **Phase 6: Enterprise & Open Ecosystem** | Tháng 31–36 | Open Circuit Registry (`pkg.j2e.dev` cho các khối mạch `.mao` đã kiểm chứng), Open-Weights RL/Layout Model, Enterprise PLM/AVL Governance, Plugin SDK & Cộng đồng quốc tế. | Hệ sinh thái mở chuẩn công nghiệp, doanh nghiệp & tập đoàn có thể triển khai on-premise. |

---

## 5. Chiến lược Open-Source & Xây dựng Cộng đồng

1. **Giấy phép (Licensing):**
   - **Apache 2.0 / MIT** cho đặc tả chuẩn `.mao`, `j2e-core`, `j2e-kicad`, `j2e-mcp` → Tạo độ phủ tối đa, để các trường đại học, startup, và tập đoàn lớn thoải mái tích hợp mà không sợ rào cản pháp lý.
   - **Open-Core bền vững (nếu thương mại hóa sau này):** Toàn bộ công cụ thiết kế, viewer, router và RL gym là mã nguồn mở; doanh thu doanh nghiệp (nếu cần nuôi team phát triển dài hạn) đến từ Enterprise Server (PLM/ERP integration, Cloud/Cluster GPU RL Training, Support SLA, Private Fab Rule Packs).
2. **Tiêu chuẩn chất lượng kỹ thuật ngay từ dòng code đầu tiên:**
   - Mọi crate trong Rust workspace đều có Unit Test + Property-based Test + Benchmark (Criterion).
   - Thiết kế API sạch, có tài liệu chuẩn (`specs/`, `docs/`), mọi lỗi Parser/ERC/DRC đều trả về mã lỗi có cấu trúc (tương tự `rustc` diagnostics) để cả người và AI đọc hiểu ngay.
3. **Sức mạnh của "Open Circuit Registry":**
   - Giống như `crates.io` của Rust hay `npm` của JS, khi có chuẩn `.mao` ngắn gọn và kiểm chứng được bằng ERC/SPICE, cộng đồng có thể đóng góp hàng nghìn khối mạch chuẩn công nghiệp (`@j2e/vrm-12v-50a`, `@j2e/usb4-retimer`, `@j2e/ddr5-dimm`) — giúp cả con người lẫn AI lắp ráp các hệ thống phức tạp nhanh gấp 100 lần.
