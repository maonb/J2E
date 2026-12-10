#!/usr/bin/env python3
"""Zero-XY Rule PreToolUse guard for both Antigravity and Claude Code.

Blocks writes/edits to `.mao` and `.mao.part` files that introduce forbidden schematic coordinate
keys (x, y, pos, position, coords, rotation, angle, wire_points, segments, bbox).
"""

import argparse
import json
import re
import sys

# Match YAML keys at start of line or inside inline mappings `{ x: 10, y: 20 }`
FORBIDDEN_KEY_RE = re.compile(
    r"(?:^|[\s{,])(x|y|pos|position|coords|coordinates|rotation|angle|wire_points|segments|bbox)\s*:",
    re.MULTILINE,
)


def extract_target(payload: dict, platform: str) -> tuple[str, list[str]]:
    """Return (file_path, list_of_text_chunks_being_written)."""
    if platform == "antigravity":
        tool_call = payload.get("toolCall") or {}
        args = tool_call.get("args") or {}
        path = args.get("Path") or args.get("path") or ""
        chunks: list[str] = []
        if isinstance(args.get("Content"), str):
            chunks.append(args["Content"])
        if isinstance(args.get("Replacement"), str):
            chunks.append(args["Replacement"])
        if isinstance(args.get("Edits"), list):
            for edit in args["Edits"]:
                if isinstance(edit, dict) and isinstance(edit.get("Replacement"), str):
                    chunks.append(edit["Replacement"])
        return path, chunks

    # Claude Code format
    tool_input = payload.get("tool_input") or {}
    path = tool_input.get("file_path") or tool_input.get("path") or ""
    chunks = []
    for key in ("content", "new_string"):
        if isinstance(tool_input.get(key), str):
            chunks.append(tool_input[key])
    if isinstance(tool_input.get("edits"), list):
        for edit in tool_input["edits"]:
            if isinstance(edit, dict) and isinstance(edit.get("new_string"), str):
                chunks.append(edit["new_string"])
    return path, chunks


def find_zero_xy_violations(chunks: list[str]) -> list[str]:
    violations: list[str] = []
    for chunk in chunks:
        for line in chunk.splitlines():
            stripped = line.strip()
            if not stripped or stripped.startswith("#"):
                continue
            for match in FORBIDDEN_KEY_RE.finditer(line):
                key = match.group(1)
                if key not in violations:
                    violations.append(key)
    return violations


def emit_allow(platform: str) -> None:
    if platform == "antigravity":
        print(json.dumps({"decision": "allow"}))
    else:
        print(json.dumps({}))


def emit_deny(platform: str, reason: str) -> None:
    if platform == "antigravity":
        print(json.dumps({"decision": "deny", "reason": reason}))
    else:
        print(
            json.dumps(
                {
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "deny",
                        "permissionDecisionReason": reason,
                    }
                }
            )
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", choices=["antigravity", "claude"], required=True)
    args = parser.parse_args()

    raw = sys.stdin.read().strip()
    if not raw:
        emit_allow(args.platform)
        return 0

    try:
        payload = json.loads(raw)
    except json.JSONDecodeError:
        emit_allow(args.platform)
        return 0

    path, chunks = extract_target(payload, args.platform)
    if not (path.endswith(".mao") or path.endswith(".mao.part")) or not chunks:
        emit_allow(args.platform)
        return 0

    violations = find_zero_xy_violations(chunks)
    if violations:
        reason = (
            f"Zero-XY Rule violation in {path}: forbidden coordinate/layout key(s) "
            f"detected ({', '.join(violations)}). `.mao` and `.mao.part` files must only store "
            f"semantic/electrical definitions and UIDs — never schematic geometry."
        )
        emit_deny(args.platform, reason)
        return 0

    emit_allow(args.platform)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
