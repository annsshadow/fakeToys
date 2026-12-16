#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""C25 supply-chain helper: lock consistency, gitleaks baseline guard, SBOM."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / ".gitleaks.baseline.json"
REPORT = ROOT / ".gitleaks-report.json"
LOCK = ROOT / "augmentor" / "requirements.lock.json"
REQ_INCLUDE = re.compile(r"^\s*-r\s+(.+?)\s*$")
REQ_LINE = re.compile(
    r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)(?:\[[^\]]+\])?\s*(?:[=<>!~].*)?$"
)
LOCAL_PATH = re.compile(r"^\s*[-./]")


def parse_requirements(path: Path, seen: set[Path] | None = None) -> list[str]:
    """Return package names from a requirements file, resolving `-r` includes."""
    seen = set() if seen is None else seen
    path = path.resolve()
    if path in seen:
        return []
    seen.add(path)
    if not path.is_file():
        raise ValueError(f"requirements 文件不存在: {path.relative_to(ROOT)}")
    names: list[str] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        include = REQ_INCLUDE.match(line)
        if include:
            names.extend(parse_requirements(path.parent / include.group(1), seen))
            continue
        if LOCAL_PATH.match(line) or line.startswith(("--", "-e", "-c", "-f", "-i")):
            continue
        match = REQ_LINE.match(line)
        if match:
            name = match.group(1).lower().replace("_", "-")
            if name not in names:
                names.append(name)
    return names


def load_json(path: Path) -> list[dict[str, Any]]:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise ValueError(f"文件不存在: {path.relative_to(ROOT)}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"JSON 解析失败: {path.relative_to(ROOT)}: {exc}") from exc
    if not isinstance(payload, list):
        raise ValueError(f"期望 JSON 数组: {path.relative_to(ROOT)}")
    return [item for item in payload if isinstance(item, dict)]


def finding_id(item: dict[str, Any]) -> tuple[Any, ...]:
    return (
        item.get("RuleID"),
        item.get("File"),
        item.get("Commit"),
        item.get("Secret"),
        item.get("Match"),
        item.get("StartLine"),
        item.get("EndLine"),
        item.get("StartColumn"),
        item.get("EndColumn"),
    )


def baseline_guard() -> int:
    baseline = load_json(BASELINE)
    report = load_json(REPORT)
    baseline_ids = {finding_id(item) for item in baseline}
    new = [item for item in report if finding_id(item) not in baseline_ids]
    if new:
        print(f"::error::gitleaks found {len(new)} new finding(s); baseline accepts reviewed findings only", file=sys.stderr)
        for item in new[:20]:
            print(
                f"  {item.get('File')}:{item.get('StartLine')} {item.get('RuleID')}",
                file=sys.stderr,
            )
        return 1
    print(
        f"gitleaks baseline OK: {len(report)} finding(s), "
        f"{len(baseline_ids)} baseline entry/entries"
    )
    return 0


def lock_check() -> int:
    """Direct requirements names must match the committed generated lock file."""
    requirements = sorted((ROOT / "augmentor").glob("requirements*.txt"))
    if not requirements:
        print("::error::未找到 augmentor/requirements*.txt，无法检查 Python 锁一致性", file=sys.stderr)
        return 1
    try:
        lock = json.loads(LOCK.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        print(
            "::error::缺少 augmentor/requirements.lock.json；请先运行 "
            "scripts/generate-python-lock.py 生成锁文件并提交，再用 pip-audit 审计",
            file=sys.stderr,
        )
        return 1
    except json.JSONDecodeError as exc:
        print(f"::error::requirements.lock.json 解析失败: {exc}", file=sys.stderr)
        return 1
    if not isinstance(lock, dict):
        print("::error::requirements.lock.json 顶层必须是对象", file=sys.stderr)
        return 1
    failures: list[str] = []
    for path in requirements:
        # 与 scripts/generate-python-lock.py 同一口径：CRLF 与 LF 同哈希，
        # 否则锁文件只在一种检出方式下一致（CI 是 LF）。
        digest = hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
        names = parse_requirements(path)
        entry = lock.get(path.name)
        if not isinstance(entry, dict):
            failures.append(f"{path.name}: 锁文件缺少条目")
            continue
        if entry.get("sha256") != digest:
            failures.append(f"{path.name}: requirements 内容已变，请重新生成锁文件")
        locked = entry.get("packages")
        if not isinstance(locked, list):
            failures.append(f"{path.name}: 锁文件 packages 必须是数组")
            continue
        expected = {str(name).lower().replace("_", "-") for name in names}
        actual = {str(name).lower().replace("_", "-") for name in locked}
        if expected != actual:
            missing = sorted(expected - actual)
            extra = sorted(actual - expected)
            failures.append(
                f"{path.name}: 直接依赖不一致 missing={missing} extra={extra}"
            )
    if failures:
        for failure in failures:
            print(f"::error::Python lock consistency: {failure}", file=sys.stderr)
        return 1
    print(
        f"Python lock consistency OK: {len(requirements)} requirements file(s) "
        f"match augmentor/requirements.lock.json"
    )
    return 0


def build_sbom() -> int:
    """Emit a deterministic, placeholder-free SBOM skeleton for the source tree."""
    targets = [
        ("npm/root", ROOT / "package.json"),
        ("npm/oa4rust", ROOT / "oa4rust" / "package.json"),
        ("npm/augmentor-web", ROOT / "augmentor" / "web" / "package.json"),
        ("npm/laiyipao-admin", ROOT / "laiyipao" / "admin" / "package.json"),
        ("npm/laiyipao-miniapp", ROOT / "laiyipao" / "miniapp" / "package.json"),
    ]
    components = []
    for kind, path in targets:
        if not path.is_file():
            continue
        try:
            payload = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            continue
        name = payload.get("name") or path.parent.name
        version = payload.get("version") or "0.0.0"
        components.append(
            {
                "bom-ref": f"{kind}:{name}",
                "type": "application",
                "name": str(name),
                "version": str(version),
            }
        )
    out = ROOT / "sbom.cdx.json"
    out.write_text(
        json.dumps(
            {
                "bomFormat": "CycloneDX",
                "specVersion": "1.6",
                "version": 1,
                "components": sorted(components, key=lambda item: item["bom-ref"]),
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"SBOM written: {out.relative_to(ROOT)} ({len(components)} component(s))")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("baseline-guard", "lock-check", "sbom"))
    args = parser.parse_args()
    if args.command == "baseline-guard":
        return baseline_guard()
    if args.command == "lock-check":
        return lock_check()
    return build_sbom()


if __name__ == "__main__":
    raise SystemExit(main())
