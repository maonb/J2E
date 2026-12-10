#!/usr/bin/env python3
"""PostToolUse lightweight guard for Rust source files and `.mao` files.

Checks edited `crates/*/src/*.rs` files for accidental `todo!()` / `unimplemented!()`
placeholders. Fast (<50ms), non-blocking, and compatible with both Claude Code
and Antigravity.
"""

import argparse
import json
import os
import re
import sys

PLACEHOLDER_RE = re.compile(r"\b(todo!|unimplemented!)\s*\(")


def extract_path(payload: dict, platform: str) -> str:
    if platform == "antigravity":
        args = (payload.get("toolCall") or {}).get("args") or {}
        return args.get("Path") or args.get("path") or ""
    tool_input = payload.get("tool_input") or {}
    return tool_input.get("file_path") or tool_input.get("path") or ""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", choices=["antigravity", "claude"], required=True)
    args = parser.parse_args()

    raw = sys.stdin.read().strip()
    if not raw:
        print("{}")
        return 0

    try:
        payload = json.loads(raw)
    except json.JSONDecodeError:
        print("{}")
        return 0

    path = extract_path(payload, args.platform)
    warnings: list[str] = []

    if path.endswith(".rs") and "/src/" in path and os.path.isfile(path):
        try:
            with open(path, "r", encoding="utf-8") as fh:
                for lineno, line in enumerate(fh, start=1):
                    if PLACEHOLDER_RE.search(line):
                        warnings.append(f"{os.path.basename(path)}:{lineno}: {line.strip()}")
                        if len(warnings) >= 5:
                            break
        except OSError:
            pass

    if args.platform == "antigravity":
        # Do not overwrite tool output in Antigravity PostToolUse
        print("{}")
    elif warnings:
        note = (
            "[J2E Post-Edit Guard] Placeholder macro(s) found in production Rust code:\n"
            + "\n".join(f"  - {w}" for w in warnings)
            + "\nReplace placeholders before final handoff."
        )
        print(
            json.dumps(
                {
                    "hookSpecificOutput": {
                        "hookEventName": "PostToolUse",
                        "additionalContext": note,
                    }
                }
            )
        )
    else:
        print("{}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
