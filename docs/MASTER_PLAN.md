# J2E Platform (`.mao`) — Master Plan & Long-Term Strategy (Enterprise-Grade AI-Native EDA)

> **Long-term vision:** Build **J2E (*Junction-to-Engine / Just-in-Time Electronic Engine*)** into a next-generation open-source EDA platform — with technical capability on par with leading commercial systems (Cadence Allegro, Siemens Xpedition, Altium 365, Ansys SI/PI), but architected completely from the ground up with **Rust + GPU (`anomalyco/rune`) + AI/RL** to turn hardware design from a slow, manual drag-and-drop process into an **automated engineering workflow, validated by physics, and governed like software (Hardware-as-Code)**.

---

## 1. J2E Philosophy & the 6 Technology Pillars

To handle enterprise-grade complex boards (PC mainboards, server motherboards, AI accelerator cards, automotive/aerospace boards, 12–32-layer multi-board systems) while keeping **both AI agents and human engineers** extraordinarily productive, J2E bets on 6 non-negotiable technology pillars:

1. **AI-First & Human-Friendly Semantic IR (`.mao` & `.mao.pcb`) + Zero-XY + Stable UIDs:**
   - **The immutable rule (Strict Zero-XY & No-Sidecar Principle):** Neither `.mao` files **NOR any schematic-related sidecar/layout files** ever store component `(x, y)` positions, display rotation angles, or per-segment schematic wire coordinates. Just as Mermaid renders diagrams purely from text/YAML/JSON, 100% of schematic layout and routing is generated deterministically by the platform from semantic `.mao` alone; UI edits only map **semantics and electrical connectivity** into `.mao` (preserving human `# comments`), and saving (`Ctrl+S`) or triggering Refresh View regenerates the clean deterministic frame.
   - **Unique identification (`uid`):** Every component (`parts.<REF>.uid`) and sheet (`sheet_uid`) carries a **unique UID** (preserving KiCad UUIDs on import, or deterministically generated) to link multiple schematics/multi-board designs together, preserve component identity even when `Refdes` changes, and stay 1-1 in sync with KiCad/PCB/PLM.
   - **Dual-Layer Component Abstraction (Thin for AI, Thick Under the Compiler):** AI and engineers write ultra-concise semantic `.mao` using functional pin names (`U1.VIN`, `U1.PH`, `U2.PB6`) and clean library URIs (`kicad:`, `lcsc:`, `mpn:`, `local:`) without pasting 100-pin lists or graphics coordinates. Underneath, `j2e-parts` resolves full real-world symbols, physical pin-to-pad mappings, electrical pin types, and normalized PCB pad geometry `(dx, dy, w, h)` — while serving a 15-line **AI Digest Card** when LLMs query a component.
2. **First-Class Human + AI Co-Design & Always-In-Sync Live KiCad Companion:**
   - **100% Interactive Pin Visibility for High-Pin-Count ICs:** In `j2e-studio`, 64–256+ pin MCUs/FPGAs never hide unconnected pins in edit mode. Large parts organize into readable **Multi-Unit / Functional Banks** (`U1A` Power, `U1B` GPIO...) with searchable pinout inspection, explicit `no_connect` (`×`) toggles, and clickable snap targets on every free pin so humans can wire any pin effortlessly.
   - **Always-In-Sync KiCad Companion Project (`kicad/`):** Saving `.mao` in `j2e-studio` (`Ctrl+S`) or running `j2e sync` automatically updates a complete companion KiCad 8/9 project (`.kicad_pro`, `sym-lib-table`, `fp-lib-table`, `.kicad_sch`) backed by cached `libs/` and `j2e.lock` — embedding authentic KiCad/LCSC symbols, real physical pin numbers, and footprints ready for instant `F8` PCB layout. Conversely, human edits in KiCad sync back into `.mao` via `uid` without losing J2E `role`, `constraints`, or comments.
   - **Human Anchor Protection on PCB (`locked: true`):** When transitioning to `.mao.pcb`, components and critical traces placed/locked by human engineers act as immutable anchors that AI placers/routers respect 100%.
