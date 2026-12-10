---
description: Rust quality standards, ERC verification, and Architect Audit Card review protocol
---

# Rust & EDA Quality Gates

## 1. Rust Coding Standards (High Quality, Scale-Ready & Minimal)
- **Minimalism — Write Code Only When Truly Needed**:
  - Do NOT add speculative abstractions, unused traits, wrapper layers, or extra crates/dependencies unless solving a concrete current requirement.
  - Prefer simplifying, reusing, or deleting dead code over adding new code. Keep functions small, cohesive, and self-explanatory.
- **Scale-Ready Architecture (Enterprise J2E Horizon)**:
  - Design clean module/crate boundaries, typed data models, and low-coupling interfaces so J2E scales cleanly from Phase 1 schematics to large multi-sheet / `.mao.pcb` / physics & RL workloads.
  - Avoid O(N²) bottlenecks on netlists/geometry hot paths; keep allocations lean and data structures cache-friendly.
- **Safety & Determinism**:
  - Edition 2021, zero `unwrap()` / `expect()` in library production code (`crates/*/src/`); return typed `thiserror` errors instead.
  - Never leave `todo!()`, `unimplemented!()`, dead code, or placeholder comments.
  - Prefer `IndexMap` / `BTreeMap` over `HashMap` whenever ordering affects netlists, layout, SVG, or JSON output.

## 2. Constructive Engineering Opinions (All Agents)
- Every subagent is a senior peer, not a passive typist: challenge weak designs, flag scalability/bloat risks, and propose cleaner or leaner alternatives with concrete trade-offs.
- Every handoff report MUST include a brief **Engineering Opinion & Proposals** section (1–3 actionable ideas or trade-offs; skip fluff if none).
- `lead-architect` synthesizes high-value proposals from teammates and surfaces key architectural recommendations to the User in the Release Report.

## 3. Verification Matrix
| Scope Changed | Required Verification Command |
| :--- | :--- |
| `j2e-core` | `cargo test -p j2e-core && cargo run -p j2e-cli -- check examples/02_buck_3v3.mao` |
| `j2e-parts` *(once created)* | `cargo test -p j2e-parts` |
| `j2e-kicad` | `cargo test -p j2e-kicad` |
| `j2e-sch-layout` | `cargo test -p j2e-sch-layout && cargo run -p j2e-cli -- render examples/02_buck_3v3.mao -o /tmp/j2e_verify.svg` |
| `j2e-studio` | `cargo test -p j2e-studio && cargo check -p j2e-studio` (plus headless snap test if GPU available) |
| Any PR / Final Handoff | `cargo test --workspace && cargo clippy --workspace --all-targets` |

## 4. Mandatory Review of `claude_worker` Outputs
- Every `claude_worker` output MUST be reviewed before committing or merging:
  1. Check the **Architect Audit Card** (`Quality Gate: PASSED`, AST signatures/diff, `EXIT 0` on `verify_command`).
  2. Review the actual generated code/diff (`git diff` or reading the file) for logic bugs, missing edge cases, code bloat, `unwrap()`/`todo!()`, Zero-XY violations, and idiomatic Rust quality.
  3. Refine or fix any weak code directly before committing; reject or rewrite bloated output.
