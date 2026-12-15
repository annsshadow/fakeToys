#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Generate the canonical aggregate-gate `run:` block for C24 workflows."""
from __future__ import annotations

import json
import sys

BODY = """\
set -euo pipefail
NEEDS_JSON='${{ toJSON(needs) }}'
MATCHED_JSON='${{ needs.changes.outputs.matched }}'
ALWAYS_ON_JSON='{always_on}'
GATED_JSON='{gated}'
python3 - "$NEEDS_JSON" "$MATCHED_JSON" "$ALWAYS_ON_JSON" "$GATED_JSON" <<'PY'
import json, sys

results = json.loads(sys.argv[1])
matched = json.loads(sys.argv[2])
always_on = set(json.loads(sys.argv[3]))
gated = set(json.loads(sys.argv[4]))
unknown = set(results) - (always_on | gated)
if unknown:
    print("::error::workflow gate needs unclassified: " + ", ".join(sorted(unknown)))
    sys.exit(1)

failures = []
for name, payload in results.items():
    state = payload["result"]
    if state in ("failure", "cancelled"):
        failures.append(f"{name}={state}")
    if name in always_on and state == "skipped":
        failures.append(f"{name} skipped (core job)")
    if name in gated and matched.get(name) and state == "skipped":
        failures.append(f"{name} skipped with matching paths")

if failures:
    print("::error::workflow gate failed: " + "; ".join(failures))
    sys.exit(1)
print("workflow gate passed")
PY
"""


def render(always_on: list[str], gated: list[str]) -> str:
    return BODY.replace("{always_on}", json.dumps(always_on)).replace("{gated}", json.dumps(gated))


if __name__ == "__main__":
    if len(sys.argv) < 3:
        print("usage: ci-gate-body.py ALWAYS_ON_JSON GATED_JSON", file=sys.stderr)
        raise SystemExit(2)
    print(render(json.loads(sys.argv[1]), json.loads(sys.argv[2])), end="")
