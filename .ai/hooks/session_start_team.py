#!/usr/bin/env python3
"""SessionStart hook for both Antigravity and Claude Code.

Injects a concise 3-person J2E team reminder and checks whether the local
vLLM server backing `claude_worker` (:8000) is reachable (fast 300ms timeout).
"""

import argparse
import json
import socket
import sys


def check_local_vllm(host: str = "127.0.0.1", port: int = 8000, timeout: float = 0.3) -> str:
    try:
        with socket.create_connection((host, port), timeout=timeout):
            return "ONLINE (127.0.0.1:8000 — 2x RTX PRO 4500 local GPU ready)"
    except OSError:
        return "OFFLINE (127.0.0.1:8000 not listening — use cloud tools until vLLM starts)"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", choices=["antigravity", "claude"], required=True)
    args = parser.parse_args()

    # Drain stdin cleanly
    _ = sys.stdin.read()

    vllm_status = check_local_vllm()
    message = (
        "[J2E 3-Person AI Team Active]\n"
        f"- Local AI (`claude_worker` vLLM): {vllm_status}\n"
        "- Roles: `lead-architect` (j2e-core, j2e-parts, j2e-kicad) | "
        "`layout-studio-engineer` (j2e-sch-layout, j2e-studio 100% pin UX & Live KiCad Sync) | "
        "`qa-local-worker` (tests, mocks, heavy `claude_worker` local GPU batch)\n"
        "- Invariants: Strict Zero-XY Rule (`.mao`/`.mao.part`), 100% Interactive Pin Visibility in Studio, Always-In-Sync Companion KiCad Project.\n"
        "- Git Flow: Subagents use isolated `agent/<role>/<task>` branches; `lead-architect` reviews & merges via `--no-ff` into `lead/<feature>` and reports to User to merge into `main` (direct commits/merges to `main` are blocked)."
    )

    if args.platform == "antigravity":
        print(
            json.dumps(
                {
                    "injectSteps": [
                        {"systemMessage": {"systemMessage": message}}
                    ]
                }
            )
        )
    else:
        print(
            json.dumps(
                {
                    "hookSpecificOutput": {
                        "hookEventName": "SessionStart",
                        "additionalContext": message,
                    }
                }
            )
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
