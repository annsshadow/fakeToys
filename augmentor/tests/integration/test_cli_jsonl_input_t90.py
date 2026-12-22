# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t90：同一个 `--input`，`preview` 也要能读 `.jsonl`（端到端）。"""

import io
import json
import sys
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

from cli import main

AI_DIR = Path(__file__).resolve().parent.parent.parent

ITEMS = [
    {"instruction": f"问{i}", "input": "", "output": f"答{i}"} for i in range(5)
]


def run_cli(argv):
    """运行 main()，返回 (stdout, stderr, 退出码)。"""
    old_argv = sys.argv
    sys.argv = argv
    out, err = io.StringIO(), io.StringIO()
    code = None
    try:
        with redirect_stdout(out), redirect_stderr(err):
            main()
    except SystemExit as exc:
        code = exc.code
    finally:
        sys.argv = old_argv
    return out.getvalue(), err.getvalue(), code


def test_preview_accepts_jsonl_input(tmp_path, monkeypatch):
    monkeypatch.chdir(AI_DIR)
    path = tmp_path / "preview_input.jsonl"
    path.write_text(
        "\n".join(json.dumps(item, ensure_ascii=False) for item in ITEMS) + "\n",
        encoding="utf-8",
    )
    out, err, code = run_cli(["cli.py", "preview", "--input", str(path), "--format", "jsonl"])
    assert code is None, err
    payload = json.loads(out)
    assert payload["format"] == "jsonl"
    assert payload["original_data"] == ITEMS
