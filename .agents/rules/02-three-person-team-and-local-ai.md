---
description: 3-person virtual engineering team operating model and local claude_worker GPU delegation rules
---

# 3-Person AI Team & Local GPU (`claude_worker`) Policy

## 1. Team Topology (3 Engineers Working in Parallel)
When a task touches multiple crates, adds a feature + tests + mocks, or requires deep investigation:
1. **Engineer 1 — `lead-architect`** (Core Rust, Universal Parts & KiCad Fidelity):
   - Owns `j2e-core`, `j2e-parts`, `j2e-kicad`, `specs/`, cross-crate trait/struct contracts, Live KiCad Companion fidelity, and final architectural sign-off.
2. **Engineer 2 — `layout-studio-engineer`** (Layout, 100% Pin UX & GPU Studio):
   - Owns `j2e-sch-layout` (Multi-Unit IC banking, `LayoutOptions`), `j2e-studio` (100% interactive pin wiring, Component Picker, Live KiCad Sync on `Ctrl+S`), `j2e-cli` visualization/CLI UX.
3. **Engineer 3 — `qa-local-worker`** (QA, Mocks & Local GPU Orchestrator):
   - Owns `crates/*/tests/`, `examples/mocks/` (`.mao`, `.mao.part`, `.kicad_sch`, LCSC fixtures), ERC/Clippy/visual regression gates, and high-volume `claude_worker` local GPU delegation.

## 2. File-Ownership & Conflict Avoidance
- Never have two agents edit the same `.rs` file simultaneously.
- Split work cleanly by crate or by `src/` vs `tests/` + `examples/mocks/`.
- Merge order: `j2e-core` / `j2e-parts` types & APIs first → `j2e-sch-layout` / `j2e-kicad` / `j2e-studio` → `j2e-cli` → `tests/` & `examples/mocks/`.

## 3. Maximizing Local GPU Throughput & Quality (`claude_worker`)
`claude_worker` runs free on 2x local RTX PRO 4500 GPUs (128k context, ~120 tok/s) with a 4-layer AST Quality Gate:
- **Rich Zero-Copy Context (Mandatory)**: Always pass complete `context_file_paths` (absolute paths) so `claude_worker` understands the codebase deeply — include the target source file(s), related domain types/errors (`ast.rs`, `error.rs`, etc.), relevant spec (`specs/mao-v0.1.md`), and an existing test/example in the same crate. In `specification`/`instructions`, state J2E invariants (Zero-XY, Stable UID, `IndexMap` determinism, no `unwrap()` in `src/`, minimal code with no bloat) and exact edge cases. Never paste giant files into `context_code`.
- **Always pass `verify_command`** when writing Rust code/tests (e.g., `cargo test -p j2e-core --test core_tests`) so local GPU self-healing runs automatically.
- **Mandatory Code Review After `claude_worker` Finishes**: After `claude_worker` returns, ALWAYS review both the **Architect Audit Card** AND the generated diff/code (`git diff` or reading the changed sections) to verify logic correctness, edge cases, idiomatic Rust, zero bloat, and architectural fit. Never commit unreviewed `claude_worker` output; fix or refine any shortcomings before handoff.
- **Parallelize**: While Cloud Lead implements core Rust logic, dispatch `claude_worker` (or `qa-local-worker`) to generate test matrices, `.mao` mock circuits, docstrings, or triage large build/test logs.
- **Honor User Override**: Whenever the user says "dùng AI local", "dùng claude_worker", "dùng local worker", or "dùng team 3 người", route execution accordingly immediately.
