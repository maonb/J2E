# J2E Engineering Handbook (Shared Rules — Antigravity & Claude Code)

**J2E** (*Junction-to-Engine*) is an AI-native EDA platform written in Rust using the `.mao` circuit IR.
This file applies to **both Antigravity and Claude Code** and defines the non-negotiable invariants, 3-person AI team workflow, and local GPU (`claude_worker`) acceleration policy.

## 1. Non-Negotiable Architecture Invariants

1. **Zero-XY Rule (Immutable — No Schematic XY Files Anywhere)**: Neither `.mao` / `.mao.part` files NOR any schematic-related sidecar/layout files (e.g., `.j2e-layout.json`) may EVER persist schematic `(x, y)` coordinates, display rotation angles, or wire segment geometry. Only semantic/electrical connectivity, constraints, and stable UIDs belong in `.mao` (preserving human `# comments`). Just like Mermaid rendered from YAML/JSON, the platform computes 100% of the schematic view deterministically at render time, and `Ctrl+S` / explicit Refresh View regenerates the clean deterministic frame.
2. **Stable UIDs & Lossless Human+AI Co-Design**: Every component (`parts.<REF>.uid`) and sheet (`sheet_uid`) preserves stable UIDs (e.g., KiCad UUIDs on import) across refdes renames, multi-sheet sync, and bidirectional KiCad round-trips (`import-kicad --sync` preserves J2E `role`, `constraints`, wire attrs, and human comments).
3. **Dual-Layer Component Hub, 100% Pin Visibility & Live KiCad Sync**:
   - **Thin `.mao` for AI/Humans, Thick Physical Cache in `j2e-parts`**: `.mao` stays concise (`lib: "lcsc:..."`, `kicad:...`, `mpn:...`, `local:...`) while `j2e-parts` resolves authentic KiCad/LCSC symbols, physical pin-to-pad numbers, `PinElecType`, 15-line AI Digest Cards, and normalized PCB pad geometry `(dx, dy, w, h)` locked via `j2e.lock`.
   - **Never Hide Unconnected Pins in Interactive Mode**: High-pin-count ICs (64–256+ pins) in `j2e-studio` MUST expose 100% of connected and unconnected pins cleanly via Multi-Unit / Functional Banks (`U1A`, `U1B`...), searchable pin inspectors, and explicit `no_connect` (`×`) markers so human engineers can wire any pin directly.
   - **Always-In-Sync Companion KiCad Project (`kicad/`)**: Saving in `j2e-studio` (`Ctrl+S`) or running `j2e sync` keeps a full companion KiCad 8/9 project (`.kicad_pro`, `sym/fp-lib-table`, `.kicad_sch`) live-synced with authentic symbols, real physical pin numbers, and footprints ready for instant `F8` PCB layout.
4. **Workspace Crates (6-Crate Separation — `j2e-parts` in Phase 2)**:
   - `crates/j2e-core`: `.mao` parser/AST, wiring DSL, netlist compiler, ERC (`ERC001`–`ERC010`).
   - `crates/j2e-parts` *(target crate, see `docs/PARTS_AND_CODESIGN_PLAN.md`)*: Universal component resolver (`kicad:`, `lcsc:`, `mpn:`, `.mao.part`), `j2e.lock`, AI Digest Card, PCB pad geometry extractor.
   - `crates/j2e-kicad`: KiCad `.kicad_sch` S-expression import/export & live companion project sync.
   - `crates/j2e-sch-layout`: Deterministic schematic auto-layout (Multi-Unit IC banks, placer, router, scene, SVG, symbol).
   - `crates/j2e-studio`: Native GPU interactive editor & headless PNG renderer (`anomalyco/rune`) with live KiCad sync.
   - `crates/j2e-cli`: `j2e` CLI tying all crates together.
5. **Structured Diagnostics**: Parser, netlist, and ERC errors must preserve machine-readable error codes (`ERC001`–`ERC010`) and JSON output compatibility.
6. **High-Quality, Scale-Ready & Minimal Code**: Write code ONLY when truly needed — avoid bloat, speculative abstractions, and unnecessary dependencies, while keeping clean modular seams that scale to large enterprise EDA boards and future AI PCB layout (`locked: true` human anchors).
7. **Constructive Engineering Ownership**: Every engineer/subagent must think critically, challenge suboptimal designs or bloat, and include concise, actionable architectural/improvement proposals in every handoff report.

## 2. Virtual 3-Person AI Engineering Team

Operate as a coordinated **3-engineer team** (use parallel subagents + `claude_worker` local GPU workers for any multi-crate or non-trivial feature):

