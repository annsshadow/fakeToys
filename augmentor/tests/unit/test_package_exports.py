# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""augmentor 包导出测试

新增模块必须从包级别导出，保证 import augmentor 可直接使用。
"""

import pytest


class TestVersion:
    def test_version_bumped_to_3_0(self):
        import augmentor
        assert augmentor.__version__ == "3.0.0"


class TestVersionConsistency:
    """版本号单一来源

    ``augmentor.__version__`` 是唯一权威声明。FastAPI 应用元数据、前端
    ``package.json`` 都必须与它一致——历史上这里漂移成了 2.2.0 / 2.0.0 / 1.0.0
    三个值，且没有任何检查会发现。
    """

    def test_fastapi_app_version_follows_package(self):
        import augmentor
        from api.main import app

        assert app.version == augmentor.__version__

    def test_web_package_json_follows_package(self):
        import json
        from pathlib import Path

        import augmentor

        web_pkg = Path(__file__).resolve().parent.parent.parent / "web" / "package.json"
        if not web_pkg.is_file():
            pytest.skip("前端目录不存在")
        assert json.loads(web_pkg.read_text(encoding="utf-8"))["version"] == augmentor.__version__

    def test_docker_compose_default_image_tag_follows_package(self):
        """`docker-compose.yml` 的默认镜像 tag 也是版本号的一份副本

        它写在 ``${IMAGE_TAG:-<默认值>}`` 的兜底位上：不检查的话，直接
        ``docker compose up`` 会得到一个 tag 与代码版本不符的镜像 ——
        和上面两处是同一类漂移，只是更容易被忘掉。
        """
        import re
        from pathlib import Path

        import augmentor

        compose = (
            Path(__file__).resolve().parent.parent.parent / "docker" / "docker-compose.yml"
        )
        if not compose.is_file():
            pytest.skip("docker 目录不存在")

        match = re.search(r"\$\{IMAGE_TAG:-([^}]+)\}", compose.read_text(encoding="utf-8"))
        assert match is not None, "docker-compose.yml 中找不到 IMAGE_TAG 的默认值"
        assert match.group(1) == augmentor.__version__


class TestOutlierExports:
    def test_outlier_detector_exported(self):
        from augmentor import OutlierDetector, OutlierReport, detect_outliers
        assert OutlierDetector is not None
        assert OutlierReport is not None
        assert callable(detect_outliers)

    def test_detect_outliers_integration(self):
        from augmentor import detect_outliers
        report = detect_outliers([{"length": 10}] * 10 + [{"length": 9999}], threshold=2.0)
        assert report.outlier_count >= 1


class TestProfilingExports:
    def test_profiling_exported(self):
        from augmentor import DataProfiler, ProfilingConfig, profile_dataset
        assert DataProfiler is not None
        assert ProfilingConfig is not None
        assert callable(profile_dataset)

    def test_profile_dataset_smoke(self):
        from augmentor import profile_dataset
        report = profile_dataset([{"instruction": "q", "output": "a"}])
        assert report["total_items"] == 1


class TestFeatureDetectExports:
    def test_feature_detector_exported(self):
        from augmentor import FeatureDetector, FeatureInfo, detect_features
        assert FeatureDetector is not None
        assert FeatureInfo is not None
        assert callable(detect_features)

    def test_detect_features_smoke(self):
        from augmentor import detect_features
        report = detect_features([{"instruction": "如何申请"}])
        assert report["total_items"] == 1
        assert "field_features" in report

    def test_all_new_names_in_all(self):
        import augmentor
        for name in ("OutlierDetector", "OutlierReport", "detect_outliers",
                     "DataProfiler", "ProfilingConfig", "profile_dataset",
                     "FeatureDetector", "FeatureInfo", "detect_features"):
            assert name in augmentor.__all__, f"{name} 未加入 __all__"


class TestSymbolIntegrity:
    """包级导出符号的唯一性

    历史上 `QualityReport` 与 `ValidationResult` 各被从两个模块导入到包级别，
    后一次静默覆盖前一次，导致 `augmentor.QualityReport` 指向的类与
    `ReportGenerator.generate()` 实际返回的类不是同一个
    （见 docs/work/augmentor/plans/2026-09-21-001-audit-augmentor-fullstack-optimization-plan.md F2）。
    """

    def test_no_duplicate_names_in_all(self):
        """__all__ 不得有重复项"""
        import augmentor

        duplicates = sorted(
            {n for n in augmentor.__all__ if augmentor.__all__.count(n) > 1}
        )
        assert duplicates == [], f"__all__ 存在重复项: {duplicates}"

    def test_all_entries_are_resolvable(self):
        """__all__ 中的每个名字都必须可解析"""
        import augmentor

        missing = [n for n in augmentor.__all__ if not hasattr(augmentor, n)]
        assert missing == [], f"__all__ 中无法解析的名字: {missing}"

    def test_pipeline_quality_report_points_to_report_module(self):
        """ReportGenerator 产出的类必须就是包级导出的那个"""
        import augmentor
        from augmentor.report import ReportGenerator

        assert augmentor.PipelineQualityReport.__module__ == "augmentor.report"

        from augmentor.quality import QualityScore

        score = QualityScore(
            semantic_similarity=0.9,
            relevance=0.8,
            diversity=0.7,
            total_score=0.8,
            passed=True,
        )
        report = ReportGenerator().generate(
            [{"instruction": "q", "output": "a"}], [score]
        )
        assert isinstance(report, augmentor.PipelineQualityReport), (
            "ReportGenerator.generate() 的返回值必须能通过包级导出的类型做 isinstance 判定"
        )


class TestModuleLevelAllResolvable:
    """模块级 `__all__` 的逐条可解析性

    包级 `__all__` 有 `TestSymbolIntegrity` 守着，模块级没有：
    `augmentor/visualizer.py` 曾把从未定义的 `DataVisualizationConfig` 写进
    `__all__`，`from augmentor.visualizer import *` 在用户手里直接 `AttributeError`，
    而模块本身 `import` 一切正常，所以平时没人发现。

    判据是静态的（只解析源码、不导入模块）：一个条目要么在模块源码里有绑定，
    要么是包根 `augmentor/__init__.py` 的 `__all__` 里列出、且同目录真实存在的子模块。
    后一条是对 CPython 3.12.10 实测行为的如实建模：包的 `__all__` 写
    `["main"]`、同目录有 `main.py` 而包内并未绑定 `main` 时，
    `from pkg import *` 仍会成功——导入系统会把该子模块自动导入并带回命名空间，
    **不会**抛 AttributeError。只有既没绑定、又不是真实子模块的「幽灵名」
    （如 `visualizer.__all__` 里的 `DataVisualizationConfig`）才会让
    star-import 抛 AttributeError。这条结论只在 3.12.10 上实测过，不外推到
    其他版本。

    现行 `api/__init__.py` 取的是显式契约 `__all__: list[str] = []`：包级不声明
    未绑定导出，star-import 不靠自动导入子模块充数。这是更保守的选择，并不
    表示原来的 `["main"]` 会报错（它不会）。

    导入全部模块会把可选依赖与模块级副作用带进这条守卫，所以不取「逐个 import」
    做判据。静态口径的已知近似是只看「模块里有没有这个名字的绑定」，不区分绑定
    发生在哪个作用域。
    """

    #: 沙箱/缓存/归档目录里的脚本不是发布面，扫进来只会让判据随临时文件漂
    _SKIP_DIRS = frozenset({"Temp", "__pycache__", ".pytest_cache", "node_modules", "archive"})

    @staticmethod
    def _project_root():
        from pathlib import Path

        return Path(__file__).resolve().parents[2]

    @classmethod
    def _source_files(cls):
        root = cls._project_root()
        files = []
        for package in ("augmentor", "api"):
            for path in sorted((root / package).rglob("*.py")):
                if not cls._SKIP_DIRS.intersection(path.parts):
                    files.append(path)
        return files

    @staticmethod
    def _all_names(tree):
        """取模块 `__all__` 的字符串条目；不可静态求值（如由变量拼出）时返回 None"""
        import ast

        names = None
        for node in tree.body:
            is_all = isinstance(node, ast.Assign) and any(
                isinstance(t, ast.Name) and t.id == "__all__" for t in node.targets
            )
            if not is_all:
                continue
            value = node.value
            if (
                isinstance(value, ast.BinOp)
                and isinstance(value.op, ast.Add)
                and isinstance(value.left, (ast.List, ast.Tuple))
                and isinstance(value.right, (ast.List, ast.Tuple))
            ):
                value = ast.List(elts=list(value.left.elts) + list(value.right.elts))
            if not isinstance(value, (ast.List, ast.Tuple)):
                return None
            names = [
                elt.value
                for elt in value.elts
                if isinstance(elt, ast.Constant) and isinstance(elt.value, str)
            ]
        return names

    @staticmethod
    def _bound_names(tree):
        """模块源码里出现过的全部绑定名（导入、定义、赋值、循环/with/except 目标）"""
        import ast

        bound = set()
        for node in ast.walk(tree):
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                bound.add(node.name)
            elif isinstance(node, (ast.Import, ast.ImportFrom)):
                bound.update(a.asname or a.name.split(".")[0] for a in node.names)
            elif isinstance(node, (ast.Assign, ast.AnnAssign, ast.AugAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                for target in targets:
                    bound.update(n.id for n in ast.walk(target) if isinstance(n, ast.Name))
            elif isinstance(node, (ast.For, ast.AsyncFor, ast.comprehension)):
                bound.update(n.id for n in ast.walk(node.target) if isinstance(n, ast.Name))
            elif isinstance(node, (ast.With, ast.AsyncWith)):
                for item in node.items:
                    if item.optional_vars is not None:
                        bound.update(
                            n.id for n in ast.walk(item.optional_vars) if isinstance(n, ast.Name)
                        )
            elif isinstance(node, ast.ExceptHandler) and node.name:
                bound.add(node.name)
        return bound

    @staticmethod
    def _submodule_names(path):
        """包根 `augmentor/__init__.py` 里 star-import 能自动解析的子模块名；非包返回空集

        只有真子模块才放行：同目录下存在 `<name>.py` 或 `<name>/__init__.py`。
        名字写错、或者模块根本不是包（目录里没有初始化文件）时都不豁免。
        依据是 CPython 3.12.10 的实测（见类文档）：真实子模块名写在 `__all__`
        里会被导入系统自动导入，不算幽灵导出；幽灵名才会抛 AttributeError。
        """
        if path.name != "__init__.py":
            return set()
        names = set()
        for child in path.parent.iterdir():
            if child.is_file() and child.suffix == ".py" and child.stem != "__init__":
                names.add(child.stem)
            elif child.is_dir() and (child / "__init__.py").is_file():
                names.add(child.name)
        return names

    def test_every_module_level_all_entry_resolves(self):
        import ast

        checked = 0
        problems = []
        root = self._project_root()
        for path in self._source_files():
            tree = ast.parse(path.read_text(encoding="utf-8"))
            names = self._all_names(tree)
            if not names:
                continue
            checked += 1
            resolvable = self._bound_names(tree) | self._submodule_names(path)
            rel = path.relative_to(root).as_posix()
            problems.extend(
                f"{rel}: __all__ 里的 {name!r} 在模块里没有绑定，也不是同包真实存在的子模块"
                for name in names
                if name not in resolvable
            )
        assert checked >= 5, f"只扫到 {checked} 个声明 __all__ 的模块，扫描面可能失效"
        assert problems == [], "模块级 __all__ 有幽灵导出: " + "; ".join(problems)

    def test_api_package_does_not_declare_unbound_exports(self):
        """api 的显式契约：`__all__` 为空，star-import 不靠自动导入子模块充数"""
        import api

        assert api.__all__ == [], "api.__all__ 应保持空列表：包级不声明未绑定导出"
        namespace = {}
        exec("from api import *", namespace)  # noqa: S102 - 被测语义就是 star-import 本身
        assert "main" not in namespace, (
            "from api import * 不应再带出 main；需要请显式 from api import main"
        )
        # 显式子模块导入这条路不受影响
        namespace = {}
        exec("from api import main", namespace)  # noqa: S102 - 被测语义就是显式子模块导入
        assert hasattr(namespace["main"], "app"), "from api import main 仍应拿到带 app 的模块"

    def test_star_import_semantics_for_submodule_and_ghost_names(self, tmp_path, monkeypatch):
        """在隔离的合成包上钉住真实导入语义（CPython 3.12.10 实测）

        - `__all__` 里的名字是同包真实子模块：star-import 自动导入该子模块并成功，
          不抛 AttributeError（所以这种写法是合法的，静态 ratchet 不该误报）；
        - `__all__` 里的名字既没绑定、也不是子模块（幽灵名）：star-import 抛
          AttributeError——这才是 ratchet 要拦的情况，对应 visualizer 的旧问题。
        """
        import sys
        import uuid

        prefix = f"_aug_pkg_probe_{uuid.uuid4().hex[:8]}"
        for suffix, init_source, files in (
            ("real", '__all__ = ["main"]\n', {"main.py": "VALUE = 42\n"}),
            ("ghost", '__all__ = ["ghost"]\n', {"other.py": "VALUE = 1\n"}),
        ):
            pkg_dir = tmp_path / f"{prefix}_{suffix}"
            pkg_dir.mkdir()
            (pkg_dir / "__init__.py").write_text(init_source, encoding="utf-8")
            for name, content in files.items():
                (pkg_dir / name).write_text(content, encoding="utf-8")
        monkeypatch.syspath_prepend(str(tmp_path))

        real_name = f"{prefix}_real"
        ghost_name = f"{prefix}_ghost"
        try:
            namespace = {}
            exec(f"from {real_name} import *", namespace)  # noqa: S102 - 被测语义就是 star-import 本身
            assert "main" in namespace, (
                "真实子模块列进 __all__ 时 star-import 会自动导入它（3.12.10 实测）"
            )
            assert namespace["main"].VALUE == 42

            namespace = {}
            with pytest.raises(AttributeError):
                exec(f"from {ghost_name} import *", namespace)  # noqa: S102 - 被测语义就是 star-import 本身
        finally:
            for module_name in (real_name, f"{real_name}.main", ghost_name):
                sys.modules.pop(module_name, None)

    def test_submodule_exemption_only_covers_real_sibling_submodules(self):
        """判据不放水：同包真实子模块才认，写错的名字与非包模块都不认"""
        root = self._project_root()
        init = root / "api" / "__init__.py"
        assert "main" in self._submodule_names(init)
        assert "no_such_submodule" not in self._submodule_names(init)
        assert self._submodule_names(root / "augmentor" / "visualizer.py") == set()

    def test_dataset_quality_report_points_to_quality_report_module(self):
        """QualityReporter 产出的类必须就是包级导出的那个"""
        import augmentor
        from augmentor.quality_report import QualityReporter

        assert augmentor.DatasetQualityReport.__module__ == "augmentor.quality_report"
        report = QualityReporter().generate_report(
            [{"instruction": "q", "output": "a"}], dataset_name="t"
        )
        assert isinstance(report, augmentor.DatasetQualityReport)

    def test_validation_results_are_distinguishable(self):
        """两个同名 ValidationResult 必须可通过包级名字区分"""
        import augmentor

        assert augmentor.DataValidationResult.__module__ == "augmentor.validation"
        assert (
            augmentor.ConfigValidationResult.__module__
            == "augmentor.config_validator"
        )
        assert augmentor.DataValidationResult is not augmentor.ConfigValidationResult

    def test_legacy_ambiguous_names_are_removed(self):
        """历史歧义名必须在 3.0 彻底移除，而不是继续解析到某个同名类

        这两个名字曾因「两个模块同名、包级导出互相覆盖」而指向与产出方
        不一致的类。保留它们（哪怕带弃用警告）会让 `isinstance` 判定继续
        出错；正确做法是让调用方显式选择语义明确的名字。
        """
        import pytest as _pytest

        import augmentor

        for name in ("QualityReport", "ValidationResult"):
            assert not hasattr(augmentor, name), f"augmentor.{name} 仍可访问"
            with _pytest.raises(AttributeError):
                getattr(augmentor, name)

        # 明确名字必须仍在，否则用户无路可走
        assert augmentor.PipelineQualityReport is not None
        assert augmentor.DatasetQualityReport is not None
        assert augmentor.DataValidationResult is not None
        assert augmentor.ConfigValidationResult is not None

    def test_no_pep562_fallback_hook(self):
        """包级不得再保留 __getattr__ 兜底（它会掩盖拼错的符号名）"""
        import augmentor

        assert "__getattr__" not in vars(augmentor)

    def test_unknown_attribute_raises(self):
        """未定义的属性仍应抛 AttributeError，不能被 __getattr__ 吞掉"""
        import pytest as _pytest

        import augmentor

        with _pytest.raises(AttributeError):
            augmentor.NotARealSymbol
