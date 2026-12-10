#!/usr/bin/env python3
"""PreToolUse Git main-branch protection guard for Antigravity & Claude Code.

Enforces the J2E 3-person team Git policy:
- Subagents work on isolated `agent/<role>/<task>` branches.
- `lead-architect` reviews and merges into `lead/<feature>` via `git merge --no-ff`.
- NO agent may commit, merge, cherry-pick, rebase, reset, or push directly to `main`.
  Only the User merges `lead/<feature>` into `main`.
"""

import argparse
import json
import os
import re
import subprocess
import sys

# Mutating git subcommands forbidden while on `main`
MUTATING_GIT_RE = re.compile(
    r"\bgit\b(?:\s+-[^\s]+|\s+-C\s+\S+)*\s+(commit|merge|cherry-pick|rebase|reset|revert)\b"
)

# Pushing directly to `main` (from any branch)
PUSH_MAIN_RE = re.compile(
    r"\bgit\b(?:\s+-[^\s]+|\s+-C\s+\S+)*\s+push\b[^\n;|&]*(?:\bmain\b|:main\b)"
)

# Compound command switching to `main` and mutating it in one shell call
SWITCH_TO_MAIN_RE = re.compile(
    r"\bgit\b[^\n;|&]*\b(?:checkout|switch)\s+(?:--\s+)?main\b"
)

# Switching away from `main` to a new/other branch BEFORE mutating
SWITCH_NEW_BRANCH_RE = re.compile(
    r"\bgit\b[^\n;|&]*\b(?:checkout\s+-b|switch\s+-c)\s+(?!main\b)\S+"
)


def extract_command_and_cwd(payload: dict, platform: str) -> tuple[str, str]:
    cwd = payload.get("cwd") or os.getcwd()
    if platform == "antigravity":
        args = (payload.get("toolCall") or {}).get("args") or {}
        cmd = args.get("CommandLine") or args.get("command") or ""
        return cmd, cwd
    tool_input = payload.get("tool_input") or {}
    cmd = tool_input.get("command") or ""
    return cmd, cwd


def current_git_branch(cwd: str) -> str:
    try:
        out = subprocess.check_output(
            ["git", "-C", cwd, "rev-parse", "--abbrev-ref", "HEAD"],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=2,
        )
        return out.strip()
    except Exception:
        return ""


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


def check_command(cmd: str, branch: str) -> str | None:
    if not cmd or "git" not in cmd:
        return None

    # 1. Always block pushing directly to `main`
    if PUSH_MAIN_RE.search(cmd):
        return (
            "Protected branch policy: pushing directly to `main` is blocked for AI agents. "
            "Push or finalize on `lead/<feature>` and report to the User to merge into `main`."
        )

    # 2. Block switching to `main` and mutating it in the same command
    if SWITCH_TO_MAIN_RE.search(cmd) and MUTATING_GIT_RE.search(cmd):
        return (
            "Protected branch policy: AI agents may not switch to `main` and commit/merge into it. "
            "Merge subagent branches into `lead/<feature>` with `git merge --no-ff` and report to the User."
        )

    # 3. If currently on `main`, block mutating git commands unless creating/switching to a non-main branch first
    if branch == "main" and MUTATING_GIT_RE.search(cmd):
        if not SWITCH_NEW_BRANCH_RE.search(cmd):
            return (
                "Protected branch policy: current branch is `main`. AI agents must NEVER commit/merge "
                "directly on `main`. Cut `lead/<feature>` (or `agent/<role>/<task>`) first, e.g.: "
                "`git checkout -b lead/<feature> main`."
            )

    return None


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

    cmd, cwd = extract_command_and_cwd(payload, args.platform)
    branch = current_git_branch(cwd)
    reason = check_command(cmd, branch)
    if reason:
        emit_deny(args.platform, reason)
        return 0

    emit_allow(args.platform)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
