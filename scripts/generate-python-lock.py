#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Generate augmentor/requirements.lock.json from the committed requirements files.

This helper records direct dependency names and SHA-256 digests; it never calls
pip, never resolves versions, and never writes credentials or host details.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "security_baseline_tools", SCRIPT_DIR / "security-baseline-tools.py"
)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("无法加载 scripts/security-baseline-tools.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
ROOT, parse_requirements = MODULE.ROOT, MODULE.parse_requirements


def main() -> int:
    directory = ROOT / "augmentor"
    files = sorted(directory.glob("requirements*.txt"))
    if not files:
        print("::error::未找到 augmentor/requirements*.txt", file=sys.stderr)
        return 1
    payload = {
        path.name: {
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "packages": parse_requirements(path),
        }
        for path in files
    }
    out = directory / "requirements.lock.json"
    out.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Python lock written: {out.relative_to(ROOT)} ({len(payload)} file(s))")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
