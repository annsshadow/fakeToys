# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""A356 候选② 的瞬时窗口守卫：写侧 `os.replace` 期间读侧的另外两形。

`api/deps.py::_read_json_with_retry` 在 L337 只对 `PermissionError` 重试。同一窗口里
读者还会撞上两形：① 目录项正在换名 ⇒ `open()` 抛 `FileNotFoundError`；② 已打开但
内容尚未落定 ⇒ 读到空文本。本文件先钉行为，再钉「耗尽后的归宿不变」：

- 文件真不存在 ⇒ 仍抛 `FileNotFoundError`（路由层照旧折 404），不回 503；
- 空内容 ⇒ 仍抛标准 `JSONDecodeError`（`read_items` 照旧折 400）；
- **非空的坏 JSON 绝不重试**：损坏是确定性错误，重试只会把它藏起来。

零 parametrize；退避用 monkeypatch 的假 sleep 驱动，不依赖真实计时。
"""

import json
import time

import pytest


def _park_and_restore(path, monkeypatch):
    """模拟 os.replace 的窗口：先改名让 open 失败，第一次退避时再恢复。"""
    parked = path.with_suffix(".parked")
    path.rename(parked)
    sleeps = []

    def fake_sleep(seconds):
        sleeps.append(seconds)
        if len(sleeps) == 1:
            parked.rename(path)

    monkeypatch.setattr(time, "sleep", fake_sleep)
    return sleeps


def _empty_then_fill(path, monkeypatch, payload):
    """模拟「已打开但内容未落定」：先读到空文本，第一次退避时写入真内容。"""
    path.write_text("", encoding="utf-8")
    sleeps = []

    def fake_sleep(seconds):
        sleeps.append(seconds)
        if len(sleeps) == 1:
            path.write_text(json.dumps(payload), encoding="utf-8")

    monkeypatch.setattr(time, "sleep", fake_sleep)
    return sleeps


# ------------------------------------------------------------------ 瞬时窗口
def test_missing_file_is_retried_and_then_read(tmp_path, monkeypatch):
    """替换窗口里 open() 先失败：同一路径短暂重试后可用就必须读到，而不是 500/404"""
    from api import deps

    path = tmp_path / "d.json"
    path.write_text(json.dumps([{"instruction": "甲"}], ensure_ascii=False), encoding="utf-8")
    sleeps = _park_and_restore(path, monkeypatch)

    assert deps._read_json_with_retry(path) == [{"instruction": "甲"}]
    assert sleeps == [0.01], "必须只重试一次、固定 10ms 退避"


def test_empty_content_is_retried_and_then_read(tmp_path, monkeypatch):
    """内容尚未落定时读到空文本：重试后读到真内容，而不是折成 400"""
    from api import deps

    path = tmp_path / "d.json"
    sleeps = _empty_then_fill(path, monkeypatch, [{"v": 2}])

    assert deps._read_json_with_retry(path) == [{"v": 2}]
    assert sleeps == [0.01]


# ------------------------------------------------------------------ 耗尽后的归宿不变
def test_missing_file_exhaustion_keeps_file_not_found(tmp_path, monkeypatch):
    """文件真不存在：3 次后仍抛 FileNotFoundError（404 语义不动），不回 503"""
    from api import deps

    deps._READ_RETRY_COUNTS["missing"] = 0
    sleeps = []
    monkeypatch.setattr(time, "sleep", sleeps.append)

    with pytest.raises(FileNotFoundError):
        deps._read_json_with_retry(tmp_path / "absent.json", attempts=3, delay=0.01)
    assert sleeps == [0.01, 0.01], "3 次尝试只该有 2 次退避"
    assert deps._READ_RETRY_COUNTS["missing"] == 3


def test_empty_file_exhaustion_keeps_json_decode_error(tmp_path, monkeypatch):
    """一直是空文件：3 次后仍抛标准 JSONDecodeError（400 语义不动），不回 503"""
    from api import deps

    deps._READ_RETRY_COUNTS["empty"] = 0
    path = tmp_path / "d.json"
    path.write_text("", encoding="utf-8")
    sleeps = []
    monkeypatch.setattr(time, "sleep", sleeps.append)

    with pytest.raises(json.JSONDecodeError):
        deps._read_json_with_retry(path, attempts=3, delay=0.01)
    assert sleeps == [0.01, 0.01]
    assert deps._READ_RETRY_COUNTS["empty"] == 3


# ------------------------------------------------------------------ 绝不掩盖真损坏
def test_corrupt_non_empty_json_is_not_retried(tmp_path, monkeypatch):
    """非空的坏 JSON 是确定性损坏：一次都不重试，直接报错"""
    from api import deps

    path = tmp_path / "d.json"
    path.write_text("{\"instruction\": ", encoding="utf-8")
    sleeps = []
    monkeypatch.setattr(time, "sleep", sleeps.append)

    with pytest.raises(json.JSONDecodeError):
        deps._read_json_with_retry(path)
    assert sleeps == []


def test_read_items_missing_file_still_raises_file_not_found(tmp_path, monkeypatch):
    """端到端：read_items 对不存在的文件仍是 FileNotFoundError，不是 503/400"""
    from api.deps import read_items

    monkeypatch.setattr(time, "sleep", lambda _s: None)
    with pytest.raises(FileNotFoundError):
        read_items(tmp_path / "absent.json")
