---
description: 3-person virtual engineering team operating model and local claude_worker GPU delegation rules
---

# 3-Person AI Team & Local GPU (`claude_worker`) Policy

## 1. Team Topology (3 Engineers Working in Parallel)
When a task touches multiple crates, adds a feature + tests + mocks, or requires deep investigation:
1. **Engineer 1 — `lead-architect`** (Core Rust & EDA):
   - Owns `j2e-core`, `j2e-kicad`, `specs/`, cross-crate trait/struct contracts, and final architectural sign-off.
2. **Engineer 2 — `layout-studio-engineer`** (Layout, Geometry & GPU Studio):
   - Owns `j2e-sch-layout`, `j2e-studio`, `j2e-cli` visualization/render paths, deterministic placement/routing invariants.
3. **Engineer 3 — `qa-local-worker`** (QA, Mocks & Local GPU Orchestrator):
   - Owns `crates/*/tests/`, `examples/mocks/`, ERC/Clippy/visual regression gates, and high-volume `claude_worker` local GPU delegation.

## 2. File-Ownership & Conflict Avoidance
- Never have two agents edit the same `.rs` file simultaneously.
- Split work cleanly by crate or by `src/` vs `tests/` + `examples/mocks/`.
- Merge order: `j2e-core` types/APIs first → `j2e-kicad` / `j2e-sch-layout` / `j2e-studio` → `j2e-cli` → `tests/` & `examples/mocks/`.

## 3. Maximizing Local GPU Throughput (`claude_worker`)
`claude_worker` runs free on 2x local RTX PRO 4500 GPUs (128k context, ~120 tok/s) with a 4-layer AST Quality Gate:
- **Always use Zero-Copy**: pass `file_paths`, `context_file_paths`, `target_file_path`, and `output_file_path` (absolute paths). Never paste large files into `context_code`.
- **Always pass `verify_command`** when writing Rust code/tests (e.g., `cargo test -p j2e-core --test core_tests`) so local GPU self-healing runs automatically.
- **Parallelize**: While Cloud Lead implements core Rust logic, dispatch `claude_worker` (or `qa-local-worker`) to generate test matrices, `.mao` mock circuits, docstrings, or triage large build/test logs.
- **Honor User Override**: Whenever the user says "dùng AI local", "dùng claude_worker", "dùng local worker", or "dùng team 3 người", route execution accordingly immediately.
