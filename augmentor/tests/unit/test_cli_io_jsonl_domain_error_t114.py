# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t114：CLI 加载器坏行抛领域异常 DataFormatError（仍可被 except ValueError 接住）。

t90 在 `augmentor/cli/io.py` 的 `.jsonl` 分支里 `raise ValueError(...)`，
`tests/unit/test_exceptions.py::test_no_bare_builtin_raises_left_in_package` 因此变红。
这里先钉住「错误类型 + 可读上下文（文件与行号）+ 原始原因不丢」。
"""

import json

import pytest

from augmentor.cli.io import _load_items
from augmentor.exceptions import DataFormatError


def test_broken_line_raises_domain_error_with_path_and_line(tmp_path):
    path = tmp_path / "data.jsonl"
    path.write_text(
        json.dumps({"instruction": "问一"}, ensure_ascii=False) + "\n{不是 JSON\n",
        encoding="utf-8",
    )
    with pytest.raises(DataFormatError) as info:
        _load_items(str(path))
    message = str(info.value)
    assert str(path) in message and "第 2 行" in message
    assert isinstance(info.value, ValueError)
    assert isinstance(info.value.__cause__, json.JSONDecodeError)
