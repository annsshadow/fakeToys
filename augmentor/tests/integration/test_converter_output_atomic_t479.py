# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T479：转换产物必须原子落盘（读者要么旧完整快照、要么新完整快照）。

`/api/dataset/convert` 的写边是 `converter.convert_file → _write_file`，
旧实现直接 `open(path, 'w')` 当场截断再逐条写；而同一路径是数据根里的数据集，
`/api/data/load`、导出、二次转换都可能同时打开它 ⇒ 读者会拿到空文件或半份
JSON（JSONDecodeError / UnicodeDecodeError）。

判据：写线程跑完整次转换期间，读线程反复 `json.loads` 同一路径，只允许读到
「转换前的旧内容」或「转换后的完整新内容」，不许出现坏 JSON、也不许出现
第三种条数。
"""

import json
import threading
import time
from pathlib import Path

import pytest

from augmentor.converter import convert_file

COUNT = 20_000


def _write_source(path: Path, count: int) -> list:
    items = [{"instruction": f"new-{i}", "output": "回答" * 8} for i in range(count)]
    path.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
    return items


def test_reader_never_sees_half_written_conversion_output(tmp_path):
    source = tmp_path / "seed.json"
    items = _write_source(source, COUNT)
    out = tmp_path / "out.json"
    old = [{"instruction": "old"}]
    out.write_text(json.dumps(old, ensure_ascii=False), encoding="utf-8")

    stop = threading.Event()
    problems = []

    def reader():
        while not stop.is_set():
            try:
                payload = json.loads(out.read_text(encoding="utf-8"))
            except (FileNotFoundError, PermissionError):
                # Windows 替换瞬间的瞬时占用/消失，不是半读；下一轮再看。
                time.sleep(0.001)
                continue
            except (json.JSONDecodeError, UnicodeDecodeError) as exc:
                problems.append(repr(exc))
                time.sleep(0.001)
                continue
            if payload != old and len(payload) != len(items):
                problems.append(f"torn snapshot: {len(payload)} items")
            # 真实读者是 HTTP 轮询，不是紧循环：留一点缝隙，否则 Windows 上
            # 读者持续占着目标文件会让 os.replace 的有界重试耗尽（那是写失败，
            # 不是半读；本用例要证的是「不许半读」）。
            time.sleep(0.001)

    thread = threading.Thread(target=reader, daemon=True)
    thread.start()
    try:
        convert_file(str(source), str(out), target_format="json")
    finally:
        stop.set()
        thread.join(timeout=5)

    assert problems == [], problems[:3]


def test_the_replace_is_the_atomic_step(tmp_path, monkeypatch):
    """注入反证：去掉原子替换这一步，旧快照必须原样还在、临时件必须清掉"""
    import augmentor.atomic_write as atomic_write_module

    source = tmp_path / "seed.json"
    _write_source(source, 5)
    out = tmp_path / "out.json"
    old = [{"instruction": "old"}]
    out.write_text(json.dumps(old, ensure_ascii=False), encoding="utf-8")

    def boom(_src, _dst):
        raise OSError("injected replace failure")

    monkeypatch.setattr(atomic_write_module, "_replace_with_retry", boom)
    with pytest.raises(OSError):
        convert_file(str(source), str(out), target_format="json")

    assert json.loads(out.read_text(encoding="utf-8")) == old
    assert list(tmp_path.glob(".*.tmp-*")) == []