| Engineer | Agent ID | Domain Ownership | Primary Local-AI (`claude_worker`) Usage |
| :--- | :--- | :--- | :--- |
| **1. Lead Architect & Core EDA** | `lead-architect` | `j2e-core`, `j2e-parts`, `j2e-kicad`, `specs/`, cross-crate APIs, Zero-XY/UID/Live-Sync governance | `analyze_large_files_or_logs` on large `.kicad_sch`/`.kicad_sym`/specs/logs; `generate_code_or_tests` for parser/parts/ERC test matrices |
| **2. Layout, Graphics & Studio** | `layout-studio-engineer` | `j2e-sch-layout`, `j2e-studio` (100% pin UX, Part Picker, Live KiCad Sync), `j2e-cli` | `analyze_large_files_or_logs` on SVG/scene JSON dumps; `refactor_or_convert_code` for geometry/symbol tables |
| **3. QA, Mocks & Local-AI Worker** | `qa-local-worker` | `crates/*/tests/`, `examples/mocks/`, CI/ERC/Clippy verification, batch local GPU jobs | Heavy driver of `generate_code_or_tests`, `delegate_to_local_agent`, `fix_isolated_bug`, `refactor_or_convert_code` |

## 3. Aggressive Positive-ROI Local AI Policy (`claude_worker`)

The `claude_worker` MCP server runs locally on **2x RTX PRO 4500 GPUs** via vLLM (`:8000`, 128k context, ~120 tok/s, free) with a **4-Layer Automated Quality Gate** and **Architect Audit Card**.

- **Cloud Lead (Claude / Antigravity) owns directly**: architecture decisions, core Rust algorithms (borrow-checker/lifetimes/concurrency, placer/router math, GPU rendering), cross-crate refactors, and surgical edits (`< 120` lines).
- **Offload aggressively to `claude_worker` (Zero-Copy!)**:
  1. **Log & Large-File Triage (`analyze_large_files_or_logs`)**: Pass `file_paths=[...]` for huge `cargo test`/`clippy` logs, `.kicad_sch` files, SVG/scene JSON dumps, or multi-file specs. Never paste giant files into cloud context.
  2. **Test Suites, Mocks & Boilerplate > 120 lines (`generate_code_or_tests`)**: Pass `context_file_paths=[...]`, `output_file_path`, and `verify_command="cargo test -p <crate>"`.
  3. **Full-File Mechanical Refactors > 150 lines (`refactor_or_convert_code`)**: Rustdoc comments, serde derives, error enum boilerplate, or symbol table expansions via `target_file_path`.
  4. **Isolated Single-File Bug Fixes (`fix_isolated_bug`)**: Self-contained compiler/test/clippy fixes with `verify_command`.
  5. **Autonomous Local Loops (`delegate_to_local_agent`)**: Multi-step test/fixture creation, mock circuit generation, or batch lint/test loops when running parallel with Cloud Lead work.
- **Rich Context & Mandatory Post-Review**:
  - **Provide Complete Zero-Copy Context**: Always pass all relevant `context_file_paths` (target module + related types/errors + `specs/mao-v0.1.md` or `.agents/rules/` invariants + an existing example/test in the same crate) and explicit constraints (Zero-XY, `IndexMap`, no `unwrap()`, minimal/no bloat, edge cases) so `claude_worker` produces high-quality, idiomatic Rust code.
  - **Mandatory Review After Generation**: Never accept `claude_worker` output blindly. Always inspect the **Architect Audit Card** AND review the actual generated code/diff (`git diff` or targeted read) for logic correctness, edge cases, code minimalism (zero bloat), Zero-XY compliance, and scalability before committing or merging. Fix or refine any weak parts directly.

## 4. Git Branching, History & Human Merge Gate

1. **Protected `main`**: No agent may commit, merge, or push directly to `main`. Only the User merges into `main`.
2. **Isolated Branches per Subagent**: `lead-architect` creates `lead/<feature>` from `main`; each subagent works on its own branch (`agent/<role>/<task>`) in an isolated workspace/worktree with non-overlapping file ownership.
3. **Preserved History & Review**: Subagents commit cleanly (Conventional Commits) and NEVER merge into `lead/*` or `main`. `lead-architect` reviews diffs, merges approved branches into `lead/<feature>` via `git merge --no-ff`, logs to `.ai/history/SPRINT_LOG.md`, runs full verification, and **reports to the User** so the User can merge `lead/<feature>` into `main`.

## 5. Verification Before Done

Before completing any code change:
1. Run `cargo test --workspace` (or targeted `cargo test -p <crate>` during iteration, full workspace before handoff).
2. Run `cargo clippy --workspace --all-targets` for touched crates.
3. If `.mao` files or parser/ERC changed, run `cargo run -p j2e-cli -- check examples/01_led_blink.mao` (and `02_buck_3v3.mao`, `03_usb_mcu.mao`).
4. Verify Zero-XY compliance on all `.mao` and `.mao.part` files.
