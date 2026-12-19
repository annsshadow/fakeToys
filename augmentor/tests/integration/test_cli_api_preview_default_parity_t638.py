# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t638：preview 的 CLI 默认格式必须与 API 同一权威（config.export.default_format）。

t635 遗留的唯一未确证项。现状取证：

* CLI `parser.py:160` 把 `--format` 写死 `default="jsonl"`，命令体
  `cli/commands/export.py:14-22 run_preview` 直接把 `args.format` 交给
  `PreviewGenerator.preview`，**完全不读 config**（尽管 `main()` 已把 config 传进来）。
* API `api/routes/export.py:190` 在没有 format 时读
  `get_pipeline().config.export.default_format`。

出厂值同为 "jsonl" 所以表面一致；把 `config.export.default_format` 改成 "alpaca"
后两侧分叉：API 跟随配置、CLI 仍产出 jsonl —— 同一输入的「默认格式」不是同一个值。
判据：同一输入、同一配置，CLI 与 API 产出同一默认格式。
权威序：请求参数 > 配置键 > 代码内置默认。
"""

import io
import json
import sys
from contextlib import redirect_stdout
from pathlib import Path

import pytest

import cli

AI_DIR = Path(__file__).resolve().parent.parent.parent


@pytest.fixture
def cli_seed(tmp_path, monkeypatch):
    """两个样本，落在 tmp_path，cwd 切到 AI_DIR（config.yaml 所在）"""
    items = [
        {"instruction": "如何申请租房？", "input": "", "output": "登录官网申请"},
        {"instruction": "租房多少钱？", "input": "", "output": "按房型定价"},
    ]
    monkeypatch.chdir(AI_DIR)
    data_file = tmp_path / "t638_seed.json"
    data_file.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
    return data_file


def _run_cli(argv):
    """以给定参数跑真实 main()，返回 (stdout, 解析结果或 None, exit_code)"""
    old_argv = sys.argv
    sys.argv = argv
    buf = io.StringIO()
    code = None
    try:
        with redirect_stdout(buf):
            cli.main()
    except SystemExit as exc:
        code = exc.code
    finally:
        sys.argv = old_argv
    content = buf.getvalue()
    try:
        parsed = json.loads(content)
    except json.JSONDecodeError:
        parsed = None
    return content, parsed, code


class TestCliPreviewDefaultFormatParity:
    def test_cli_preview_default_follows_config(self, cli_seed, monkeypatch):
        """CLI 省略 --format 必须跟随 config.export.default_format（旧代码写死 jsonl）。

        旧形状：parser 默认 "jsonl" ⇒ run_preview 拿到 args.format="jsonl" ⇒ 产出 jsonl，
        配置改 alpaca 也无妨。这条断言 alpaca，旧代码必红。
        """
        real_load = cli.load_config

        def patched(path=None):
            config = real_load(path)
            config.export.default_format = "alpaca"
            return config

        monkeypatch.setattr(cli, "load_config", patched)
        out, parsed, code = _run_cli(
            ["cli", "preview", "--input", str(cli_seed), "--size", "1"]
        )
        assert code is None, out
        assert parsed["format"] == "alpaca", (
            "CLI 默认格式应跟随 config.export.default_format=alpaca，实得 "
            f"{parsed['format']!r}"
        )

    def test_cli_preview_explicit_format_still_wins(self, cli_seed, monkeypatch):
        """显式 --format 仍优先于配置（权威序：请求参数 > 配置键），防止修复过度"""
        real_load = cli.load_config

        def patched(path=None):
            config = real_load(path)
            config.export.default_format = "alpaca"
            return config

        monkeypatch.setattr(cli, "load_config", patched)
        out, parsed, code = _run_cli(
            [
                "cli",
                "preview",
                "--input",
                str(cli_seed),
                "--format",
                "jsonl",
                "--size",
                "1",
            ]
        )
        assert code is None, out
        assert parsed["format"] == "jsonl"

    def test_cli_api_preview_default_parity(self, cli_seed, monkeypatch):
        """同一输入、同一 config.export.default_format，CLI 与 API 产出同一默认格式"""
        from fastapi.testclient import TestClient

        from augmentor import AugmentorPipeline, load_config as real_load
        from api import deps
        from api.main import app

        tmp = cli_seed.parent
        shared = real_load(str(AI_DIR / "config.yaml"))
        shared.export.default_format = "alpaca"
        shared.augmentation.output_dir = str(tmp / "out")
        shared.augmentation.checkpoint_dir = str(tmp / "ckpt")
        shared.versioning.storage_dir = str(tmp / "versions")

        # CLI 侧：main() 的 load_config 返回 shared
        monkeypatch.setattr(cli, "load_config", lambda path=None: shared)
        monkeypatch.chdir(AI_DIR)
        out, cli_parsed, code = _run_cli(
            ["cli", "preview", "--input", str(cli_seed), "--size", "1"]
        )
        assert code is None, out
        cli_fmt = cli_parsed["format"]

        # API 侧：pipeline 用 shared
        instance = AugmentorPipeline(shared)
        monkeypatch.setattr(deps, "_pipeline", instance)
        monkeypatch.chdir(tmp)
        client = TestClient(app)
        resp = client.post(
            "/api/export/preview", json={"input_file": cli_seed.name, "size": 1}
        )
        assert resp.status_code == 200, resp.text
        api_fmt = resp.json()["format"]

        assert cli_fmt == api_fmt == "alpaca", (
            f"CLI 默认格式 {cli_fmt!r} 与 API 默认格式 {api_fmt!r} 应同为 alpaca"
        )
