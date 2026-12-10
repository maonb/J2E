---
name: local-worker-batch
description: >-
  High-throughput local GPU delegation workflow using the claude_worker MCP server
  (2x RTX PRO 4500 via vLLM, 128k context, ~120 tok/s, free). Use when offloading large
  Rust test suites, mock circuits, full-file refactors, isolated bug fixes, or verbose
  cargo/clippy/SVG logs, or when the user asks to use local AI ("dùng AI local", "claude_worker").
---

# Local GPU Batch Workflow (`claude_worker`)

Maximize local GPU throughput (0 cloud tokens) while preserving Rust code quality via `claude_worker`'s 4-Layer Quality Gate and Architect Audit Card.

## 1. Tool Selection Matrix

| Task | `claude_worker` MCP Tool | Key Parameters (Always Zero-Copy!) |
| :--- | :--- | :--- |
| Digest long `cargo test` / `clippy` logs, `.kicad_sch`, SVG/JSON dumps | `analyze_large_files_or_logs` | `file_paths=["/abs/path/..."]`, `question="..."` |
| Generate Rust test suite or `.mao` mock (>120 lines) | `generate_code_or_tests` | `context_file_paths=[...]`, `output_file_path="/abs/..."`, `verify_command="cargo test -p <crate>"` |
| Mechanical full-file refactor (>150 lines: docs, serde, tables) | `refactor_or_convert_code` | `target_file_path="/abs/..."`, `instructions="..."`, `verify_command="cargo test -p <crate>"` |
| Fix isolated single-file compile/lint/test error | `fix_isolated_bug` | `target_file_path="/abs/..."`, `error_log="..."`, `verify_command="cargo test -p <crate>"` |
| Multi-step local test/mock sprint | `delegate_to_local_agent` | `working_dir="/home/maonb/Work_dir/J2E"`, `task="..."`, `extra_allowed_commands=["cargo test", "cargo clippy", "cargo run"]` |

## 2. Strict Rules for Maximum ROI
1. **Zero-Copy Only**: NEVER paste large source files into `context_code` or `target_code`. Always pass absolute paths in `context_file_paths` / `target_file_path` / `file_paths`.
2. **Always Attach `verify_command`**: Give `claude_worker` a fast crate-scoped verify command (e.g., `cargo test -p j2e-core`) so its local GPU self-healing loop fixes compiler errors automatically before returning.
3. **Parallel Fan-Out**: Dispatch multiple independent `claude_worker` calls (e.g., tests for `j2e-core` + mocks in `examples/mocks/`) while the cloud architect works on core Rust logic.
4. **Trust the Architect Audit Card**:
   - If `Quality Gate: PASSED` + valid AST/diff + `EXIT 0` on `verify_command` → accept immediately without reading back the entire file.
   - Only read/edit directly if the Audit Card flags a warning or rollback.

## 3. Claude Code MCP Loading Reminder
In Claude Code, if `claude_worker` tools are not yet loaded, run:
`ToolSearch("select:mcp__claude_worker__analyze_large_files_or_logs,mcp__claude_worker__generate_code_or_tests,mcp__claude_worker__refactor_or_convert_code,mcp__claude_worker__fix_isolated_bug,mcp__claude_worker__delegate_to_local_agent")`