3. **Pure Rust High-Performance Core:** The entire Parser, Component Hub (`j2e-parts`), Netlist Graph, Spatial R-Tree, Physics Solver, DRC/ERC, and RL Environment are written in Rust — delivering multi-core parallel compute performance (Rayon/SIMD) and absolute memory safety.
4. **Native GPU UI & Deterministic Headless (`anomalyco/rune`):** A single UI codebase running smoothly at 120fps+ on Linux/macOS/Windows/Web, while also running headless so AI can "see" (render PNGs) and UI automation tests can run in CI/CD.
5. **Physics-Grounded Sign-Off (SI / PI / Thermal / SPICE / EMC):** Not just "routing that connects" — J2E integrates physics solvers to guarantee the circuit actually works at high speed (DDR5, PCIe Gen5/6, 100G SerDes, hundred-amp VRM power).
6. **Hybrid RL + Exact Deterministic Solvers:** Reinforcement Learning (similar to the AlphaChip / Circuit Training architecture) for ultra-large combinatorial problems (Macro Floorplanning, Pin-Swapping, Congestion Routing), combined with exact Rust geometric algorithms to guarantee 0 DRC violations.

---

## 2. Enterprise Full-Stack System Architecture

```mermaid
flowchart TB
    subgraph Interface["1. Interface & Interaction (Human + AI)"]
        Studio["J2E Studio (Rust + anomalyco/rune)\nDesktop / Web / Headless PNG"]
        MCP["j2e-mcp & Agent SDK\n(Claude, Gemini, Local LLM)"]
        GitCI["Hardware CI/CD CLI\n(PR Visual Diff, Auto ERC/DRC/BOM)"]
    end

    subgraph Language["2. Language & Data Layer (.mao Ecosystem)"]
        MAO_SCH["Schematic IR (.mao)\nHierarchical, Multi-channel, Variants"]
        MAO_PCB["PCB Spatial IR (.mao.pcb)\nStackup, Zones, High-Speed Rules"]
        MAO_SYS["System Multi-Board IR (.mao.sys)\nBoard-to-Board, Rigid-Flex, Harness"]
        Parts["Universal Component Hub (j2e-parts)\n(KiCad, LCSC/EasyEDA, SnapEDA, .mao.part, j2e.lock)"]
    end

    subgraph Engines["3. Pure Rust Compute Core (Core Engines)"]
        SchEngine["Schematic Core\n(Parser, ERC, Auto-Layout)"]
        PcbEngine["High-Speed PCB Engine\n(HDI, BGA Fanout, Push&Shove, Phase Tuning)"]
        SimEngine["Physics & Sign-Off Engine\n(SPICE, 2.5D Field Solver SI/PI, Thermal, EMC)"]
        RLEngine["Vectorized RL Layout Gym\n(Placement, Pin-Swap, Global Routing AI)"]
    end

    subgraph Fab["4. Manufacturing & Industrial Integration"]
        EDA_Bridge["Live Companion & Bidirectional Bridges\n(Always-In-Sync KiCad Project, Altium/Specctra, OrCAD)"]
        FabOut["Manufacturing Sign-Off\n(IPC-2581, ODB++, Gerber X3, STEP, BOM/CPL)"]
        DFM["DFM / DFA / DFT Rule Packs\n(JLCPCB, TTM, AT&S, IPC-2221/6012)"]
    end

    Interface <--> Language
    Language <--> Engines
    Engines --> Fab
```

---

## 3. Deep Dive into Enterprise Capabilities

### 3.1. System-Level & Multi-Board Design
Large products (PCs, servers, robots, EVs) never consist of a single PCB:
- **Hierarchical & Multi-Channel Reuse:** Declare a `VRM_Phase` or `DDR5_Channel` block once, replicate it into 8–16 channels with automatic reference numbering and full inheritance of the template layout (layout room copy).
- **Variant Management (EVT / DVT / PVT):** Support assembly variants (DNP — Do Not Populate, component value substitution by market region/RAM configuration) within the same `.mao` file.
- **Multi-Board & Rigid-Flex (`.mao.sys`):** Describe connections between Mainboard ↔ Daughterboard ↔ Backplane ↔ Cables (Harness). Automatic cross-checking of connector pins (pin-to-pin mating check) to avoid reversed TX/RX or power shorts between different boards.
- **MCAD Co-Design (3D Mechanical Sync):** Bidirectional sync with mechanical systems (STEP AP242 / IDX) to check enclosure collisions, heat sinks, screw positions, and I/O port placement.

### 3.2. High-Speed & High-Density PCB Layout Engine (HDI & High-Speed)
To design PC mainboards / GPU cards / servers:
- **Advanced Stackup & HDI (4 → 32+ layers):** Support for Blind/Buried/Stacked Microvias, Via-in-Pad (VIPPO), Backdrilling (stub-via removal for 28G–112G PAM4 signals), high-frequency material management (FR4, Megtron 6/7, Rogers).
- **Delay-Based Tuning (not just mm length matching):** At DDR5/PCIe Gen5 speeds, geometric length matching is not enough. The engine must compute **propagation delay (in picoseconds)** based on each layer's dielectric constant $D_k$, compensate for via delay, and support angled (zig-zag) routing to counter the *fiber-weave skew* effect.
- **Automated BGA Escape & Pin-Swapping:** Automatic fanout for BGA pitches of 0.35mm–0.8mm; integrated **pin-swap optimization (Pin/Gate/Byte-Lane Swapping)** with FPGA/SoC to reduce PCB layer count and untangle wire crossings.
- **Push-and-Shove Gridless Router + Copper Planes:** A gridless router that pushes wires/vias aside in real time, supports differential pairs (dynamic phase tuning), automatically inserts ground stitching vias (via fencing for RF), teardrops, and dynamic copper pour.

