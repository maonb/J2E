---
name: j2e-mock-factory
description: >-
  Generate realistic, Zero-XY compliant .mao mock circuits, intentional ERC error
  test vectors (ERC001-ERC008), .kicad_sch mock files, and Rust test fixtures for J2E
  using local claude_worker GPUs. Use when adding test fixtures, mocks, or regression circuits.
---

# J2E Mock & Fixture Factory

Create clean, deterministic `.mao` and `.kicad_sch` mocks for testing `j2e-core`, `j2e-kicad`, `j2e-sch-layout`, and `j2e-cli`.

## 1. Mandatory Mock Constraints
1. **Zero-XY Compliance**: `.mao` mocks MUST NEVER include `x`, `y`, `pos`, `coords`, `rotation`, or `segments`.
2. **Spec Compliance**: Follow [`specs/mao-v0.1.md`](../../../specs/mao-v0.1.md) (`mao: "0.1"`, `project`, `sheet_uid`, `rails`, `parts` with stable `uid` and explicit `pins`, `nets` using valid wiring DSL, optional `constraints`).
3. **Standard Directory**: Store reusable mock circuits in `examples/mocks/`:
   - `examples/mocks/valid_*.mao` — Must pass `j2e check` with 0 errors and 0 warnings.
   - `examples/mocks/erc_*.mao` — Intentionally trigger specific ERC codes (`ERC001`–`ERC008`) for negative testing.
   - `examples/mocks/bus_*.mao` — Parallel bus (`==[BUS]==>`) and multi-pin group (`U1.{GND1, GND2}`) tests.

## 2. Generation Procedure (via `claude_worker`)
1. Call `claude_worker:generate_code_or_tests` with:
   - `context_file_paths`: `["/home/maonb/Work_dir/J2E/specs/mao-v0.1.md", "/home/maonb/Work_dir/J2E/examples/02_buck_3v3.mao"]`
   - `output_file_path`: `"/home/maonb/Work_dir/J2E/examples/mocks/<mock_name>.mao"`
   - `specification`: Describe target circuit topology (rails, parts with UUIDs, wiring DSL, constraints, or exact ERC error to trigger).
   - `verify_command`: `"cargo run -p j2e-cli -- check /home/maonb/Work_dir/J2E/examples/mocks/<mock_name>.mao --json"` (for valid mocks).
2. For Rust integration tests consuming these mocks, generate tests in `crates/<crate>/tests/` with `verify_command="cargo test -p <crate>"`.

## 3. Validation Checklist
- Valid mocks exit `0` on `cargo run -p j2e-cli -- check <file.mao>`.
- Layout-compatible mocks render cleanly via `cargo run -p j2e-cli -- render <file.mao> -o /tmp/mock_test.svg`.
- Zero-XY hook passes with zero coordinate keys.
