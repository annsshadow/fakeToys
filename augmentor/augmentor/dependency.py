# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据集依赖管理模块

提供数据集依赖关系管理功能。
"""

import json
import logging
from typing import List, Dict, Optional, Any, Set
from dataclasses import dataclass, field, fields
from pathlib import Path

from .atomic_write import atomic_write_json, path_lock
from .exceptions import DataValidationError, DatasetAlreadyRegistered
from .validation import require_choice
from datetime import datetime

logger = logging.getLogger(__name__)

#: L199（B265）：`get_dependencies(direction=)` 的方向封闭清单（A77 单一权威）。
#: 改前三条分支各跟一个字面量比，未知值**一条都不命中** ⇒ 返回 `[]`，用户读到的是
#: 「这个数据集没有任何依赖」这个**正面论断**，而不是「参数写错了」。这与
#: 「静默回落默认分支」是同一族的另一面：那里给错结果，这里给错结论。
DEPENDENCY_DIRECTIONS = ("upstream", "downstream", "both")

#: L209（B265 备注）：依赖类型的封闭清单（A77 单一权威）。
#: 该字段全仓**零分支读取**（只在 `to_dict()` 与依赖图里原样回显），所以收紧
#: 它不改变任何行为——补的是「拼错了没人知道」这一格。实测测试里用过的值
#: 只有 `derived`（清单成员），本判据不误伤。
DEPENDENCY_TYPES = ("derived", "merged", "filtered", "transformed")


@dataclass
class Dependency:
    """依赖关系"""
    source_dataset: str
    target_dataset: str
    dependency_type: str  # derived, merged, filtered, transformed
    description: str = ""
    created_at: str = ""
    
    def to_dict(self) -> Dict:
        """转换为字典"""
        return {
            "source_dataset": self.source_dataset,
            "target_dataset": self.target_dataset,
            "dependency_type": self.dependency_type,
            "description": self.description,
            "created_at": self.created_at
        }


@dataclass
class DatasetInfo:
    """数据集信息"""
    dataset_id: str
    name: str
    description: str
    path: str
    item_count: int
    created_at: str
    updated_at: str
    tags: List[str] = field(default_factory=list)
    metadata: Dict[str, Any] = field(default_factory=dict)
    
    def to_dict(self) -> Dict:
        """转换为字典"""
        return {
            "dataset_id": self.dataset_id,
            "name": self.name,
            "description": self.description,
            "path": self.path,
            "item_count": self.item_count,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "tags": self.tags,
            "metadata": self.metadata
        }


class DependencyManager:
    """依赖管理器
    
    提供数据集依赖关系管理功能。
    """
    
    def __init__(self, registry_path: str = ".dependency_registry"):
        """初始化依赖管理器
        
        Args:
            registry_path: 注册表路径
        """
        self._registry_path = Path(registry_path)
        # 构造不碰磁盘（A307 / L249）：读面曾把注册表目录建出来，父目录由写侧自建
        
        self._datasets_file = self._registry_path / "datasets.json"
        self._dependencies_file = self._registry_path / "dependencies.json"
        
        # L290（A396）：这份快照只供**读面**用，写面从不在它上面改完整份写回（理由与实测
        # 读数见 `_load_datasets`）。构造这一格也住进同一把目录锁：Windows 上一个正被
        # `os.replace` 的目标文件会让裸 `open(..., 'r')` 抛 EACCES，锁外读实测能撞上。
        with path_lock(self._registry_path):
            self._datasets: Dict[str, DatasetInfo] = self._load_datasets()
            self._dependencies: List[Dependency] = self._load_dependencies()
    
    def _load_file(self, path: Path, default: Any) -> Any:
        """加载注册表文件

        Args:
            path: 文件路径
            default: 文件不存在时的默认值

        Returns:
            文件内容

        Raises:
            DataValidationError: 文件存在但不是合法 JSON（t528：点名文件与行列，
                改前这里裸抛 ``JSONDecodeError``，六条依赖端点因此一并 500）
        """
        if path.exists():
            with open(path, 'r', encoding='utf-8') as f:
                try:
                    return json.load(f)
                except json.JSONDecodeError as e:
                    raise DataValidationError(
                        f"依赖注册表文件 {path.name} 不是合法 JSON"
                        f"（第 {e.lineno} 行第 {e.colno} 列）"
                    ) from e
        return default

    def _load_dependencies(self) -> List[Dependency]:
        """加载依赖关系

        Returns:
            依赖列表

        Raises:
            DataValidationError: 顶层不是数组、某条不是对象或字段不合法
                （t528：点名第几条；改前 ``Dependency(**dep)`` 的 TypeError 直落 500）
        """
        data = self._load_file(self._dependencies_file, [])
        if not isinstance(data, list):
            raise DataValidationError(
                f"依赖注册表文件 {self._dependencies_file.name} 顶层必须是数组，"
                f"实际是 {type(data).__name__}"
            )
        dependencies: List[Dependency] = []
        for index, dep in enumerate(data, start=1):
            if not isinstance(dep, dict):
                raise DataValidationError(
                    f"依赖注册表文件 {self._dependencies_file.name} 第 {index} 条必须是对象，"
                    f"实际是 {type(dep).__name__}"
                )
            try:
                dependencies.append(Dependency(**dep))
            except TypeError as e:
                raise DataValidationError(
                    f"依赖注册表文件 {self._dependencies_file.name} 第 {index} 条字段不合法: {e}"
                ) from e
        return dependencies
    
    def _save_datasets(self):
        """保存数据集信息"""
        data = {k: v.to_dict() for k, v in self._datasets.items()}
        atomic_write_json(self._datasets_file, data)
    
    def _save_dependencies(self):
        """保存依赖关系"""
        data = [dep.to_dict() for dep in self._dependencies]
        atomic_write_json(self._dependencies_file, data)
    
    def register_dataset(self, name: str, path: str, item_count: int,
                        description: str = "", tags: List[str] = None,
                        metadata: Dict[str, Any] = None) -> DatasetInfo:
        """注册数据集
        
        Args:
            name: 数据集名称
            path: 数据集路径
            item_count: 数据数量
            description: 描述
            tags: 标签
            metadata: 元数据
        
        Returns:
            数据集信息
        """
        import hashlib
        
        dataset_id = hashlib.md5(name.encode()).hexdigest()[:8]
        now = datetime.now().isoformat()
        
        info = DatasetInfo(
            dataset_id=dataset_id,
            name=name,
            description=description,
            path=path,
            item_count=item_count,
            created_at=now,
            updated_at=now,
            tags=tags or [],
            metadata=metadata or {}
        )
        
        # L290（A396）：「锁内重读 → 改 → 整份写回」三步合成一趟。`atomic_write_json`
        # 只保证读者看不见半份，保证不了写者不互相覆盖（`atomic_write.py` 的 L273 段
        # 同一条口径）；锁按注册表目录取，与 `versioning.py` 用目录做键同一形状。
        with path_lock(self._registry_path):
            self._datasets = self._load_datasets()
            # L332 / A306：同名（同 id）再登记是覆盖，会刷新 created_at、
            # 并用第二次的空 description/tags 抹掉旧值。改判为 409 ⇒ 判在
            # 写回之前（与 _load_datasets 的「锁内重读」同一把锁内，无 TOCTOU）。
            if dataset_id in self._datasets:
                raise DatasetAlreadyRegistered(dataset_id, name)
            self._datasets[dataset_id] = info
            self._save_datasets()
        
        logger.info(f"数据集注册成功: {name} ({dataset_id})")
        return info
    
    def _load_datasets(self) -> Dict[str, DatasetInfo]:
        """整份读登记账（L290 / A396：构造与写面共用这一只）

        存在理由是一次实测，不是一种洁癖。改前任一只管理器把「构造时读到的整份
        快照」改完就整份写回，而路由面每支请求新建一只（`system_ops._dependency_manager`）
        ⇒ 两支线程的读都发生在对方的写之前。仓外探针（20 支线程同一时刻各登记一条，
        逐支一个新实例）读数：**盘上 1 条、丢 19 条**，另有 1 支 `PermissionError`
        （两支同时把各自的临时件换到同一个 `datasets.json`，Windows 瞬时拒绝访问，
        `atomic_write.py` 的 5 次退避上限内没换上）⇒ 20 支全回 200 而 19 条登记凭空消失。
        同一形状在 `add_dependency` / `remove_dependency` 各一份，所以三处一起收。

        Returns:
            `dataset_id -> DatasetInfo`；注册表还不存在时为空账

        Raises:
            DataValidationError: 顶层不是对象、条目不是对象或缺少必填字段
                （t528：点名条目；未知字段忽略并记 warning，向前兼容新版 SDK 多写的格）
        """
        data = self._load_file(self._datasets_file, {})
        if not isinstance(data, dict):
            raise DataValidationError(
                f"依赖注册表文件 {self._datasets_file.name} 顶层必须是对象"
                f"（dataset_id → 条目），实际是 {type(data).__name__}"
            )
        known = {f.name for f in fields(DatasetInfo)}
        datasets: Dict[str, DatasetInfo] = {}
        for key, value in data.items():
            if not isinstance(value, dict):
                raise DataValidationError(
                    f"依赖注册表文件 {self._datasets_file.name} 条目 {key!r} 必须是对象，"
                    f"实际是 {type(value).__name__}"
                )
            unknown = sorted(set(value) - known)
            if unknown:
                logger.warning(f"依赖注册表条目 {key!r} 含未知字段，已忽略: {unknown}")
            try:
                datasets[key] = DatasetInfo(**{k: v for k, v in value.items() if k in known})
            except TypeError as e:
                raise DataValidationError(
                    f"依赖注册表文件 {self._datasets_file.name} 条目 {key!r} 字段不合法: {e}"
                ) from e
        return datasets
    
    def get_dataset(self, dataset_id: str) -> Optional[DatasetInfo]:
        """获取数据集信息
        
        Args:
            dataset_id: 数据集ID
        
        Returns:
            数据集信息
        """
        self._refresh_datasets()
        return self._datasets.get(dataset_id)
    
    def list_datasets(self) -> List[DatasetInfo]:
        """列出所有数据集
        
        Returns:
            数据集列表
        """
        self._refresh_datasets()
        return list(self._datasets.values())
    
    def add_dependency(self, source_dataset: str, target_dataset: str,
                      dependency_type: str, description: str = "",
                      *, validate_graph: bool = False) -> Dependency:
        """添加依赖关系
        
        Args:
            source_dataset: 源数据集
            target_dataset: 目标数据集
            dependency_type: 依赖类型（derived / merged / filtered / transformed）
            description: 描述
            validate_graph: 是否在同一把目录锁内复检自环 / 端点存在 / 同向重复边
                （HTTP 建边入口置 True；SDK 既有调用维持 False 的宽松语义）
        
        Returns:
            依赖关系

        Raises:
            DataValidationError: `dependency_type` 不在封闭清单内
        """
        # L209：见常量处的实测说明（零分支读取 ⇒ 收紧无行为影响）。
        # None 单独先判：本参数是**必填位置参数**，`require_choice` 对 None
        # 放行（那是「没传」的语义），而这里显式传 null 就是另一件事。
        if dependency_type is None:
            raise DataValidationError(
                "dependency_type 不能为 null，合法取值: "
                f"{' / '.join(DEPENDENCY_TYPES)}"
            )
        require_choice("dependency_type", dependency_type,
                       choices=DEPENDENCY_TYPES)

        dep = Dependency(
            source_dataset=source_dataset,
            target_dataset=target_dataset,
            dependency_type=dependency_type,
            description=description,
            created_at=datetime.now().isoformat()
        )
        
        # L290（A396）：同一把目录锁里的「重读→追加→写回」，理由见 `register_dataset`。
        with path_lock(self._registry_path):
            self._dependencies = self._load_dependencies()
            if validate_graph:
                # t370 / F5：路由面的锁外预检只能看见旧快照；把自环、端点存在与同向重复
                # 三类判决收进同一把目录锁，两支交错请求不会再各自追加出重复边。
                if source_dataset == target_dataset:
                    raise DataValidationError(f"数据集不能依赖自己: {source_dataset}")
                datasets = self._load_datasets()
                for endpoint in (source_dataset, target_dataset):
                    if endpoint not in datasets:
                        raise DataValidationError(f"数据集不存在: {endpoint}")
                if any(
                    d.source_dataset == source_dataset and d.target_dataset == target_dataset
                    for d in self._dependencies
                ):
                    raise DataValidationError(
                        f"依赖边已存在: {source_dataset} -> {target_dataset}"
                    )
            self._dependencies.append(dep)
            self._save_dependencies()
        
        logger.info(f"依赖关系添加成功: {source_dataset} -> {target_dataset}")
        return dep
    
    def get_dependencies(self, dataset_id: str, direction: str = "both") -> List[Dependency]:
        """获取依赖关系
        
        Args:
            dataset_id: 数据集ID
            direction: 方向 (upstream, downstream, both)
        
        Returns:
            依赖列表

        Raises:
            DataValidationError: `direction` 不是 upstream/downstream/both 之一
        """
        if direction is None:
            raise DataValidationError(
                "direction 不能为 null，合法取值: "
                f"{' / '.join(DEPENDENCY_DIRECTIONS)}"
            )
        require_choice("direction", direction, choices=DEPENDENCY_DIRECTIONS)

        self._refresh_dependencies()
        result = []
        
        for dep in self._dependencies:
            if direction == "upstream" and dep.target_dataset == dataset_id:
                result.append(dep)
            elif direction == "downstream" and dep.source_dataset == dataset_id:
                result.append(dep)
            elif direction == "both" and (dep.source_dataset == dataset_id or dep.target_dataset == dataset_id):
                result.append(dep)
        
        return result
    
    def remove_dependency(self, source_dataset: str, target_dataset: str) -> bool:
        """移除依赖关系
        
        Args:
            source_dataset: 源数据集
            target_dataset: 目标数据集
        
        Returns:
            是否成功移除
        """
        # L290（A396）：删除同样是「整份读→整份写回」，不收进锁就会把别人新增的
        # 依赖连同自己的删除一起写回旧快照。
        with path_lock(self._registry_path):
            self._dependencies = self._load_dependencies()
            original_count = len(self._dependencies)
            self._dependencies = [
                dep for dep in self._dependencies
                if not (dep.source_dataset == source_dataset and dep.target_dataset == target_dataset)
            ]
            
            if len(self._dependencies) < original_count:
                self._save_dependencies()
                logger.info(f"依赖关系移除成功: {source_dataset} -> {target_dataset}")
                return True
            
            return False
    
    def get_dependency_graph(self) -> Dict:
        """获取依赖图
        
        Returns:
            依赖图
        """
        self._refresh_datasets()
        self._refresh_dependencies()
        graph = {
            "nodes": [],
            "edges": []
        }
        
        # 添加节点
        for dataset_id, info in self._datasets.items():
            graph["nodes"].append({
                "id": dataset_id,
                "name": info.name,
                "item_count": info.item_count
            })
        
        # 添加边
        for dep in self._dependencies:
            graph["edges"].append({
                "source": dep.source_dataset,
                "target": dep.target_dataset,
                "type": dep.dependency_type
            })
        
        return graph
    
    def validate_dependencies(self) -> List[Dict]:
        """验证依赖关系
        
        Returns:
            验证结果
        """
        self._refresh_datasets()
        self._refresh_dependencies()
        issues = []
        
        for dep in self._dependencies:
            # 检查源数据集是否存在
            if dep.source_dataset not in self._datasets:
                issues.append({
                    "type": "missing_source",
                    "dependency": dep.to_dict(),
                    "message": f"源数据集不存在: {dep.source_dataset}"
                })
            
            # 检查目标数据集是否存在
            if dep.target_dataset not in self._datasets:
                issues.append({
                    "type": "missing_target",
                    "dependency": dep.to_dict(),
                    "message": f"目标数据集不存在: {dep.target_dataset}"
                })
        
        # A310 / L311：加环检测（DFS 染色）。改前这一族只发两种 type
        # （missing_source / missing_target），成环时 `issues` 里零报告 ⇒
        # 页面上「校验问题 0 就绿」那一格读成「依赖关系没问题」——而一个环会让
        # 下游任何按依赖顺序重建的流程死循环。
        issues.extend(self._detect_cycles())
        
        return issues
    
    def remove_dataset(self, dataset_id: str) -> bool:
        """注销一个已登记数据集，并清掉与它相连的依赖边（L338/A309）。

        与 register_dataset / add_dependency 同一把目录锁内「重读 → 改 → 写回」，
        避免跨请求丢更新；不存在时返回 False 不抛异常（DELETE 幂等）。
        两条边一起清是为了不留下悬空端点：validate_dependencies 会把指向已注销
        节点的边报成 missing_source / missing_target，注销时就该顺手收干净。
        """
        with path_lock(self._registry_path):
            datasets = self._load_datasets()
            if dataset_id not in datasets:
                return False
            del datasets[dataset_id]
            kept = [d for d in self._load_dependencies()
                    if d.source_dataset != dataset_id and d.target_dataset != dataset_id]
            atomic_write_json(self._datasets_file,
                              {k: v.to_dict() for k, v in datasets.items()})
            atomic_write_json(self._dependencies_file, [d.to_dict() for d in kept])
            self._datasets, self._dependencies = datasets, kept
            return True

    def _detect_cycles(self) -> List[Dict]:
        """找出依赖图里的有向环，每个环报一条 `type: "cycle"` 的 issue
        
        DFS 染色（白 / 灰 / 黑）：撞到**灰**节点即是一条回边，那一段栈就是环。
        同一个环只报一次（按环内节点集合去重）。
        """
        graph: Dict[str, List[Dependency]] = {}
        for dep in self._dependencies:
            graph.setdefault(dep.source_dataset, []).append(dep)
        
        WHITE, GRAY, BLACK = 0, 1, 2
        color: Dict[str, int] = {}
        issues: List[Dict] = []
        reported = set()
        
        # 显式栈的迭代 DFS：调用栈深度不再与依赖链长度成正比，
        # 1500 节点合法无环链不会撞 Python 递归上限（t736）。
        # frames 中每帧记 (节点, 下一条待访问边的下标)，path 保持当前 DFS 路径。
        for start in list(graph):
            if color.get(start, WHITE) != WHITE:
                continue
            color[start] = GRAY
            path = [start]
            frames = [(start, 0)]
            while frames:
                node, pos = frames[-1]
                edges = graph.get(node, [])
                if pos >= len(edges):
                    frames.pop()
                    path.pop()
                    color[node] = BLACK
                    continue
                frames[-1] = (node, pos + 1)
                dep = edges[pos]
                nxt = dep.target_dataset
                state = color.get(nxt, WHITE)
                if state == WHITE:
                    color[nxt] = GRAY
                    path.append(nxt)
                    frames.append((nxt, 0))
                elif state == GRAY:
                    cycle = path[path.index(nxt):] + [nxt]
                    key = tuple(sorted(cycle))
                    if key in reported:
                        continue
                    reported.add(key)
                    issues.append({
                        "type": "cycle",
                        "dependency": dep.to_dict(),
                        "message": "依赖成环: " + " → ".join(cycle)
                    })
        return issues

    def _refresh_datasets(self) -> None:
        """读侧把内存快照刷成磁盘最新账（T204）

        `__init__` 与三处写点之外没有人重读：一只长生命周期实例在别人（另一只
        实例 / 模块级函数）登记或注销之后仍报旧账。刷新只读（`_load_datasets`
        不写盘），与 A307 / L249 的只读面判据不冲突。
        """
        with path_lock(self._registry_path):
            self._datasets = self._load_datasets()

    def _refresh_dependencies(self) -> None:
        """同上，刷依赖边（`validate_dependencies` 的环检测也读这一份）"""
        with path_lock(self._registry_path):
            self._dependencies = self._load_dependencies()


def register_dataset(name: str, path: str, item_count: int,
                    description: str = "", tags: List[str] = None,
                    registry_path: str = ".dependency_registry") -> DatasetInfo:
    """注册数据集
    
    Args:
        name: 数据集名称
        path: 数据集路径
        item_count: 数据数量
        description: 描述
        tags: 标签
        registry_path: 注册表路径
    
    Returns:
        数据集信息
    """
    manager = DependencyManager(registry_path)
    return manager.register_dataset(name, path, item_count, description, tags)


def add_dependency(source_dataset: str, target_dataset: str,
                  dependency_type: str, description: str = "",
                  registry_path: str = ".dependency_registry") -> Dependency:
    """添加依赖关系
    
    Args:
        source_dataset: 源数据集
        target_dataset: 目标数据集
        dependency_type: 依赖类型
        description: 描述
        registry_path: 注册表路径
    
    Returns:
        依赖关系
    """
    manager = DependencyManager(registry_path)
    return manager.add_dependency(source_dataset, target_dataset, dependency_type, description)


def get_dependency_graph(registry_path: str = ".dependency_registry") -> Dict:
    """获取依赖图
    
    Args:
        registry_path: 注册表路径
    
    Returns:
        依赖图
    """
    manager = DependencyManager(registry_path)
    return manager.get_dependency_graph()
