# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""security-baseline-tools.py 的 SBOM 相关行为测试。

脚本名带连字符无法作为模块导入，所以用子进程调用。
"""

import json
import os
import shutil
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


class SbomDiscoveryTest(unittest.TestCase):
    """锁文件是发现式的：新增依赖树不能被静默漏掉（t299 的覆盖缺口）。"""

    def _make_repo(self, tmp: str) -> Path:
        root = Path(tmp)
        (root / "scripts").mkdir()
        shutil.copy2(TOOL, root / "scripts" / TOOL.name)
        subprocess.run(["git", "init", "-q"], cwd=root, check=True)
        return root

    def _run_sbom(self, root: Path) -> subprocess.CompletedProcess:
        env = {**os.environ, "PYTHONIOENCODING": "utf-8"}
        return subprocess.run(
            [sys.executable, str(root / "scripts" / TOOL.name), "sbom"],
            cwd=root,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=env,
        )

    def _components(self, root: Path) -> set[str]:
        payload = json.loads((root / "sbom.cdx.json").read_text(encoding="utf-8"))
        return {component["bom-ref"] for component in payload["components"]}

    def test_every_tracked_go_sum_is_parsed(self) -> None:
        """两份 go.sum 都要进 SBOM；同名模块的不同版本不能互相覆盖。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = self._make_repo(tmp)
            (root / "laiyipao" / "server").mkdir(parents=True)
            (root / "docs" / "site").mkdir(parents=True)
            (root / "laiyipao" / "server" / "go.sum").write_text(
                "example.com/shared v1.0.0 h1:aaa\n", encoding="utf-8"
            )
            (root / "docs" / "site" / "go.sum").write_text(
                "example.com/shared v1.1.0 h1:bbb\n"
                "github.com/pgsty/oink v1.9.0 h1:ccc\n"
                "github.com/pgsty/oink v1.9.0/go.mod h1:ddd\n",
                encoding="utf-8",
            )
            subprocess.run(["git", "add", "-A"], cwd=root, check=True)

            result = self._run_sbom(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            refs = self._components(root)
            self.assertIn("go:example.com/shared@v1.0.0", refs)
            # 同一模块的另一个版本必须独立成条（版本不同即不同组件）
            self.assertIn("go:example.com/shared@v1.1.0", refs)
            self.assertIn("go:github.com/pgsty/oink@v1.9.0", refs)

    def test_miniapp_pnpm_lock_is_parsed(self) -> None:
        """所有被跟踪的 pnpm-lock.yaml 都要进 SBOM（含 laiyipao/miniapp）。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = self._make_repo(tmp)
            (root / "laiyipao" / "miniapp").mkdir(parents=True)
            (root / "pnpm-lock.yaml").write_text(
                "packages:\n  /left-pad@1.0.0:\n    resolution: {}\n", encoding="utf-8"
            )
            (root / "laiyipao" / "miniapp" / "pnpm-lock.yaml").write_text(
                "packages:\n  /@dcloudio/uni-app@3.0.0:\n    resolution: {}\n", encoding="utf-8"
            )
            subprocess.run(["git", "add", "-A"], cwd=root, check=True)

            result = self._run_sbom(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            refs = self._components(root)
            self.assertIn("npm:left-pad@1.0.0", refs)
            self.assertIn("npm:@dcloudio/uni-app@3.0.0", refs)


class SbomDiffGateTest(unittest.TestCase):
    """sbom-diff-gate：只对**新增**开红；删除不阻塞；参数错误仍是 2。"""

    def _sbom(self, tmp: str, name: str, refs: list[str]) -> Path:
        return write_sbom(
            tmp,
            name,
            [{"bom-ref": r, "type": "library", "name": r.split(":")[-1], "version": "1.0.0"} for r in refs],
        )

    def test_added_component_fails_and_is_named(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = self._sbom(tmp, "base.json", ["cargo:a@1.0.0"])
            head = self._sbom(tmp, "head.json", ["cargo:a@1.0.0", "npm:new@2.0.0"])
            result = run("sbom-diff-gate", str(base), str(head))
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("+ npm:new@2.0.0", result.stdout)
        self.assertIn("新增依赖：1", result.stdout)

    def test_removed_component_does_not_block(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = self._sbom(tmp, "base.json", ["cargo:a@1.0.0", "npm:old@1.0.0"])
            head = self._sbom(tmp, "head.json", ["cargo:a@1.0.0"])
            result = run("sbom-diff-gate", str(base), str(head))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("- npm:old@1.0.0", result.stdout)
        self.assertIn("仅删除依赖", result.stdout)

    def test_identical_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = self._sbom(tmp, "base.json", ["cargo:a@1.0.0"])
            head = self._sbom(tmp, "head.json", ["cargo:a@1.0.0"])
            result = run("sbom-diff-gate", str(base), str(head))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("无变化", result.stdout)

    def test_missing_file_is_two(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            head = self._sbom(tmp, "head.json", [])
            result = run("sbom-diff-gate", str(Path(tmp) / "absent.json"), str(head))
        self.assertEqual(result.returncode, 2)
        self.assertIn("SBOM 文件不存在", result.stderr)

    def test_sbom_diff_semantics_unchanged(self) -> None:
        """sbom-diff 对「只删除」仍是 exit 1（它是 diff 工具，不是门禁）。"""
        with tempfile.TemporaryDirectory() as tmp:
            base = self._sbom(tmp, "base.json", ["cargo:a@1.0.0", "npm:old@1.0.0"])
            head = self._sbom(tmp, "head.json", ["cargo:a@1.0.0"])
            result = run("sbom-diff", str(base), str(head))
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("- npm:old@1.0.0", result.stdout)


if __name__ == "__main__":
    unittest.main()

