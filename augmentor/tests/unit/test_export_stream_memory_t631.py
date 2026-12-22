# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
# -*- coding: utf-8 -*-
"""t631：导出路径的流式读写与 strict 数组读取。

口径：同一份数据在磁盘上时，进程峰值应远小于文件大小。改前实测（17.85MB 数据集）
`json.load` 峰值 4.00×、JSONL 写边再叠 2.67×（行 list + join 整串 + 编码 bytes）。
这里用 tracemalloc + 生成器构造大输入，既避免真的写 500MB，也保证输入本身不被
测试物化。
"""
import csv
import io
import json
import tracemalloc

import pytest

from augmentor.exceptions import DataFormatError
from augmentor.export import Exporter
from augmentor.pipeline import _iter_export_items
from augmentor.streaming import _iter_json_array_items

#: 原生导出格式（预览只实现这六族的转换）
NATIVE = ["jsonl", "llama_factory", "alpaca", "sharegpt", "chatml", "csv"]


def _items(n=4, pad=0):
    return [
        {
            "instruction": f"q{i}" + "填" * pad,
            "input": f"i{i}",
            "output": f"a{i}" + "充" * pad,
            "history": [{"role": "user", "content": "旧"}],
        }
        for i in range(n)
    ]


def _oracle(items, fmt):
    """独立预期：只用转换函数 + 标准库，不复用 export_stream 的写盘代码"""
    exporter = Exporter()
    if fmt == "jsonl":
        return "\n".join(exporter._convert_to_jsonl(items)).encode()
    if fmt == "csv":
        rows = exporter._convert_to_csv(items)
        buf = io.StringIO(newline="")
        if rows:
            writer = csv.DictWriter(buf, fieldnames=list(rows[0].keys()))
            writer.writeheader()
            writer.writerows(rows)
        return buf.getvalue().encode()
    converted = {
        "llama_factory": exporter._convert_to_llama_factory,
        "alpaca": exporter._convert_to_alpaca,
        "sharegpt": exporter._convert_to_sharegpt,
        "chatml": exporter._convert_to_chatml,
    }[fmt](items)
    return json.dumps(
        converted, ensure_ascii=False, separators=(",", ":")).encode()


@pytest.mark.parametrize("fmt", NATIVE)
@pytest.mark.parametrize("items", [[], _items()], ids=["empty", "nonempty"])
def test_stream_export_is_byte_identical(tmp_path, fmt, items):
    """流式写盘与改前的整份写法逐字节一致（含空集：产物存在、零条）"""
    out = tmp_path / f"out_{fmt}.bin"
    Exporter().export_stream(iter(items), str(out), fmt)
    assert out.read_bytes() == _oracle(items, fmt)


def test_export_stream_peak_is_independent_of_dataset_size(tmp_path):
    """写边峰值不随数据集体积增长：12MB+ 产物下峰值仍 < 2MB"""
    n, pad = 5000, 400

    def gen():
        for i in range(n):
            yield {
                "instruction": f"q{i}" + "填" * pad,
                "input": "",
                "output": f"a{i}" + "充" * pad,
            }

    out = tmp_path / "big.jsonl"
    tracemalloc.start()
    try:
        Exporter().export_stream(gen(), str(out), "jsonl")
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()

    size = out.stat().st_size
    assert size > 10 * 1024 * 1024, f"产物只有 {size} 字节，测不到大文件形态"
    assert peak < 2 * 1024 * 1024, (
        f"写边峰值 {peak / 1024 / 1024:.1f}MB，产物 {size / 1024 / 1024:.1f}MB")


def test_iter_export_items_peak_is_far_below_file_size(tmp_path):
    """读边逐条产出：12MB+ 数组文件下峰值 < 2MB（改前 json.load 约 4×）"""
    path = tmp_path / "big.json"
    with open(path, "w", encoding="utf-8") as f:
        f.write("[")
        for i in range(5000):
            if i:
                f.write(",")
            f.write(json.dumps(
                {"instruction": "填" * 400, "output": "充" * 400},
                ensure_ascii=False))
        f.write("]")

    size = path.stat().st_size
    tracemalloc.start()
    try:
        seen = sum(1 for _ in _iter_export_items(str(path)))
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()

    assert seen == 5000
    assert size > 10 * 1024 * 1024
    assert peak < 2 * 1024 * 1024, (
        f"读边峰值 {peak / 1024 / 1024:.1f}MB，文件 {size / 1024 / 1024:.1f}MB")


def test_iter_export_items_yields_array_elements(tmp_path):
    path = tmp_path / "ok.json"
    path.write_text('[{"a": 1}, {"b": 2}]', encoding="utf-8")
    assert list(_iter_export_items(str(path))) == [{"a": 1}, {"b": 2}]


def test_iter_export_items_keeps_json_load_error_for_broken_file(tmp_path):
    """严格读取失败后回退旧口径：错误类型仍是 json.load 的 JSONDecodeError"""
    path = tmp_path / "bad.json"
    path.write_text('[{"a": 1}] junk', encoding="utf-8")
    with pytest.raises(json.JSONDecodeError):
        list(_iter_export_items(str(path)))


@pytest.mark.parametrize(
    "text",
    ['[{"a": 1}', '[{"a": 1},]', '[{"a": 1}] extra'],
    ids=["unclosed", "trailing-comma", "trailing-garbage"],
)
def test_strict_array_reading_rejects_what_json_load_rejects(text):
    """strict 模式与 json.load 对齐：截断 / 尾随逗号 / 多余内容都出声"""
    with pytest.raises(DataFormatError):
        list(_iter_json_array_items(io.StringIO(text), strict=True))
    with pytest.raises(json.JSONDecodeError):
        json.loads(text)


def test_strict_array_reading_accepts_trailing_whitespace():
    assert list(_iter_json_array_items(io.StringIO('[1, 2]  \n'), strict=True)) == [1, 2]


def test_non_strict_keeps_legacy_tolerance():
    """默认模式一字不动：既有的「尽力而为」读法仍然容忍尾随逗号与截断"""
    assert list(_iter_json_array_items(io.StringIO('[{"a": 1},]'))) == [{"a": 1}]
    assert list(_iter_json_array_items(io.StringIO('[{"a": 1}'))) == [{"a": 1}]


def test_strict_array_reading_rejects_garbage_in_a_later_chunk():
    """`]` 与数组后的垃圾分处两块时同样出声（read_size 把它挤到下一块）"""
    text = "[1, 2]   " + " " * 8 + "junk"
    with pytest.raises(DataFormatError):
        list(_iter_json_array_items(io.StringIO(text), read_size=8, strict=True))


def test_export_cleanup_failure_is_logged_not_raised(tmp_path, monkeypatch, caplog):
    """临时件清理失败不顶替真正的写失败：产物已落盘，只记一条 warning"""
    out = tmp_path / "cleanup.jsonl"
    original_unlink = type(out).unlink

    def flaky_unlink(self, *args, **kwargs):
        if self.name.startswith(".cleanup.jsonl.tmp-"):
            raise OSError("cleanup boom")
        return original_unlink(self, *args, **kwargs)

    monkeypatch.setattr(type(out), "unlink", flaky_unlink)
    with caplog.at_level("WARNING"):
        assert Exporter().export_stream(_items(), str(out), "jsonl") == "jsonl"
    assert out.exists()
    assert any("清理导出临时件失败" in record.getMessage()
               for record in caplog.records)
