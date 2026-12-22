# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""实验结果的可复现元数据（t886）。

一次实验要能被别人（或未来的自己）复跑，结果文件里至少要有：
环境（Python / 平台 / 依赖版本 / git commit）、种子、超参、指标。
这里只做最小的记录与原子写盘，不引入任何评测框架。
"""

from __future__ import annotations

import json
import os
import platform
import subprocess
import tempfile
from datetime import datetime, timezone
from importlib import metadata

RESULT_SCHEMA = "llm-lab/result@1"


def package_version(name: str) -> str | None:
    """已安装包的版本；未安装返回 None（torch 是可选依赖）。"""
    try:
        return metadata.version(name)
    except metadata.PackageNotFoundError:
        return None


def git_commit(repo_root: str | None = None) -> str:
    """当前提交；取不到（非 git 目录 / 无 git / 超时）时返回 ``'unknown'``。"""
    root = repo_root or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    try:
        done = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return "unknown"
    sha = done.stdout.strip()
    return sha if done.returncode == 0 and sha else "unknown"


def collect_env(*, now: datetime | None = None, repo_root: str | None = None) -> dict:
    """记录可复现所需的环境快照（只有版本与平台名，不含用户名/绝对路径）。"""
    stamp = now or datetime.now(timezone.utc)
    if stamp.tzinfo is None:
        stamp = stamp.replace(tzinfo=timezone.utc)
    return {
        "created_at": stamp.astimezone(timezone.utc).isoformat(timespec="seconds"),
        "python": platform.python_version(),
        "platform": platform.platform(),
        "numpy": package_version("numpy"),
        "torch": package_version("torch"),
        "git_commit": git_commit(repo_root),
    }


def write_result(path, *, seed, params, results, env: dict | None = None) -> dict:
    """把「环境 + 种子 + 超参 + 结果」原子写入 JSON，并返回该 payload。"""
    payload = {
        "schema": RESULT_SCHEMA,
        "seed": seed,
        "params": params,
        "results": results,
        "env": env or collect_env(),
    }
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=folder, prefix=".result-", suffix=".json")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(payload, f, ensure_ascii=False, indent=2, sort_keys=True)
            f.write("\n")
        os.replace(tmp, path)
    except BaseException:
        if os.path.exists(tmp):
            os.unlink(tmp)
        raise
    return payload
