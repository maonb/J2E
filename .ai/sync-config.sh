#!/usr/bin/env bash
# Sync shared rules and skills from .agents/ (canonical) to .claude/
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$ROOT/.claude/rules" "$ROOT/.claude/skills"

cp -r "$ROOT/.agents/rules/." "$ROOT/.claude/rules/"
cp -r "$ROOT/.agents/skills/." "$ROOT/.claude/skills/"

echo "Synced .agents/{rules,skills} -> .claude/{rules,skills}"
