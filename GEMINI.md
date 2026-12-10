# J2E — Antigravity Workspace Instructions

Follow all shared invariants and the 3-person team model in [`AGENTS.md`](./AGENTS.md) and `.agents/rules/`.

## Antigravity Multi-Agent & Local Worker Execution

- **Subagent Team**: When tackling multi-crate features, refactors, or full-stack EDA tasks, use `define_subagent` / `invoke_subagent` with the 3 role profiles defined in `.agents/agents/`:
  - `.agents/agents/lead-architect.md` (`lead-architect`)
  - `.agents/agents/layout-studio-engineer.md` (`layout-studio-engineer`)
  - `.agents/agents/qa-local-worker.md` (`qa-local-worker`)
- **Parallel Local GPU Fan-Out**: You can invoke `claude_worker` MCP tools directly (or from `qa-local-worker` with `EnableMCPTools: true`) in parallel with your own architectural/core Rust work so local GPUs handle tests, mocks, log triage, and mechanical refactors at zero cloud token cost.
- **Skills**: Activate workspace skills in `.agents/skills/` as needed:
  - `team-orchestrator` — 3-person team sprint orchestration
  - `local-worker-batch` — High-throughput `claude_worker` local GPU workflows
  - `j2e-mock-factory` — Generate Zero-XY `.mao` / `.kicad_sch` / Rust test mocks
  - `j2e-eda-verify` — Full Rust + ERC + Layout/SVG verification gate
- **Hooks**: `.agents/hooks.json` enforces the Zero-XY guard on `.mao` and `.mao.part` edits, protects `main` from direct AI commits/merges/pushes, and runs fast post-edit checks via `.ai/hooks/`.
- **Branch Isolation**: Always invoke parallel subagents with `Workspace: "branch"` on dedicated `agent/<role>/<task>` branches cut from `lead/<feature>`; `lead-architect` reviews and merges via `git merge --no-ff`, then reports to the User to merge into `main`.
