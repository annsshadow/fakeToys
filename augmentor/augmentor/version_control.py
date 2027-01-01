# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据集版本控制模块

提供数据集的版本控制功能。

分工边界（与 `augmentor.versioning`）
    本模块独立于 `AugmentorPipeline`，用模块级函数
    （`create_version` / `load_version` / `list_versions`）管理版本目录。
    CLI 的 `version` 命令走这里（3.0 起是唯一后端；原先并存的
    `pipeline.version_manager` 已被合并掉）。
    在 pipeline 流程内管版本（含自动快照），用 `versioning.VersionManager`。

    为承接被合并掉的 `version --action history`，本模块自带一份**操作日志**
    （`<versions_dir>/history.jsonl`，由 `get_history` 读取）。它记录的是
    「做过什么操作」（create / rollback / delete），与 `list_versions` 记录的
    「现在有哪些版本」是两件事。
"""

import copy
import json
import hashlib
import logging
import os
from typing import List, Dict, Optional, Any
from pathlib import Path
from dataclasses import dataclass, field
from datetime import datetime

from .atomic_write import atomic_write_json, path_lock
from .validation import require_count, require_within_dir

logger = logging.getLogger(__name__)


@dataclass
class DatasetVersion:
    """数据集版本"""
    version_id: str
    version_number: str
    timestamp: str
    description: str
    item_count: int
    checksum: str
    tags: List[str] = field(default_factory=list)
    metadata: Dict[str, Any] = field(default_factory=dict)
    
    def to_dict(self) -> Dict:
        """转换为字典"""
        return {
            "version_id": self.version_id,
            "version_number": self.version_number,
            "timestamp": self.timestamp,
            "description": self.description,
            "item_count": self.item_count,
            "checksum": self.checksum,
            "tags": self.tags,
            "metadata": self.metadata
        }


class DatasetVersionManager:
    """数据集版本管理器
    
    提供数据集的版本控制功能。
    """
    
    def __init__(self, versions_dir: str = ".versions", history_limit: int = 1000):
        """初始化版本管理器
        
        Args:
            versions_dir: 版本目录
            history_limit: **保留条数**——`history.jsonl` 只追加不封顶 ⇒ 行数线性放大
                磁盘、内存与耗时（`get_history` 全量读进内存），而 `limit` 只省返回
                体积、不省读取（A399）。这一格是**保留条数**语义，与备份族的
                `max_backups`、版本族的 `max_versions` 同款口径：超出时删最旧的。
        """
        # 判参排在 mkdir **之前**：坏参数不许在磁盘上留下任何东西（L44 立的口径）
        require_count("history_limit", history_limit, minimum=1)
        self._versions_dir = Path(versions_dir)
        self._versions_dir.mkdir(parents=True, exist_ok=True)
        self._history_limit = history_limit
        self._index_file = self._versions_dir / "index.json"
        self._history_file = self._versions_dir / "history.jsonl"
        with path_lock(self._index_file):
            self._index = self._load_index()
        # T224：版本比较缓存。它的失效面挂在 `_reload_index` 上（账本一变就清），
        # 这里先建好，免得「有没有这个属性」既是懒建的判据又是缓存命中的判据。
        self._compare_cache: Dict[str, Dict] = {}
    
    def _record(self, action: str, **details):
        """追加一条操作日志
        
        只追加、不重写（JSONL）。日志写失败不能影响版本操作本身——
        版本已经建好了，因为记不上日志而报错是本末倒置。
        
        **A399：追加之后按保留条数封顶**（删最旧的）——这一份账此前只追加不封顶，
        行数线性放大磁盘与读取耗时。封顶在**同一把锁**里做（与 `create_version` 同一把），
        否则并发下两支都以为「自己那条是最旧的」而把彼此的账删掉。
        
        Args:
            action: 操作名（create / rollback / delete …）
            **details: 附加字段
        """
        entry = {"timestamp": datetime.now().isoformat(), "action": action}
        entry.update(details)
        try:
            with path_lock(self._history_file):
                with open(self._history_file, 'a', encoding='utf-8') as f:
                    f.write(json.dumps(entry, ensure_ascii=False) + "\n")
                self._prune_history()
        except OSError:
            logger.warning("操作日志写入失败: %s", self._history_file, exc_info=True)
    
    def _prune_history(self) -> int:
        """按保留条数删掉最旧的历史行，返回删除行数
        
        **整份重写**（不是就地截断）：JSONL 的「最旧」在文件**开头**，
        要删开头几行就得把后面的搬过去。行数封顶下文件本身不大（每行一条
        记录），整份重写的代价与它的规模同阶，可接受。
        
        Returns:
            删除的行数（0 表示没超上限）
        """
        if not self._history_file.exists():
            return 0
        with open(self._history_file, 'r', encoding='utf-8') as f:
            lines = [line for line in f if line.strip()]
        if len(lines) <= self._history_limit:
            return 0
        kept = lines[-self._history_limit:]
        tmp_path = self._history_file.with_suffix('.jsonl.tmp')
        with open(tmp_path, 'w', encoding='utf-8') as f:
            f.writelines(kept)
        os.replace(tmp_path, self._history_file)
        deleted = len(lines) - len(kept)
        logger.info("版本历史封顶: 删除 %d 条，保留最新 %d 条", deleted, self._history_limit)
        return deleted

    def get_history(self, limit: Optional[int] = None) -> List[Dict]:
        """获取版本操作历史（按时间倒序）
        
        **A399**：`limit` 为 None 时返回的是「保留集里的全部」——封顶之后这份
        账的规模有界（≤ `history_limit` 行），所以「`limit` 只省返回体积、
        不省读取」那一族的代价也被写侧的封顶钉住。
        
        Args:
            limit: 最多返回的条数（从最新开始）。`None` 是「全部」、`0` 是「一条都不要」，负数与非整数由 `require_count` 判掉（L283：与孪生方法 `versioning.DatasetVersionManager.get_history` 同口径，改前这一格走 `if limit else` 把两者都读反）
        
        Returns:
            历史记录列表
        """
        require_count("limit", limit)
        if not self._history_file.exists():
            return []

        # 读全份再切片：**封顶之后这份账的规模是有界的**（≤ `history_limit` 行），
        # 所以「`limit` 只省返回体积、不省读取」那一族的代价也被封顶钉住了
        # （A399：写侧封顶是主项，读侧这一格随之有界）。
        entries = []
        with open(self._history_file, 'r', encoding='utf-8') as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    entries.append(json.loads(line))
                except json.JSONDecodeError:
                    logger.warning("跳过无法解析的历史记录行")
        
        entries.reverse()
        return entries[:limit] if limit is not None else entries
    
    def _load_index(self) -> Dict:
        """加载索引文件

        读与「索引不在场时补一份默认账」都罩在同一把按路径的锁里（L273）：本方法被
        `__init__` 与三处写点调用，其中两处已经在锁内——`path_lock` 因此必须是可重入锁，
        否则这里会当场自锁死。补默认账那一步是写，写在读之外就等于丢更新的另一形。
        """
        with path_lock(self._index_file):
            if self._index_file.exists():
                with open(self._index_file, 'r', encoding='utf-8') as f:
                    return json.load(f)
            # 创建默认索引（L161 收原子写：本方法无 except 且在 __init__ 必调，
            # 旧写法的半份索引窗口会让第二个实例构造当场崩）
            default_index = {"versions": [], "current_version": None}
            atomic_write_json(self._index_file, default_index)
            return default_index
    
    def _save_index(self):
        """保存索引文件（L161 收原子写——读侧 _load_index 无 except，
        坏索引 = 构造崩，错误答案档；版本快照 data/version 两边不收：读侧
        get_version_data 响亮抛异常，按 l99 判据属可恢复代价）"""
        atomic_write_json(self._index_file, self._index)

    def _reload_index(self) -> None:
        """读侧把内存账刷成磁盘最新索引（T190）

        写侧（create_version / set_current_version / delete_version）都在 path_lock 里
        重读再改，但它们更新的是**自己那一只实例**的 self._index。一只长 lived 的
        管理器在别人（另一只实例 / 模块级函数）建、删、切版本之后，读侧若还拿构造
        那一刻的快照，就会报幽灵版本、看不到新版本、交出过期的 current 指针。
        与 backup.py 的 `_reload_index` 同一族：读侧在锁内重读磁盘最新账。

        T224：索引一变，`compare_versions` 的缓存同时作废。版本 id 会被复用
        （删掉最后一版再建，编号从剩下的最后一版加一），旧缓存会把「新一版
        的数据」按旧一版回答；另一只实例删掉版本之后，本实例也会从缓存交出
        结论，而不是像未命中时那样抛 FileNotFoundError。
        """
        with path_lock(self._index_file):
            latest = self._load_index()
            if latest != self._index:
                self._compare_cache.clear()
            self._index = latest

    def _calculate_checksum(self, file_path: str) -> str:
        """计算文件校验和
        
        Args:
            file_path: 文件路径
        
        Returns:
            校验和
        """
        sha256_hash = hashlib.sha256()
        with open(file_path, "rb") as f:
            for byte_block in iter(lambda: f.read(4096), b""):
                sha256_hash.update(byte_block)
        return sha256_hash.hexdigest()
    
    def create_version(self, items: List[Dict], description: str = "",
                      tags: List[str] = None, metadata: Dict[str, Any] = None) -> DatasetVersion:
        """创建新版本
        
        Args:
            items: 数据列表
            description: 版本描述
            tags: 标签列表
            metadata: 元数据
        
        Returns:
            版本信息
        """
        # L273：版本号按「索引里已有几版」算出来，而每次调用都新建一个 manager ⇒ 并发的
        # 20 次创建各自读到同一份旧索引、各自算出同一个 `v1`、各自往同一个目录里写快照
        # （实测 20 次创建只剩 1 个版本目录与 1 行索引，19 次凭空消失）。申领 + 落盘 + 记账
        # 必须在同一把锁内，且锁内要**重读**索引，不能拿着构造时那份旧账往外写。
        with path_lock(self._index_file):
            self._index = self._load_index()
            # 生成版本号
            version_number = self._generate_version_number()
            version_id = f"v{version_number}"
        
            # 创建版本目录
            version_dir = require_within_dir("版本 ID", version_id, self._versions_dir)
            version_dir.mkdir(exist_ok=True)
        
            # 保存数据
            data_file = version_dir / "data.json"
            with open(data_file, 'w', encoding='utf-8') as f:
                json.dump(items, f, ensure_ascii=False, indent=2)
        
            # 计算校验和
            checksum = self._calculate_checksum(str(data_file))
        
            # 创建版本信息
            version = DatasetVersion(
                version_id=version_id,
                version_number=version_number,
                timestamp=datetime.now().isoformat(),
                description=description,
                item_count=len(items),
                checksum=checksum,
                tags=tags or [],
                metadata=metadata or {}
            )
        
            # 保存版本信息
            version_file = version_dir / "version.json"
            with open(version_file, 'w', encoding='utf-8') as f:
                json.dump(version.to_dict(), f, ensure_ascii=False, indent=2)
        
            # 更新索引
            self._index["versions"].append(version.to_dict())
            self._index["current_version"] = version_id
            self._save_index()
            # T224：本实例的比较缓存也要作废（同实例的建/删不经过 _reload_index
            # 的差异判据，见那里的说明）。
            self._compare_cache.clear()

        self._record("create", version_id=version_id,
                     version_number=version_number, item_count=len(items))

        logger.info(f"版本创建成功: {version_id}")
        return version
    
    def _generate_version_number(self) -> str:
        """生成版本号
        
        Returns:
            版本号
        """
        if not self._index["versions"]:
            return "1.0.0"
        
        # 获取最新版本号
        latest = self._index["versions"][-1]["version_number"]
        parts = latest.split(".")
        
        # 递增版本号
        major, minor, patch = int(parts[0]), int(parts[1]), int(parts[2])
        patch += 1
        
        # 处理进位
        if patch >= 10:
            patch = 0
            minor += 1
        if minor >= 10:
            minor = 0
            major += 1
        
        return f"{major}.{minor}.{patch}"
    
    def get_version(self, version_id: str) -> Optional[DatasetVersion]:
        """获取版本信息
        
        Args:
            version_id: 版本ID
        
        Returns:
            版本信息
        """
        self._reload_index()  # T190:读侧重读磁盘最新索引
        for version_data in self._index["versions"]:
            if version_data["version_id"] == version_id:
                return DatasetVersion(**version_data)
        return None
    
    def load_version(self, version_id: str) -> List[Dict]:
        """加载版本数据
        
        Args:
            version_id: 版本ID
        
        Returns:
            数据列表
        """
        version_dir = require_within_dir("版本 ID", version_id, self._versions_dir)
        data_file = version_dir / "data.json"
        
        if not data_file.exists():
            raise FileNotFoundError(f"版本数据不存在: {version_id}")
        
        with open(data_file, 'r', encoding='utf-8') as f:
            return json.load(f)
    
    def list_versions(self) -> List[Dict]:
        """列出所有版本
        
        Returns:
            版本列表
        """
        self._reload_index()  # T190:读侧重读磁盘最新索引
        return self._index["versions"]
    
    def get_current_version(self) -> Optional[str]:
        """获取当前版本
        
        Returns:
            当前版本ID
        """
        self._reload_index()  # T190:读侧重读磁盘最新索引
        return self._index.get("current_version")
    
    def set_current_version(self, version_id: str) -> bool:
        """设置当前版本
        
        Args:
            version_id: 版本ID
        
        Returns:
            是否成功
        """
        # L273：与 `create_version` 同一把锁 —— 「读到那一版」与「把它写成当前版」之间不许
        # 被别的写者插进来，否则会把别人刚建的版本设为当前，而自己在盘上看不见它。
        with path_lock(self._index_file):
            self._index = self._load_index()
            for version_data in self._index["versions"]:
                if version_data["version_id"] == version_id:
                    self._index["current_version"] = version_id
                    self._save_index()
                    self._record("set_current", version_id=version_id)
                    return True
            return False
    
    def delete_version(self, version_id: str) -> bool:
        """删除版本
        
        Args:
            version_id: 版本ID
        
        Returns:
            是否成功删除
        """
        # L273：删档与重排索引也在这把锁里，而且对着**锁内重读**的那份账找版本 —— 否则会拿
        # 构造时那份旧账整份写回，把并发创建好的版本行凭空复活成一个没有条目的目录。
        with path_lock(self._index_file):
            self._index = self._load_index()
            # 查找版本
            version_index = None
            for i, version_data in enumerate(self._index["versions"]):
                if version_data["version_id"] == version_id:
                    version_index = i
                    break
        
            if version_index is None:
                return False
        
            # 删除版本目录
            version_dir = require_within_dir("版本 ID", version_id, self._versions_dir)
            if version_dir.exists():
                import shutil
                shutil.rmtree(version_dir)
        
            # 更新索引
            self._index["versions"].pop(version_index)
        
            # 更新当前版本
            if self._index["current_version"] == version_id:
                if self._index["versions"]:
                    self._index["current_version"] = self._index["versions"][-1]["version_id"]
                else:
                    self._index["current_version"] = None
        
            self._save_index()

            self._record("delete", version_id=version_id)
            self._compare_cache.clear()  # T224：同上

            logger.info(f"版本删除成功: {version_id}")
            return True
    
    def compare_versions(self, version_id_a: str, version_id_b: str) -> Dict:
        """比较两个版本
        
        Args:
            version_id_a: 版本A ID
            version_id_b: 版本B ID
        
        Returns:
            比较结果
        """
        # T224：先对齐磁盘账，缓存才不会跨「版本被删/重建」那一步继续命中。
        self._reload_index()
        # 版本比较优化：缓存比较结果（避免重复比较相同版本对）
        compare_key = f"{version_id_a}:{version_id_b}"
        if compare_key in self._compare_cache:
            logger.debug(f"版本比较缓存命中: {compare_key}")
            cached = self._compare_cache[compare_key]
            return copy.deepcopy(cached) if isinstance(cached, dict) else cached
        
        items_a = self.load_version(version_id_a)
        items_b = self.load_version(version_id_b)
        
        # 获取唯一标识
        keys_a = set(item.get("instruction", "") for item in items_a)
        keys_b = set(item.get("instruction", "") for item in items_b)
        
        result = {
            "version_a": version_id_a,
            "version_b": version_id_b,
            "size_a": len(items_a),
            "size_b": len(items_b),
            "only_in_a": list(keys_a - keys_b),
            "only_in_b": list(keys_b - keys_a),
            "in_both": list(keys_a & keys_b),
            "stats": {
                "only_in_a_count": len(keys_a - keys_b),
                "only_in_b_count": len(keys_b - keys_a),
                "in_both_count": len(keys_a & keys_b)
            }
        }
        
        # 保存比较结果到缓存（深拷贝隔离：调用方修改返回值不得污染缓存）
        self._compare_cache[compare_key] = copy.deepcopy(result)
        
        return result


def create_version(items: List[Dict], versions_dir: str = ".versions",
                  description: str = "", tags: List[str] = None) -> DatasetVersion:
    """创建版本
    
    Args:
        items: 数据列表
        versions_dir: 版本目录
        description: 版本描述
        tags: 标签列表
    
    Returns:
        版本信息
    """
    manager = DatasetVersionManager(versions_dir)
    return manager.create_version(items, description, tags)


def load_version(version_id: str, versions_dir: str = ".versions") -> List[Dict]:
    """加载版本
    
    Args:
        version_id: 版本ID
        versions_dir: 版本目录
    
    Returns:
        数据列表
    """
    manager = DatasetVersionManager(versions_dir)
    return manager.load_version(version_id)


def list_versions(versions_dir: str = ".versions") -> List[Dict]:
    """列出版本
    
    Args:
        versions_dir: 版本目录
    
    Returns:
        版本列表
    """
    manager = DatasetVersionManager(versions_dir)
    return manager.list_versions()
