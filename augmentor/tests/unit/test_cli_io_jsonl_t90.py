# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t90：CLI 共用加载器 `_load_items` 要认 `.jsonl`。

同一个 `--input` 参数，`convert` / `augment` 与 Web 上传都吃 `.jsonl`，而 preview /
quality / export / profiling 等 8 个命令组经 `_load_items` 只做 `json.load`，
对 `.jsonl` 直接抛 `Extra data`。这里钉住按扩展名分流后两条路都通。
"""

import json

import pytest

from augmentor.cli.io import _load_items

ITEMS = [
    {"instruction": "问一", "input": "", "output": "答一"},
    {"instruction": "问二", "input": "上文", "output": "答二"},
]


def _write_jsonl(path, rows):
    """把 rows 写成一行一条 JSON 的 .jsonl，返回路径。"""
    path.write_text(
        "\n".join(json.dumps(row, ensure_ascii=False) for row in rows) + "\n",
        encoding="utf-8",
    )
    return path


class TestLoadItemsJsonl:
    """`.jsonl` 走逐行解析，`.json` 保持原来的整段数组语义。"""

    def test_reads_jsonl_line_by_line(self, tmp_path):
        path = _write_jsonl(tmp_path / "data.jsonl", ITEMS)
        assert _load_items(str(path)) == ITEMS

    def test_blank_lines_are_skipped(self, tmp_path):
        path = tmp_path / "data.jsonl"
        path.write_text(
            json.dumps(ITEMS[0], ensure_ascii=False) + "\n\n   \n"
            + json.dumps(ITEMS[1], ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
        assert _load_items(str(path)) == ITEMS

    def test_broken_line_names_the_line(self, tmp_path):
        path = tmp_path / "data.jsonl"
        path.write_text(
            json.dumps(ITEMS[0], ensure_ascii=False) + "\n{不是 JSON\n",
            encoding="utf-8",
        )
        with pytest.raises(ValueError, match="第 2 行"):
            _load_items(str(path))

    def test_json_array_still_reads(self, tmp_path):
        path = tmp_path / "data.json"
        path.write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
        assert _load_items(str(path)) == ITEMS
