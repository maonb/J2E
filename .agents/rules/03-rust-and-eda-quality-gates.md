---
description: Rust quality standards, ERC verification, and Architect Audit Card review protocol
---

# Rust & EDA Quality Gates

## 1. Rust Coding Standards
- Edition 2021, zero `unwrap()` / `expect()` in library production code (`crates/*/src/`); return typed `thiserror` errors instead.
- Never leave `todo!()`, `unimplemented!()`, or placeholder comments in committed code.
- Keep deterministic ordering: prefer `IndexMap` / `BTreeMap` over `HashMap` whenever output affects netlists, layout, SVG, or JSON serialization.

## 2. Verification Matrix
| Scope Changed | Required Verification Command |
| :--- | :--- |
| `j2e-core` | `cargo test -p j2e-core && cargo run -p j2e-cli -- check examples/02_buck_3v3.mao` |
| `j2e-kicad` | `cargo test -p j2e-kicad` |
| `j2e-sch-layout` | `cargo test -p j2e-sch-layout && cargo run -p j2e-cli -- render examples/02_buck_3v3.mao -o /tmp/j2e_verify.svg` |
| `j2e-studio` | `cargo check -p j2e-studio` (plus headless snap test if GPU available) |
| Any PR / Final Handoff | `cargo test --workspace && cargo clippy --workspace --all-targets` |

## 3. Fast Audit for `claude_worker` Outputs
- Check the returned **Architect Audit Card**:
  - `Quality Gate: PASSED` + valid AST signatures/diff + `EXIT 0` on `verify_command` → accept without wasting tokens re-reading the entire file.
  - Warning, rollback, or failed `verify_command` → inspect the diff and fix directly.
