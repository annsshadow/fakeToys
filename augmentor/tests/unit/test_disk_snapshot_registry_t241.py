# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T241：横切守卫 —— 「构造时读盘进内存」的字段必须都有刷新面。

这一族已修过四处（备份索引、版本索引、依赖登记、趋势历史），每处都是先有实例
字段、后有读侧刷新。本守卫把判据做成机械的，新增同类缓存时不再靠人记得：

1. 扫产品面（augmentor 与 api 两个包，排除测试与 Temp），用 AST 找每个类
   `__init__` 里读盘进字段的两形：
   - 直接赋值：形如 self.x = self._load_x()，或 json.load(...) / open(...)；
   - 只调用加载方法：self._load_x()，字段在该方法体里被赋值（如趋势历史）。
2. 每个 `(文件, 类, 字段)` 必须登记在 `REFRESHED`（要求刷新方法真实存在于类里、
   真的从加载函数重赋该字段、且至少一个公开方法调用它）或 `DISK_EXEMPT`
   （必须给非空理由）。
3. 登记表与发现集**恰好相等**：新增缓存不登记即红；登记项被删掉却留着旧行也红。

为什么只罩「构造时读盘」这一形：纯内存缓存（按内容建键、有界 FIFO、显式
invalidate）没有第二份权威可比，把它们也拉进来只会得到一长串豁免。真正的
判据是「内存里那一份能不能被外部写者悄悄变成假话」，也就是这里发现的配对。
"""

import ast
import re
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PRODUCT_DIRS = ("augmentor", "api")
EXCLUDED_PARTS = {"tests", "Temp", "__pycache__"}

#: `(仓内相对路径, 类名, 字段)` → 刷新方法名。刷新方法必须：真实存在、
#: 从加载函数重赋该字段、且被至少一个公开方法调用。
REFRESHED = {
    ("augmentor/backup.py", "DatasetBackup", "_index"): "_reload_index",
    ("augmentor/dependency.py", "DependencyManager", "_datasets"): "_refresh_datasets",
    ("augmentor/dependency.py", "DependencyManager", "_dependencies"): "_refresh_dependencies",
    ("augmentor/quality_trend.py", "QualityTrendTracker", "_trend_history"): "_refresh_history",
    ("augmentor/version_control.py", "DatasetVersionManager", "_index"): "_reload_index",
}

#: `(仓内相对路径, 类名, 字段)` → 为什么不刷新。空理由即红。
DISK_EXEMPT = {
    ("augmentor/cache.py", "DiskCache", "_metadata"):
        "A376 已拍板「维持现状」：跨实例两份账的三种修法分别要动依赖、存量数据可读性或"
        "构造器身份语义，见卷二 A376 行与 L331 的处置；这里不是没发现，是决定不改。",
    ("augmentor/pipeline.py", "AugmentorPipeline", "config"):
        "配置是进程生命周期快照：同进程的写面（POST /api/config 路由）直接改这只对象，"
        "外部改 config.yaml 按既有契约需重启（该端点回执原文写着「部分配置需要重启服务生效」）；"
        "给它加每读刷新会把整只管道变成每次请求重解析配置，判据上也不成立。",
}

_LOAD_NAME = re.compile(r"(^|\.)_?(load|read)(_|$)|^json\.load$|^open$|^read_text$|^read_bytes$")


def _call_name(func: ast.AST) -> str:
    """调用表达式里那串名字（`self._load_x` / `json.load` / `open`）"""
    if isinstance(func, ast.Name):
        return func.id
    if isinstance(func, ast.Attribute):
        base = _call_name(func.value)
        return f"{base}.{func.attr}" if base else func.attr
    return ""


def _is_file_load(node: ast.AST) -> bool:
    """这段表达式是不是从磁盘加载（按被调函数的名字判，不猜变量名）"""
    for sub in ast.walk(node):
        if isinstance(sub, ast.Call) and _LOAD_NAME.search(_call_name(sub.func)):
            return True
    return False


def _self_attr(target: ast.AST):
    """`self._x` → `_x`；别的形状交回 None"""
    if (isinstance(target, ast.Attribute)
            and isinstance(target.value, ast.Name)
            and target.value.id == "self"):
        return target.attr
    return None


def discover_disk_snapshots(sources):
    """从 `{相对路径: 源码}` 里找出所有构造时读盘的实例字段

    Returns:
        `{(相对路径, 类名, 字段)}` 集合
    """
    found = set()
    for rel, text in sources.items():
        try:
            tree = ast.parse(text)
        except SyntaxError:
            continue
        for node in ast.walk(tree):
            if not isinstance(node, ast.ClassDef):
                continue
            methods = {
                fn.name: fn for fn in node.body
                if isinstance(fn, (ast.FunctionDef, ast.AsyncFunctionDef))
            }
            init = methods.get("__init__")
            if init is None:
                continue
            for sub in ast.walk(init):
                if isinstance(sub, ast.Assign):
                    field = _self_attr(sub.targets[0])
                    if field and _is_file_load(sub.value):
                        found.add((rel, node.name, field))
                elif isinstance(sub, ast.AnnAssign):
                    field = _self_attr(sub.target)
                    if field and sub.value is not None and _is_file_load(sub.value):
                        found.add((rel, node.name, field))
                elif isinstance(sub, ast.Expr) and isinstance(sub.value, ast.Call):
                    called = _call_name(sub.value.func)
                    if not called.startswith("self."):
                        continue
                    loader_name = called.split(".", 1)[1]
                    if not re.search(r"^_?(load|read)", loader_name):
                        continue
                    loader = methods.get(loader_name)
                    if loader is None:
                        continue
                    for inner in ast.walk(loader):
                        if isinstance(inner, ast.Assign):
                            field = _self_attr(inner.targets[0])
                            if field:
                                found.add((rel, node.name, field))
    return found


def _product_sources():
    """产品面源码（测试与 Temp 不在判据里）"""
    sources = {}
    for top in PRODUCT_DIRS:
        for path in (ROOT / top).rglob("*.py"):
            rel = path.relative_to(ROOT)
            if EXCLUDED_PARTS & set(rel.parts):
                continue
            sources[rel.as_posix()] = path.read_text(encoding="utf-8")
    return sources


def _class_node(tree: ast.Module, class_name: str):
    for node in ast.walk(tree):
        if isinstance(node, ast.ClassDef) and node.name == class_name:
            return node
    raise AssertionError(f"类不存在：{class_name}")


def _method(class_node: ast.ClassDef, name: str):
    for node in class_node.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
            return node
    return None


def _calls(method: ast.AST, dotted: str) -> bool:
    return any(
        isinstance(sub, ast.Call) and _call_name(sub.func) == dotted
        for sub in ast.walk(method)
    )


def refresh_problems(rel: str, class_node: ast.ClassDef, field: str, refresh: str):
    """刷新面是否真的成立：方法在、真重赋、有公开调用者"""
    problems = []
    method = _method(class_node, refresh)
    if method is None:
        return [f"{rel}::{class_node.name}.{refresh} 不存在"]

    # 方法可以先把加载结果放进局部变量再赋给字段（例如 latest = self._load_index()
    # 之后比对再 self._index = latest），所以局部名也要跟着认。
    loaded_names = {
        target.id
        for sub in ast.walk(method)
        if isinstance(sub, ast.Assign) and _is_file_load(sub.value)
        for target in sub.targets
        if isinstance(target, ast.Name)
    }

    reloads = False
    for sub in ast.walk(method):
        if isinstance(sub, ast.Assign) and _self_attr(sub.targets[0]) == field:
            value = sub.value
            if _is_file_load(value) or (
                isinstance(value, ast.Name) and value.id in loaded_names
            ):
                reloads = True
        elif isinstance(sub, ast.Expr) and isinstance(sub.value, ast.Call):
            called = _call_name(sub.value.func)
            if not called.startswith("self."):
                continue
            loader = _method(class_node, called.split(".", 1)[1])
            if loader is not None and any(
                isinstance(inner, ast.Assign) and _self_attr(inner.targets[0]) == field
                for inner in ast.walk(loader)
            ):
                reloads = True
    if not reloads:
        problems.append(f"{refresh} 没有重新从加载函数赋值 {field}")

    callers = [
        node.name for node in class_node.body
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
        and not node.name.startswith("_")
        and _calls(node, f"self.{refresh}")
    ]
    if not callers:
        problems.append(f"{refresh} 没有被任何公开读入口调用（{class_node.name}）")
    return problems


def test_every_disk_snapshot_is_registered():
    """新增「构造时读盘」字段必须登记，否则当场红"""
    discovered = discover_disk_snapshots(_product_sources())
    registered = set(REFRESHED) | set(DISK_EXEMPT)
    assert discovered == registered, (
        f"未登记的快照：{sorted(discovered - registered)}；"
        f"登记表里已不存在：{sorted(registered - discovered)}。"
        "新增缓存请登记刷新方法，或写进 DISK_EXEMPT 并说明理由。"
    )


def test_registered_refreshes_really_refresh():
    """登记了刷新方法还不够：它必须真的重赋、且从公开读入口被调用"""
    sources = _product_sources()
    problems = []
    for (rel, class_name, field), refresh in REFRESHED.items():
        tree = ast.parse(sources[rel])
        problems += refresh_problems(rel, _class_node(tree, class_name), field, refresh)
    assert problems == [], problems


def test_exemptions_carry_a_reason():
    """豁免不是「留个洞」：每条都要写清为什么」"""
    empty = [key for key, reason in DISK_EXEMPT.items() if not reason.strip()]
    assert empty == [], f"这些配对没有理由：{empty}"


def test_guard_has_teeth_on_an_unregistered_snapshot():
    """注入一只新的「构造时读盘」类：守卫必须点名它

    这就是本守卫在「修复之前」的读数：不登记时它不可能是绿的。
    """
    synthetic = {
        "augmentor/sneaky.py": textwrap.dedent(
            """
            class Sneaky:
                def __init__(self):
                    self._snapshot = self._load_snapshot()

                def _load_snapshot(self):
                    return {}

                def peek(self):
                    return self._snapshot
            """
        )
    }
    discovered = discover_disk_snapshots(synthetic)
    assert discovered == {("augmentor/sneaky.py", "Sneaky", "_snapshot")}
    registered = set()
    assert discovered - registered == discovered


def test_guard_has_teeth_on_a_refresh_that_is_never_called():
    """刷新方法存在但读入口不调它：也必须红，不能只看名字在不在"""
    source = textwrap.dedent(
        """
        class HalfFixed:
            def __init__(self):
                self._index = self._load_index()

            def _load_index(self):
                return {}

            def _reload_index(self):
                self._index = self._load_index()

            def list_entries(self):
                return list(self._index)
        """
    )
    tree = ast.parse(source)
    class_node = _class_node(tree, "HalfFixed")
    problems = refresh_problems("augmentor/half_fixed.py", class_node, "_index", "_reload_index")
    assert problems == ["_reload_index 没有被任何公开读入口调用（HalfFixed）"], problems