### 3.3. Physics Simulation & Verification Engine (SI / PI / Thermal / EMC)
The biggest difference between a circuit that "works by luck" and one that "runs stably in millions of industrial units":
- **SPICE & Mixed-Signal Simulation (`j2e-sim`):** Automatically compiles `.mao` circuit blocks into netlists for **ngspice / Xyce** (parallel simulation), supports Monte Carlo sweeps (1%/5% component tolerance analysis), DC/AC/Transient operating point analysis.
- **Signal Integrity (SI — 2D/2.5D Field Solver written in Rust):**
  - Solves cross-sectional Maxwell equations (BEM/FEM) to accurately compute single-ended $Z_0$, differential $Z_{\text{diff}}$, and RLCG matrices.
  - Simulates crosstalk (NEXT/FEXT), insertion loss/reflection ($S_{21}, S_{11}$), supports **IBIS** models to build **Eye Diagrams** before board fabrication.
- **Power Integrity (PI):**
  - **DC IR-Drop Solver:** Computes voltage drop and current density maps on power planes and individual vias, warning of hot spots on 50A–200A power paths.
  - **PDN Impedance Optimizer:** Automatically selects the decoupling capacitor combination (0201/0402/MLCC/Bulk) so that the power network impedance $Z_{\text{PDN}}(f) < Z_{\text{target}}$ across the full frequency range.
- **Thermal & EMC Pre-Compliance:**
  - A 3D heat transfer solver (conduction + thermal via arrays + convection) estimates IC surface temperatures.
  - **Return Path Discontinuity (RPD) Detector:** Automatically catches high-speed signals crossing reference plane splits (split planes) that cause EMI noise.

### 3.4. AI & Reinforcement Learning Ecosystem (`j2e-rl-env` & `j2e-mcp`)
Making J2E a platform 3–5 years ahead of the market:
- **Vectorized RL Layout Environment (Pure Rust):**
  - Gymnasium/PettingZoo-standard API design, but with a multi-threaded Rust core (tens of thousands of steps/second).
  - Reward functions synthesized from real physics: *Half-Perimeter Wirelength (HPWL) + Routing Congestion + DRC Violations + SI Skew + Thermal Balance + Via Count*.
  - Training specialized models: **GNN (Graph Neural Network) + PPO** for Macro Floorplanning & Placement; **Diffusion / Transformer** for global routing suggestions.
- **Synthetic Hardware Data Factory:** Generates hundreds of thousands of `.mao` circuits + normalized layouts from engineering rules to train an **Open-Weights Foundation Model for Circuit Design** (the community can fine-tune on personal GPUs).
- **Autonomous Hardware Agent Loop:** AI reads the requirements document (PRD) → selects optimal components by price/stock → writes `.mao` → runs ERC & SPICE → writes `.mao.pcb` → invokes RL Placer + Rust Router → runs SI/PI/DRC → renders images via Rune Headless for self-inspection → submits a Pull Request with a full verification report.

### 3.5. Supply Chain, Manufacturing (DFM/DFA/DFT) & Hardware DevOps
- **Hardware CI/CD (GitOps for Hardware):**
  - Every commit/PR automatically runs `j2e ci`: ERC, DRC, DFM checks, schematic & per-PCB-layer image diffs (PNGs rendered from Rune Headless), BOM cost estimation & component EOL/NRND warnings.
- **Industrial manufacturing output standards:** Full support for **IPC-2581** (the modern single-file standard replacing Gerber), **ODB++**, Gerber X2/X3, Excellon, BOM (with Approved Vendor List — AVL), Pick-and-Place (CPL), IPC-D-356 (electrical test), PDF/SVG assembly drawings.
- **Enterprise Governance & Air-Gapped Mode:** 100% offline/on-premise operation (combined with Local LLMs) for defense, semiconductor, and automotive enterprises requiring absolute design security.

---

## 4. 36-Month Development Roadmap (6 Phases & Benchmark Boards)

Each phase is measured by **a real benchmark board** designed entirely on J2E, then fabricated and run in practice:

| Phase | Timeline | Technical Focus | Benchmark Board for Verification |
| :--- | :--- | :--- | :--- |
| **Phase 1: Foundation & Schematic MVP** | Months 1–3 | `.mao` spec v0.1, `j2e-core` (Parser/AST/ERC), KiCad Bridge (`.kicad_sch`), Auto-Schematic Layout, `j2e-studio` on `anomalyco/rune` (Desktop/Web/Headless PNG). | 3.3V 3A Buck power circuit + basic STM32/RP2040 MCU (openable & cross-checkable in KiCad). |
| **Phase 2: Parts Hub, Co-Design & Live KiCad Sync** | Months 4–6 | `j2e-parts` (`kicad:`, `lcsc:`, `mpn:`, `.mao.part` + `j2e.lock` + AI Digest Card), 100% interactive Multi-Unit pin UX in `j2e-studio`, Always-In-Sync `kicad/` companion project (authentic symbols + real pin numbers + UID round-trip), `j2e-mcp`, **ngspice**, Hardware CI/CD. *(See [`docs/PARTS_AND_CODESIGN_PLAN.md`](./PARTS_AND_CODESIGN_PLAN.md))* | Complete IoT board (ESP32-S3/STM32 + USB-C PD + Sensors + ESD) co-designed by AI + Human in Studio & synced 1:1 into KiCad PCB (`F8`). |
| **Phase 3: `.mao.pcb` & 2–4 Layer Engine** | Months 7–12 | `.mao.pcb` spec v1.0, Stackup & IPC-2141 Impedance Calculator, R-Tree Spatial Engine, Placement Solver, Router + Copper Pour + DRC integration, KiCad PCB & Gerber/IPC-2581 export. | **Real 4-layer board** (USB High-Speed, Buck-Boost, Ethernet RMII) auto-laid-out by AI + Solver, fabricated and run. |
| **Phase 4: RL Layout Gym & High-Speed 6–8L** | Months 13–20 | `j2e-rl-env` (Vectorized RL Placement/Pin-Swap), Rust Gridless Push-and-Shove Router, BGA Fanout (0.5mm–0.8mm), Differential Phase/Delay Tuning, 2.5D SI/PI & RPD Checker. | **6–8-layer Linux SBC / Compute Module Carrier** (HDMI, MIPI CSI/DSI, Gigabit Ethernet, PCIe Gen3, multi-phase power). |
| **Phase 5: Desktop-Class & Multi-Board Pro** | Months 21–30 | HDI 12–16+ layers (Microvias, Backdrilling), DDR4/DDR5 & PCIe Gen4/5 Sign-off, DC IR-Drop & 3D Thermal Solver, `.mao.sys` Multi-Board & STEP MCAD Sync, DFM/DFA/DFT Rule Packs. | **Mini-ITX mainboard-class board / FPGA SoC + DDR4/5** (10–12 layers) with 0 DRC/SI/PI violations. |
| **Phase 6: Enterprise & Open Ecosystem** | Months 31–36 | Open Circuit Registry (`pkg.j2e.dev` for verified `.mao` circuit blocks), Open-Weights RL/Layout Models, Enterprise PLM/AVL Governance, Plugin SDK & international community. | Industrial-standard open ecosystem; enterprises can deploy on-premise. |

---

## 5. Open-Source Strategy & Community Building

1. **Licensing:**
   - **Apache 2.0 / MIT** for the `.mao` standard spec, `j2e-core`, `j2e-kicad`, `j2e-mcp` → maximum adoption, so universities, startups, and large enterprises can integrate freely without legal barriers.
   - **Sustainable Open-Core (if commercialized later):** All design tools, viewer, router, and RL gym remain open source; enterprise revenue (if needed to sustain long-term development) comes from the Enterprise Server (PLM/ERP integration, Cloud/Cluster GPU RL Training, Support SLA, Private Fab Rule Packs).
2. **Engineering quality standards from the very first line of code:**
   - Every crate in the Rust workspace has Unit Tests + Property-based Tests + Benchmarks (Criterion).
   - Clean API design with standard documentation (`specs/`, `docs/`); all Parser/ERC/DRC errors return structured error codes (similar to `rustc` diagnostics) that both humans and AI can read immediately.
3. **The power of the "Open Circuit Registry":**
   - Like Rust's `crates.io` or JS's `npm`, once the concise, ERC/SPICE-verifiable `.mao` standard exists, the community can contribute thousands of industrial-standard circuit blocks (`@j2e/vrm-12v-50a`, `@j2e/usb4-retimer`, `@j2e/ddr5-dimm`) — helping both humans and AI assemble complex systems 100x faster.
