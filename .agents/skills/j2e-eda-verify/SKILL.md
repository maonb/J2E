---
name: j2e-eda-verify
description: >-
  Run the complete J2E hardware-as-code verification gate: Rust workspace tests,
  clippy lints, ERC checks on examples and mocks, SVG layout render sanity check,
  and Zero-XY compliance audit. Use before final handoff or PR sign-off.
---

# J2E Full EDA Verification Pipeline

Run this verification checklist before declaring any feature, refactor, or 3-person team sprint complete.

## Steps

1. **Rust Unit & Integration Tests**:
   ```bash
   cargo test --workspace
   ```
   *(If output is >100 lines with failures, redirect to `/tmp/j2e_test.log` and triage with `claude_worker:analyze_large_files_or_logs`.)*

2. **Clippy Lint Gate**:
   ```bash
   cargo clippy --workspace --all-targets
   ```

3. **ERC Verification on Examples & Valid Mocks**:
   ```bash
   for f in examples/*.mao examples/mocks/valid_*.mao; do
     [ -f "$f" ] && cargo run -q -p j2e-cli -- check "$f"
   done
   ```

4. **Deterministic Layout & SVG Render Check**:
   ```bash
   cargo run -q -p j2e-cli -- render examples/02_buck_3v3.mao -o /tmp/j2e_verify_1.svg
   cargo run -q -p j2e-cli -- render examples/02_buck_3v3.mao -o /tmp/j2e_verify_2.svg
   diff -q /tmp/j2e_verify_1.svg /tmp/j2e_verify_2.svg
   ```
   *(Diff must be empty to confirm deterministic layout.)*

5. **Zero-XY Compliance Audit**:
   ```bash
   python3 -c '
   import glob, re, sys
   pat = re.compile(r"(?:^|[\s{,])(x|y|pos|position|coords|coordinates|rotation|angle|wire_points|segments|bbox)\s*:")
   bad = []
   for p in glob.glob("examples/**/*.mao", recursive=True) + glob.glob("examples/**/*.mao.part", recursive=True) + glob.glob("parts/**/*.mao.part", recursive=True):
       for i, line in enumerate(open(p), 1):
           if not line.lstrip().startswith("#") and pat.search(line):
               bad.append(f"{p}:{i}: {line.strip()}")
   if bad:
       print("ZERO-XY VIOLATIONS:\n" + "\n".join(bad)); sys.exit(1)
   print("Zero-XY audit PASSED")
   '
   ```

## Reporting Format
Report a concise summary table:
- `cargo test --workspace`: PASS/FAIL
- `cargo clippy`: PASS/WARN/FAIL
- `j2e check` (examples & valid mocks): PASS/FAIL
- Deterministic SVG diff: PASS/FAIL
- Zero-XY audit: PASS/FAIL
