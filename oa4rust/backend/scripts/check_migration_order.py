#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# -*- coding: utf-8 -*-
"""
check_migration_order.py — 迁移目录编号 lint（C8-S1）。

背景：`migrate.rs` 只执行正向迁移（跳过 `*_rollback.sql` 与 `archive/`），
按文件名字典序执行。编号重复不会让运行器报错，却会让「第 N 号迁移」在
执行顺序与回滚配对上都变得不可判定；回滚文件没有同号正向迁移则说明
配对写错（回滚会作用到不存在的对象）。

判据（真实判定，不是存在性检查）：
  1. 文件名必须是 `NNN_描述.sql`（回滚为 `NNN_描述_rollback.sql`）；
  2. 正向迁移编号不得重复；既有重号必须在 allowlist 中逐文件登记并带理由，
     allowlist 与磁盘实际文件集合必须完全一致（新增同号文件不会被旧条目掩盖）；
  3. 每个 `*_rollback.sql` 必须有同号同名正向配对；反向亦然，
     例外只有 allowlist 中登记的、引入回滚约定之前的历史正向迁移；
  4. allowlist 不得残留过时条目（重号消失、基线文件已配上回滚等）。

allowlist：`scripts/migration_allowlist.json`（与脚本同目录，可用 --allowlist 覆盖）。

退出码：
  0  迁移目录通过全部检查；
  1  存在编号重复 / 配对错误 / allowlist 与磁盘不一致；
  2  参数或 allowlist 文件本身读不出来。

用法：
  python scripts/check_migration_order.py
  python scripts/check_migration_order.py --self-test   # 证明同号副本会 exit 1
  python scripts/check_migration_order.py --migrations-dir <dir> --allowlist <json>
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_MIGRATIONS_DIR = ROOT / "migrations"
DEFAULT_ALLOWLIST = Path(__file__).resolve().with_name("migration_allowlist.json")

NAME_RE = re.compile(r"^(\d{3})_.+\.sql$")
ROLLBACK_SUFFIX = "_rollback.sql"


def load_allowlist(path: Path) -> tuple[list[dict], list[dict]]:
    data = json.loads(path.read_text(encoding="utf-8"))
    duplicates = data.get("duplicate_forward_numbers", [])
    unpaired = data.get("forward_without_rollback_baseline", [])
    for entry in duplicates:
        for key in ("number", "files", "reason"):
            if key not in entry:
                raise ValueError(f"allowlist 条目缺字段 {key}: {entry}")
        if not entry["reason"].strip():
            raise ValueError(f"allowlist 条目 {entry['number']} 的理由不能为空")
    for entry in unpaired:
        for key in ("file", "reason"):
            if key not in entry:
                raise ValueError(f"配对基线条目缺字段 {key}: {entry}")
    return duplicates, unpaired


def collect_problems(
    migrations_dir: Path,
    duplicate_entries: list[dict],
    unpaired_baseline: list[dict],
) -> tuple[list[str], dict[str, int]]:
    problems: list[str] = []
    files = sorted(
        p.name for p in migrations_dir.iterdir() if p.is_file() and p.name.endswith(".sql")
    )

    forwards: dict[str, str] = {}  # filename -> number
    rollbacks: dict[str, str] = {}
    for name in files:
        match = NAME_RE.match(name)
        if not match:
            problems.append(f"文件名不符合 NNN_描述.sql 约定: {name}")
            continue
        if name.endswith(ROLLBACK_SUFFIX):
            rollbacks[name] = match.group(1)
        else:
            forwards[name] = match.group(1)

    # ── 2. 正向编号重复 ────────────────────────────────────────────────────
    by_number: dict[str, list[str]] = {}
    for name, number in forwards.items():
        by_number.setdefault(number, []).append(name)

    allowed = {entry["number"]: sorted(entry["files"]) for entry in duplicate_entries}
    for number, names in sorted(by_number.items()):
        names = sorted(names)
        if len(names) < 2:
            if number in allowed:
                problems.append(
                    f"allowlist 过时：{number} 已不再重号，请删除该条目（{', '.join(allowed[number])}）"
                )
            continue
        if number not in allowed:
            problems.append(
                f"正向迁移编号重复 {number}: {', '.join(names)}"
                "（如属有意，必须在 migration_allowlist.json 逐文件登记并写明理由）"
            )
        elif allowed[number] != names:
            problems.append(
                f"正向迁移编号 {number} 的重号文件与 allowlist 不一致:"
                f" 磁盘 {names} vs allowlist {allowed[number]}"
                "（新增同号文件必须单独审查，不能被旧条目掩盖）"
            )

    # ── 3. 正向 / 回滚配对 ─────────────────────────────────────────────────
    forward_bases = {name[: -len(".sql")] for name in forwards}
    rollback_bases = {name[: -len(ROLLBACK_SUFFIX)] for name in rollbacks}

    for base in sorted(rollback_bases - forward_bases):
        problems.append(
            f"回滚文件没有同号同名正向配对: {base}{ROLLBACK_SUFFIX}"
            f"（期望 {base}.sql）"
        )

    baseline = {entry["file"]: entry["reason"] for entry in unpaired_baseline}
    for base in sorted(forward_bases - rollback_bases):
        filename = f"{base}.sql"
        if filename not in baseline:
            problems.append(
                f"正向迁移没有回滚配对: {filename}"
                "（新增回滚文件，或在 allowlist 的 forward_without_rollback_baseline 登记理由）"
            )

    for filename, reason in sorted(baseline.items()):
        base = filename[: -len(".sql")]
        if filename not in forwards:
            problems.append(f"配对基线过时：{filename} 已不存在，请从 allowlist 删除")
        elif base in rollback_bases:
            problems.append(
                f"配对基线过时：{filename} 已有回滚配对，请从 allowlist 删除（理由: {reason}）"
            )

    stats = {
        "forward": len(forwards),
        "rollback": len(rollbacks),
        "paired": len(forward_bases & rollback_bases),
        "forward_only": len(forward_bases - rollback_bases),
        "rollback_only": len(rollback_bases - forward_bases),
        "duplicate_groups": sum(1 for names in by_number.values() if len(names) > 1),
        "allowlisted_duplicate_groups": len(allowed),
    }
    return problems, stats


def run_check(migrations_dir: Path, allowlist: Path) -> int:
    if not migrations_dir.is_dir():
        print(f"ERROR: 迁移目录不存在: {migrations_dir}", file=sys.stderr)
        return 2
    duplicate_entries, unpaired_baseline = load_allowlist(allowlist)
    problems, stats = collect_problems(
        migrations_dir, duplicate_entries, unpaired_baseline
    )
    summary = (
        f"正向 {stats['forward']} / 回滚 {stats['rollback']}"
        f"（配对 {stats['paired']}，仅正向 {stats['forward_only']}，仅回滚 {stats['rollback_only']}）；"
        f"正向重号 {stats['duplicate_groups']} 组（allowlist {stats['allowlisted_duplicate_groups']} 组）"
    )
    if problems:
        print(f"FAIL: {migrations_dir} 有 {len(problems)} 个问题（{summary}）")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"OK: {migrations_dir}（{summary}）")
    return 0


def _cli(migrations_dir: Path, allowlist: Path, extra: list[str]) -> subprocess.CompletedProcess:
    command = [
        sys.executable,
        str(Path(__file__).resolve()),
        "--migrations-dir",
        str(migrations_dir),
        "--allowlist",
        str(allowlist),
        *extra,
    ]
    return subprocess.run(
        command, capture_output=True, text=True, encoding="utf-8", errors="replace"
    )


def run_self_test(migrations_dir: Path, allowlist: Path) -> int:
    """在临时副本上注入错误，证明 lint 会红（基线必须先绿）。"""
    ok = True

    baseline = _cli(migrations_dir, allowlist, [])
    print(f"[self-test] 基线: exit={baseline.returncode}（期望 0）")
    print(f"  {baseline.stdout.strip() or baseline.stderr.strip()}")
    ok = ok and baseline.returncode == 0

    with tempfile.TemporaryDirectory(prefix="migration_lint_selftest_") as tmp:
        probe = Path(tmp) / "migrations"
        shutil.copytree(migrations_dir, probe)
        first_forward = sorted(
            p.name for p in probe.glob("*.sql") if not p.name.endswith(ROLLBACK_SUFFIX)
        )[0]

        duplicate = probe / f"{first_forward[: -len('.sql')]}_selftest_duplicate.sql"
        shutil.copyfile(probe / first_forward, duplicate)
        result = _cli(probe, allowlist, [])
        print(f"[self-test] 同号副本 {duplicate.name}: exit={result.returncode}（期望非 0）")
        for line in result.stdout.splitlines():
            if "编号重复" in line:
                print(f"  {line.strip()}")
                break
        ok = ok and result.returncode != 0 and "编号重复" in result.stdout
        duplicate.unlink()

        first_rollback = sorted(probe.glob(f"*{ROLLBACK_SUFFIX}"))[0].name
        orphan = probe / "999_selftest_orphan_rollback.sql"
        shutil.copyfile(probe / first_rollback, orphan)
        result = _cli(probe, allowlist, [])
        print(f"[self-test] 无正向配对的回滚副本 {orphan.name}: exit={result.returncode}（期望非 0）")
        for line in result.stdout.splitlines():
            if "没有同号同名正向配对" in line:
                print(f"  {line.strip()}")
                break
        ok = ok and result.returncode != 0 and "没有同号同名正向配对" in result.stdout
        orphan.unlink()

        clean = _cli(probe, allowlist, [])
        print(f"[self-test] 清理后的临时副本: exit={clean.returncode}（期望 0）")
        ok = ok and clean.returncode == 0

    print("[self-test] PASS：基线绿、注入同号副本/孤儿回滚后必红" if ok else "[self-test] FAIL")
    return 0 if ok else 1


def main() -> int:
    # Windows 控制台的默认代码页不一定是 UTF-8；统一按 UTF-8 输出，
    # 避免 CI / Git Bash 里中文提示变成乱码。
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is not None:
            reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="迁移目录编号 lint（C8-S1）")
    parser.add_argument(
        "--migrations-dir",
        type=Path,
        default=DEFAULT_MIGRATIONS_DIR,
        help=f"迁移目录（默认 {DEFAULT_MIGRATIONS_DIR}）",
    )
    parser.add_argument(
        "--allowlist",
        type=Path,
        default=DEFAULT_ALLOWLIST,
        help=f"allowlist JSON（默认 {DEFAULT_ALLOWLIST}）",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="在临时副本上注入同号副本与孤儿回滚，证明会非零退出（要求基线先绿）",
    )
    args = parser.parse_args()
    try:
        if args.self_test:
            return run_self_test(args.migrations_dir, args.allowlist)
        return run_check(args.migrations_dir, args.allowlist)
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
