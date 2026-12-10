# J2E — Claude Code Workspace Instructions

Follow all shared invariants and the 3-person team model in [`AGENTS.md`](./AGENTS.md) and `.claude/rules/`.

## Claude Code Multi-Agent & Local Worker Execution

- **3-Person Custom Subagent Team** (`.claude/agents/`):
  - `lead-architect` — Core Rust EDA (`j2e-core`, `j2e-parts`, `j2e-kicad`, `specs/`, Live KiCad Sync, Zero-XY & UID invariants)
  - `layout-studio-engineer` — Auto-layout & GPU UI (`j2e-sch-layout` Multi-Unit banks, `j2e-studio` 100% pin UX & Live KiCad Sync, `j2e-cli`)
  - `qa-local-worker` — Tests, `.mao`/`.mao.part`/LCSC mocks, CI verification, and heavy `claude_worker` local GPU execution
  Spawn subagents in parallel when tasks span multiple crates or when tests/mocks can be built concurrently with implementation.
- **On-Demand `claude_worker` MCP Loading**:
  Load `claude_worker` tools when offloading logs, large test suites, mocks, or mechanical refactors:
  `ToolSearch("select:mcp__claude_worker__analyze_large_files_or_logs,mcp__claude_worker__generate_code_or_tests,mcp__claude_worker__refactor_or_convert_code,mcp__claude_worker__fix_isolated_bug,mcp__claude_worker__delegate_to_local_agent")`
- **Skills** (`.claude/skills/`):
  - `team-orchestrator` — Coordinate the 3-person AI engineering team
  - `local-worker-batch` — Batch local GPU delegation via `claude_worker`
  - `j2e-mock-factory` — Generate Zero-XY `.mao` / `.kicad_sch` / Rust test mocks
  - `j2e-eda-verify` — Full Cargo + Clippy + ERC + Render verification pipeline
- **Hooks**: `.claude/settings.json` wires `SessionStart`, `PreToolUse`, and `PostToolUse` hooks to `.ai/hooks/` (enforcing Zero-XY on `.mao` & `.mao.part` files, protecting `main` from direct AI commits/merges/pushes, and running fast post-edit guards).
- **Branch Isolation**: Launch parallel subagents with `isolation: "worktree"` on dedicated `agent/<role>/<task>` branches cut from `lead/<feature>`; `lead-architect` reviews and merges via `git merge --no-ff`, then reports to the User to merge into `main`.
