#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""#[ignore] 清单守卫（#557）：清单外新增即红，清单内腐尸即红。

CI 的 unit-tests / integration-tests 默认跳过 #[ignore] 用例；本守卫保证
每一条 #[ignore] 都在 ignored_tests_allowlist.list 中登记，且附注理由，
防止「SKIP ≠ 通过」被悄悄积累。配合 CI 的 --include-ignored 执行轨，
DB/LDAP/密钥真值等确实无法在 CI 跑的用例必须显式登记，其余由 CI 真跑。

用法：
  python3 oa4rust/scripts/check_ignored_tests.py          # 校验（CI 门禁）
  python3 oa4rust/scripts/check_ignored_tests.py --update # 按当前代码树重建清单
"""
from __future__ import annotations

import argparse
import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
BACKEND = ROOT / "oa4rust" / "backend"
ALLOWLIST = ROOT / "oa4rust" / "tests" / "ignored_tests_allowlist.list"
ATTR = re.compile(r"^\s*#\[ignore(?:\s*=\s*\"([^\"]*)\")?\]")
FN = re.compile(r"\b(?:async\s+)?fn\s+([A-Za-z0-9_]+)")


def find_ignored() -> dict[str, str]:
    """返回 key(<backend 相对路径>::<fn>) -> #[ignore] 理由。"""
    found: dict[str, str] = {}
    duplicates: set[str] = set()
    files = sorted(list((BACKEND / "crates").rglob("*.rs")) + list((BACKEND / "tests").rglob("*.rs")))
    for path in files:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        rel = path.relative_to(BACKEND).as_posix()
        for idx, line in enumerate(lines):
            if not ATTR.match(line):
                continue
            # 跳过注释里提到的 #[ignore] 说明文字
            stripped = line.lstrip()
            if stripped.startswith("//") or stripped.startswith("*"):
                continue
            match = ATTR.match(line)
            reason = (match.group(1) or "").strip() if match else ""
            fn = "?"
            for nxt in lines[idx + 1 : idx + 6]:
                m = FN.search(nxt)
                if m:
                    fn = m.group(1)
                    break
            key = f"{rel}::{fn}"
            if key in found:
                duplicates.add(key)
            found[key] = reason
    if duplicates:
        raise SystemExit("同文件同名 #[ignore] 多条，无法用清单唯一标识：" + ", ".join(sorted(duplicates)))
    return dict(sorted(found.items()))


def read_allowlist() -> dict[str, str]:
    if not ALLOWLIST.exists():
        return {}
    result: dict[str, str] = {}
    for line in ALLOWLIST.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        key, sep, reason = line.partition(" | ")
        if not sep or not reason.strip():
            raise SystemExit(f"清单行缺少 | 理由：{line}")
        if key in result:
            raise SystemExit(f"清单重复条目：{key}")
        result[key] = reason.strip()
    return result


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--update", action="store_true", help="按当前代码树重建清单")
    args = parser.parse_args()
    found = find_ignored()
    if args.update:
        lines = ["# #557 #[ignore] 登记清单：新增 #[ignore] 必须登记且写明为何跳过的理由，",
                "# 否则 python3 oa4rust/scripts/check_ignored_tests.py 即红；条目消失也须同步删除。",
                "# 格式：<backend 相对路径>::<fn> | <理由>"]
        lines += [f"{k} | {v or '(bare #[ignore], 需补理由)'}" for k, v in found.items()]
        ALLOWLIST.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"updated {ALLOWLIST.relative_to(ROOT).as_posix()}: {len(found)} entries")
        return 0
    allow = read_allowlist()
    missing = sorted(set(found) - set(allow))
    stale = sorted(set(allow) - set(found))
    bare = sorted(k for k, v in found.items() if not v and not allow.get(k))
    if missing or stale or bare:
        print("== #[ignore] 清单守卫失败 ==", file=sys.stderr)
        for k in missing:
            print(f"- 新增未登记：{k}（理由：{found[k] or "无"}）", file=sys.stderr)
        for k in stale:
            print(f"- 清单腐尸：{k}", file=sys.stderr)
        for k in bare:
            print(f"- 裸 #[ignore] 无理由：{k}", file=sys.stderr)
        return 2
    print(f"#[ignore] 清单守卫通过：{len(found)} 条全部登记且无腐尸")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())