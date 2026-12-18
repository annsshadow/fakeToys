# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""security-baseline-tools.py 的 SBOM 相关行为测试。

脚本名带连字符无法作为模块导入，所以用子进程调用。
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "scripts" / "security-baseline-tools.py"


def run(*args: str) -> subprocess.CompletedProcess:
    # 子进程的 stdout/stderr 也强制 UTF-8：Windows 控制台默认 GBK，父进程按
    # UTF-8 解码会把中文报错打花，断言只能退化成 ASCII 片段。
    env = {**os.environ, "PYTHONIOENCODING": "utf-8"}
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )


def write_sbom(directory: str, name: str, components: list[dict]) -> Path:
    path = Path(directory) / name
    path.write_text(
        json.dumps(
            {
                "bomFormat": "CycloneDX",
                "specVersion": "1.6",
                "version": 1,
                "components": components,
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    return path


class SbomDiffTest(unittest.TestCase):
    def test_identical_sboms_report_no_change(self) -> None:
        components = [
            {"bom-ref": "cargo:a@1.0.0", "type": "library", "name": "a", "version": "1.0.0"},
            {"bom-ref": "npm:b@2.0.0", "type": "library", "name": "b", "version": "2.0.0"},
        ]
        with tempfile.TemporaryDirectory() as tmp:
            base = write_sbom(tmp, "base.json", components)
            head = write_sbom(tmp, "head.json", components)
            result = run("sbom-diff", str(base), str(head))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("无变化", result.stdout)

    def test_changed_component_is_listed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = write_sbom(tmp, "base.json", [
                {"bom-ref": "cargo:a@1.0.0", "type": "library", "name": "a", "version": "1.0.0"},
            ])
            head = write_sbom(tmp, "head.json", [
                {"bom-ref": "cargo:a@1.0.1", "type": "library", "name": "a", "version": "1.0.1"},
            ])
            result = run("sbom-diff", str(base), str(head))
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("+ cargo:a@1.0.1 (type=library, version=1.0.1)", result.stdout)
        self.assertIn("- cargo:a@1.0.0 (type=library, version=1.0.0)", result.stdout)

    def test_missing_arguments_is_usage_error(self) -> None:
        result = run("sbom-diff", "only-one.json")
        self.assertEqual(result.returncode, 2)
        self.assertIn("sbom-diff 需要两份 SBOM", result.stderr)

    def test_missing_file_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            head = write_sbom(tmp, "head.json", [])
            result = run("sbom-diff", str(Path(tmp) / "absent.json"), str(head))
        self.assertEqual(result.returncode, 2)
        self.assertIn("SBOM 文件不存在", result.stderr)


if __name__ == "__main__":
    unittest.main()
