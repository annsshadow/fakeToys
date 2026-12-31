# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据版本管理模块

分工边界（与 `augmentor.version_control`）
    本模块的 `VersionManager` 与 `AugmentorPipeline` 绑定（pipeline 会自动建快照），
    CLI 的 `version` 命令走这里。
    脱离 pipeline、用独立目录管理版本，用 `version_control` 的模块级函数。
"""

import json
import os
import shutil
import logging
import hashlib
from typing import List, Dict, Optional
from dataclasses import dataclass, asdict
from pathlib import Path
from datetime import datetime
from .atomic_write import atomic_write_json, atomic_write_text, path_lock
from .exceptions import VersionConflictError, VersionError
from .validation import require_count, require_within_dir

logger = logging.getLogger(__name__)


@dataclass
class VersionInfo:
    """版本信息"""
    version_id: str  # 版本 ID
    label: str  # 版本标签
    description: str  # 版本描述
    created_at: str  # 创建时间
    item_count: int  # 数据条数
    metadata: Dict  # 元数据
    #: 数据内容的 sha256（T366）：数据按内容寻址落在 `<storage>/objects/<sha>.json`，
    #: 同内容的多个版本共享同一份；旧版本没有这一格（None）⇒ 读侧回落到版本目录里的
    #: data.json。它是 manifest 的一部分，也是 dedup 的身份。
    data_sha256: Optional[str] = None
    #: 建版时的 current 版本（血缘父指针）；第一版为 None。
    parent_version: Optional[str] = None


@dataclass
class DiffResult:
    """差异对比结果"""
    version1: str  # 版本 1 ID
    version2: str  # 版本 2 ID
    added_count: int  # 新增数量
    removed_count: int  # 移除数量
    modified_count: int  # 修改数量
    added_items: List[Dict]  # 新增的项
    removed_items: List[Dict]  # 移除的项
    modified_items: List[Dict]  # 修改的项


class VersionManager:
    """数据版本管理器"""

    def __init__(self, storage_dir: str = "data/versions", max_versions: int = 10,
                 history_limit: int = 1000):
        """初始化版本管理器

        Args:
            storage_dir: 版本存储目录
            max_versions: **保留份数**（不是删除份数）—— A409：自动快照这一路每
                跑一次增强就落一份**全量副本**，而这一族此前没有任何一侧封顶，
                于是 N 次增强在盘上留 N 份全量（实测 5 次 × 200 条 ⇒ 5 份完整
                副本）。这一格是**保留份数**语义，与备份族的 `max_backups` 同款
                口径：超出时删最旧的（删旧不拒新，见 `prune_versions`）。
            history_limit: **保留条数**—— A399：`history.jsonl` 只追加不封顶 ⇒
                行数线性放大磁盘与读取耗时（`get_history` 全量读进内存），而
                `limit` 只省返回体积、不省读取。与孪生方法
                `version_control.DatasetVersionManager` 同款口径：超出时删最旧的。
        """
        # 判参排在 mkdir **之前**：坏参数不许在磁盘上留下任何东西（L44 立的口径）
        require_count("max_versions", max_versions, minimum=1)
        require_count("history_limit", history_limit, minimum=1)
        self.storage_dir = Path(storage_dir)
        self.storage_dir.mkdir(parents=True, exist_ok=True)
        self.max_versions = max_versions
        self.history_limit = history_limit

        self._current_symlink = self.storage_dir / "current"
        self._history_path = self.storage_dir / "history.jsonl"
        # T366：内容寻址的对象库。与版本目录同级，`list_versions` 只认带
        # metadata.json 的目录 ⇒ 它不会被误当成一个版本。
        self._objects_dir = self.storage_dir / "objects"
    
    def _log_history(self, action: str, version_id: str, detail: Optional[Dict] = None):
        """追加一条版本操作历史记录
        
        Args:
            action: 操作类型（create / rollback / delete）
            version_id: 版本 ID
            detail: 附加信息
        """
        entry = {
            "action": action,
            "version_id": version_id,
            "timestamp": datetime.now().isoformat(),
            "detail": detail or {}
        }
        
        try:
            with path_lock(self._history_path):
                with open(self._history_path, 'a', encoding='utf-8') as f:
                    f.write(json.dumps(entry, ensure_ascii=False) + "\n")
                self._prune_history()
        except OSError as e:
            logger.warning(f"写入版本历史失败: {e}")
    
    def _prune_history(self) -> int:
        """按保留条数删掉最旧的历史行，返回删除行数（A399）
        
        **整份重写**（不是就地截断）：JSONL 的「最旧」在文件**开头**，要删开头
        几行就得把后面的搬过去。行数封顶下文件本身不大（每行一条记录），
        整份重写的代价与它的规模同阶，可接受。封顶在写侧的同一把锁里做，
        否则并发下两支都以为「自己那条是最旧的」而把彼此的账删掉。
        
        Returns:
            删除的行数（0 表示没超上限）
        """
        if not self._history_path.exists():
            return 0
        with open(self._history_path, 'r', encoding='utf-8') as f:
            lines = [line for line in f if line.strip()]
        if len(lines) <= self.history_limit:
            return 0
        kept = lines[-self.history_limit:]
        tmp_path = self._history_path.with_suffix('.jsonl.tmp')
        with open(tmp_path, 'w', encoding='utf-8') as f:
            f.writelines(kept)
        os.replace(tmp_path, self._history_path)
        deleted = len(lines) - len(kept)
        logger.info("版本历史封顶: 删除 %d 条，保留最新 %d 条", deleted, self.history_limit)
        return deleted
    
    def get_history(self, limit: Optional[int] = None) -> List[Dict]:
        """获取版本操作历史
        
        Args:
            limit: 最多返回的条数（从最新开始）。`None` 表示「全部」，这是它特有的
                一档语义；0 表示「一条都不要」，与 `None` 不是一回事。负数与非整数
                报错，判据见 `augmentor.validation.require_count`
        
        Returns:
            历史记录列表（按时间倒序）
        """
        require_count("limit", limit)

        if not self._history_path.exists():
            return []
        
        # 读全份再切片：**封顶之后这份账的规模是有界的**（≤ `history_limit` 行），
        # 所以「`limit` 只省返回体积、不省读取」那一族的代价也被封顶钉住了
        # （A399：写侧封顶是主项，读侧这一格随之有界）。
        entries = []
        with open(self._history_path, 'r', encoding='utf-8') as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    entries.append(json.loads(line))
                except json.JSONDecodeError:
                    logger.warning("跳过无法解析的历史记录行")
        
        entries.reverse()
        # 以前是 `if limit else entries`：`limit=0` 于是被读成「没传参数」而返回全部
        return entries[:limit] if limit is not None else entries
    
    def _get_version_dir(self, version_id: str) -> Path:
        """获取版本目录路径
        
        Args:
            version_id: 版本 ID
        
        Returns:
            版本目录路径
        """
        return require_within_dir("版本 ID", version_id, self.storage_dir)
    
    def _generate_version_id(self) -> str:
        """生成版本 ID

        **唯一性按构造给，不靠「看存不存在再改」**（L326）：原实现是
        「微秒时间戳 + 存在性去重」，而那个存在性检查是**典型的 check-then-act** ——
        两个线程在同一微秒里申领到同一个基名时，第二个只有在**第一个已经把目录建出来**
        的窗口之后才能看见它（窗口在 `mkdir` 之前）；看不见时两个线程就拿到同一个 id
        ⇒ 后建的那一份**覆盖**先建的那一份 ⇒ 盘上少一份、回执里两个 id 相同。
        那一档的另一个窗口更宽：**目录被封顶清理删掉之后**，同一个基名又变成「可用」，
        而持有它的线程还没建目录 ⇒ 同样撞车。
        实测（CI 的 ubuntu 跑轮，2 vCPU）：**24 支并发建版本 ⇒ 盘上只剩 23 份**
        （`test_with_the_cap_open_no_version_is_lost` 红：「盘上少了 1 份」）；
        封顶那一支看到 22 份在册 ⇒ 按「受保护的一版 + 最新 9 份」删到 **11** 份
        （闸门要 10）⇒ `test_with_the_cap_closed_the_oldest_are_dropped` 红
        （「assert 11 == 10」）。本机（16 核）连跑 20 轮全绿 ⇒ **快机器上撞不上，
        慢机器上撞得上** —— 这正是「判据靠调度」那一族。
        **修法**：把 `mkdir` 本身当申领票（`exist_ok=False` ⇒ 撞上就抛 `FileExistsError`）
        ⇒ 「这枚 id 归我了」是**原子**的，不依赖任何一次 `exists()` 读到的形状；
        跨进程也成立（`path_lock` 只是进程内的线程锁，这一族在多 worker 部署下同样会撞）。
        **id 的形状一格未动**（仍是 `v_<时间戳>`，撞上时补 `_1` / `_2` …）⇒
        别人给的 `v_20261013_120000` 那一族既有形状照旧被接受。

        Returns:
            版本 ID
        """
        timestamp = datetime.now().strftime("%Y%m%d_%H%M%S_%f")
        base = f"v_{timestamp}"
        suffix = 0
        while True:
            version_id = base if suffix == 0 else f"{base}_{suffix}"
            try:
                self._get_version_dir(version_id).mkdir(parents=True, exist_ok=False)
            except FileExistsError:
                suffix += 1
                continue
            return version_id
    
    def create_version(self,
                      items: List[Dict],
                      label: Optional[str] = None,
                      description: str = "",
                      metadata: Optional[Dict] = None) -> VersionInfo:
        """创建新版本
        
        Args:
            items: 数据列表
            label: 版本标签
            description: 版本描述
            metadata: 元数据
        
        Returns:
            VersionInfo 实例
        """
        # L273：版本号申领、快照落盘、current 标记这三步是一体的，必须在一把按存储目录
        # 的锁里做完。少了它，并发 create_version 撞出两类实测后果：`_generate_version_id`
        # 的「先看存不存在、再 mkdir」分处两个时刻，两个线程能领到同一个 ID 而后者覆盖前者
        # 的快照；current 标记那一段更直接 —— 一支线程正写着 current.txt，另一支的
        # `_clear_current_link` 把它 unlink 掉，Windows 当场拒绝访问（24 支并发实测 1 支
        # PermissionError 而整支请求变 500，它已建好的版本目录却留在盘上，谁都不认它）。
        with path_lock(self.storage_dir):
            # A409：建版**之前**的 current 是要保护的那一版（见 `prune_versions`）
            previous_current = self.get_current_version()
            version_id = self._generate_version_id()
            version_dir = self._get_version_dir(version_id)
            # L326：目录**已经由 `_generate_version_id` 原子申领出来了**（那里用
            # `exist_ok=False` 的 mkdir 当票）⇒ 这一句只是幂等确认，不再是「谁先建谁赢」。
            version_dir.mkdir(parents=True, exist_ok=True)
        
            # T366：数据按内容寻址落对象库，同内容的多个版本共享一份文件。
            # 序列化口径与旧 data.json 相同（紧凑、ensure_ascii=False）⇒ sha 就是
            # 「这份数据」的身份。原子写：读侧 load_version 不持锁，不能看见半份对象。
            payload = json.dumps(items, ensure_ascii=False, separators=(',', ':'))
            digest = hashlib.sha256(payload.encode('utf-8')).hexdigest()
            object_path = self._objects_dir / f"{digest}.json"
            if not object_path.exists():
                atomic_write_text(object_path, payload)
        
            # 保存元数据
            version_info = VersionInfo(
                version_id=version_id,
                label=label or version_id,
                description=description,
                created_at=datetime.now().isoformat(),
                item_count=len(items),
                metadata=metadata or {},
                data_sha256=digest,
                parent_version=previous_current,
            )
        
            info_path = version_dir / "metadata.json"
            # manifest 现在是 load_version 的唯一指针（数据不在版本目录里），
            # 半份 metadata 会让版本整个读不出来 ⇒ 收原子写（与原 data.json 同一判据）。
            atomic_write_json(info_path, asdict(version_info))
        
            # 更新 current 符号链接：判存在与清除都住进 _clear_current_link。Windows 上对断链
            # 调 exists() 会抛 WinError 1920 而不是返回 False —— 本机 data/versions/current 曾是
            # WSL 在 drvfs 上留下的 LX 链接，is_symlink() 与 os.readlink() 都认不出来，于是
            # 「那里有没有东西」这个判断自己就能把整个 create_version 炸掉。
            self._clear_current_link()
        
            # 创建新的符号链接（Windows 无管理员特权时建不出来，落到下面的 .txt）。目标只写
            # 版本目录名：链接按自己所在目录解析，写整段相对路径会双重前缀而恒断链。
            try:
                self._current_symlink.symlink_to(version_dir.name)
            except OSError:
                # Windows 无管理员权限时（本机实测 WinError 1314）建不出符号链接，
                # 创建 .txt 文件记录当前版本 —— 读侧 get_current_version 两条都认
                with open(self._current_symlink.with_suffix('.txt'), 'w', encoding='utf-8') as f:
                    f.write(version_id)
        
            logger.info(f"创建版本: {version_id}, 数据条数: {len(items)}")
            self._log_history("create", version_id, {
                "label": version_info.label,
                "item_count": version_info.item_count
            })
            # A409：自动快照这一路每跑一次就落一份**全量副本**，而这一族此前
            # 没有任何一侧封顶 ⇒ N 次增强在盘上留 N 份全量。封顶在这里做
            # （建完新版本之后），而不是在 pipeline 侧另开一条路：谁建版本谁
            # 负责收旧，免得「自动快照封了、手工建的版本无限堆」这一族只治一半。
            # **要保护的是「建这一版之前的 current」**：建版过程已经把 current
            # 改指到新版本了，此刻再读 current 读到的是新版本 ⇒ 用户回滚到
            # 旧版本后跑一次增强，那份被回滚指着的版本会被当成「最旧」删掉，
            # current 就成了孤儿指针（读侧仍报得出那个 id，目录却没了）。
            self.prune_versions(protect=previous_current)
        return version_info

    def prune_versions(self, protect: Optional[str] = None) -> int:
        """按保留份数删掉最旧的版本，返回删除份数

        **保留份数语义**（`max_versions` 是「留几份」而不是「删几份」），
        与备份族的 `max_backups` 同款口径：超出时**删旧不拒新**——刚建的那一
        份永远在保留集里，被删的永远是最旧的。理由：这一族的用户动作是「增强
        结束自动打点」，拒新会让打点静默失败（而调用方拿不到任何信号），
        删旧则是可逆的（用户仍可从 history 知道发生过什么）。

        `protect` 是**要额外保护、不许删的那一版**（`create_version` 传的是建版
        之前的 current）。它自己占掉一个保留名额 ⇒ 保留集恒为 N 份。

        锁与 `create_version` 同一把（`path_lock(self.storage_dir)`）：判当前
        版本与动手删必须在同一趟里，否则并发下会把刚被设成 current 的那一版
        当成「最旧」删掉（L273 / A397 那一族的同款口径）。

        Returns:
            删除的版本份数（0 表示没超上限）
        """
        with path_lock(self.storage_dir):
            versions = self.list_versions()
            if len(versions) <= self.max_versions:
                return 0

            # 首要不变量：**此刻的 current（刚建好的那一版）永不删**，否则
            # current 会成为指向不存在目录的孤儿指针；`max_versions=1` 时更是
            # 只能留这一版，不能把名额让给建版前的旧 current。
            # 旧 current（`protect`）只在还有剩余名额时额外保护：容量 ≥2 时
            # 维持「新 current + 建版前 current + 最新若干份」的既有契约。
            present = {v.version_id for v in versions}
            protected_ids = []
            current = self.get_current_version()
            if current in present:
                protected_ids.append(current)
            if protect is not None and protect != current and protect in present                     and len(protected_ids) < self.max_versions:
                protected_ids.append(protect)
            protected = set(protected_ids)
            # `list_versions` 已按 created_at 倒序 ⇒ 末尾那些是最旧的。
            # 保留集 = 受保护名额 + 最新的其余名额；待删 = 其余。
            candidates = [v for v in versions if v.version_id not in protected]
            keep_others = max(0, self.max_versions - len(protected))
            to_delete = candidates[keep_others:]
            deleted = 0
            for info in to_delete:
                version_dir = self._get_version_dir(info.version_id)
                if not version_dir.exists():
                    continue
                shutil.rmtree(version_dir)
                self._log_history("prune", info.version_id, {
                    "kept": self.max_versions
                })
                deleted += 1

            if deleted:
                logger.info("版本封顶清理: 删除 %d 份，保留最新 %d 份",
                            deleted, self.max_versions)
                # T366：对象是共享的，只删版本目录会留下没人引用的数据文件
                # ⇒ A409 的保留上限就封不住磁盘占用了。
                self._prune_unreferenced_objects()
            return deleted

    def _prune_unreferenced_objects(self) -> int:
        """删掉没有任何 manifest 引用的内容对象，返回删除个数（T366）

        调用方必须持 `path_lock(self.storage_dir)`（`delete_version` 与
        `prune_versions` 都在锁内调用），否则「列引用 → 删对象」之间可能
        被另一支建版插进来。
        """
        if not self._objects_dir.is_dir():
            return 0
        referenced = {
            info.data_sha256 for info in self.list_versions() if info.data_sha256
        }
        deleted = 0
        for path in self._objects_dir.glob("*.json"):
            if path.stem in referenced:
                continue
            path.unlink(missing_ok=True)
            deleted += 1
        return deleted
    
    def load_version(self, version_id: str) -> List[Dict]:
        """加载版本数据
        
        Args:
            version_id: 版本 ID
        
        Returns:
            数据列表
        """
        version_dir = self._get_version_dir(version_id)
        info = self.get_version_info(version_id)
        if info.data_sha256:
            # T366：内容寻址之后数据在对象库里，版本目录只剩 manifest。
            data_path = self._objects_dir / f"{info.data_sha256}.json"
        else:
            # 存量版本（T366 之前）：数据就在版本目录里，原样读回。
            data_path = version_dir / "data.json"
        
        if not data_path.exists():
            raise VersionError(f"版本不存在: {version_id}")
        
        with open(data_path, 'r', encoding='utf-8') as f:
            return json.load(f)
    
    def get_version_info(self, version_id: str) -> VersionInfo:
        """获取版本信息
        
        Args:
            version_id: 版本 ID
        
        Returns:
            VersionInfo 实例
        """
        version_dir = self._get_version_dir(version_id)
        info_path = version_dir / "metadata.json"
        
        if not info_path.exists():
            raise VersionError(f"版本不存在: {version_id}")
        
        with open(info_path, 'r', encoding='utf-8') as f:
            data = json.load(f)
        
        return VersionInfo(**data)
    
    def list_versions(self) -> List[VersionInfo]:
        """列出所有版本
        
        Returns:
            版本信息列表
        """
        versions = []
        
        for version_dir in self.storage_dir.iterdir():
            if version_dir.is_dir() and version_dir.name != "current":
                info_path = version_dir / "metadata.json"
                if info_path.exists():
                    try:
                        info = self.get_version_info(version_dir.name)
                        versions.append(info)
                    except Exception as e:
                        logger.warning(f"加载版本信息失败: {version_dir.name}, {e}")
        
        # 按创建时间排序
        versions.sort(key=lambda x: x.created_at, reverse=True)
        return versions
    
    def get_current_version(self) -> Optional[str]:
        """获取当前版本 ID
        
        Returns:
            当前版本 ID，如果没有则返回 None
        """
        # 尝试读取符号链接
        if self._current_symlink.is_symlink():
            target = self._current_symlink.resolve()
            return target.name
        
        # 尝试读取 .txt 文件
        txt_path = self._current_symlink.with_suffix('.txt')
        if txt_path.exists():
            return txt_path.read_text(encoding='utf-8').strip()
        
        return None
    
    def delete_version(self, version_id: str):
        """删除版本
        
        Args:
            version_id: 版本 ID
        """
        with path_lock(self.storage_dir):  # L290 / A397：判 current 与动手必须同趟
            current = self.get_current_version()
            if current == version_id:
                raise VersionConflictError("不能删除当前版本")
            version_dir = self._get_version_dir(version_id)
            if version_dir.exists():
                shutil.rmtree(version_dir)
                logger.info(f"删除版本: {version_id}")
                self._log_history("delete", version_id)
                self._prune_unreferenced_objects()
    
    def diff(self, version1_id: str, version2_id: str) -> DiffResult:
        """对比两个版本的差异
        
        Args:
            version1_id: 版本 1 ID
            version2_id: 版本 2 ID
        
        Returns:
            DiffResult 实例
        """
        items1 = self.load_version(version1_id)
        items2 = self.load_version(version2_id)

        # 身份键只用 instruction（一条 SFT 记录的自然主键）。若把 output 也算进键，
        # 「改了某条的输出」在 diff 里就会拆成「删掉旧 (instr, out1) + 新增 (instr, out2)」
        # 两条，而 modified 永远空——本方法承诺要能报出「修改数」（见 DiffResult 契约、
        # docs/projects/augmentor/03-API文档.md 的 examples）。同一条 instruction 在单版本里出现多次时保留首条
        # （与原有 dict 折叠语义一致，不在本轮扩大范围）。
        def key_of(item):
            return item.get("instruction", "")

        keys1 = {key_of(item): item for item in items1}
        keys2 = {key_of(item): item for item in items2}

        # 计算差异
        added = []
        removed = []
        modified = []

        # 新增的项：instruction 只出现在 v2
        for key, item in keys2.items():
            if key not in keys1:
                added.append(item)

        # 移除的项：instruction 只出现在 v1
        for key, item in keys1.items():
            if key not in keys2:
                removed.append(item)

        # 修改的项：同一 instruction 两版都有，但整条记录不同（主要是 output 变了）
        for key, item2 in keys2.items():
            item1 = keys1.get(key)
            if item1 is not None and item1 != item2:
                modified.append(item2)

        return DiffResult(
            version1=version1_id,
            version2=version2_id,
            added_count=len(added),
            removed_count=len(removed),
            modified_count=len(modified),
            added_items=added,
            removed_items=removed,
            modified_items=modified
        )
    
    def rollback(self, version_id: str) -> bool:
        """回滚到指定版本
        
        Args:
            version_id: 版本 ID
        
        Returns:
            是否成功
        """
        with path_lock(self.storage_dir):  # L290 / A397：与 create_version 同抢一把
            version_dir = self._get_version_dir(version_id)
            if not version_dir.exists():
                logger.error(f"版本不存在: {version_id}")
                return False
            # 更新 current 符号链接：同 create_version。判存在与清除都住进 _clear_current_link，
            # 因为断链上 exists() 会抛 WinError 1920；目标同样只写版本目录名，写整段相对路径
            # 会得到 data/versions/data/versions/… 这种双重前缀的恒断链。
            self._clear_current_link()
            
            try:
                self._current_symlink.symlink_to(version_dir.name)
            except OSError:
                # 建不出链接（Windows 无管理员特权）时退回 .txt；_clear_current_link 已经把
                # 上一次那份 .txt 一起清掉了，所以读侧不会停在一个更早的版本上
                with open(self._current_symlink.with_suffix('.txt'), 'w', encoding='utf-8') as f:
                    f.write(version_id)
            
            logger.info(f"回滚到版本: {version_id}")
            self._log_history("rollback", version_id)
            return True
    
    def generate_report(self) -> Dict:
        """生成版本管理报告
        
        Returns:
            报告字典
        """
        versions = self.list_versions()
        current = self.get_current_version()
        
        return {
            "total_versions": len(versions),
            "current_version": current,
            "recent_history": self.get_history(limit=10),
            "versions": [
                {
                    "version_id": v.version_id,
                    "label": v.label,
                    "item_count": v.item_count,
                    "created_at": v.created_at
                }
                for v in versions
            ]
        }
    
    def _clear_current_link(self):
        """清掉 current 那一格：符号链接、跨子系统链接、真实目录，以及配套的 .txt
        
        为什么不用 `if exists()` 起头：Windows 上对**断链**调 `Path.exists()` 抛的是
        WinError 1920（ERROR_CANT_ACCESS_FILE）而不是返回 False；而 WSL 在 drvfs 上建出来的
        LX 链接连 `is_symlink()` 都认不出来（`os.readlink` 报 not a symbolic link）⇒ 这一格上
        任何「先看有没有东西」的写法都可能把调用方整个炸掉。所以先 lstat（is_symlink）再
        stat（exists），stat 抛出来就当作「那里有东西」。
        
        清除按「先当文件删、删不掉再当目录删」两步走：unlink 能掉符号链接、LX 链接与 .txt，
        真目录要走 rmtree。两步都失败就放过 —— 这一格是便利索引而不是数据，建不出新的也不该
        让 create_version / rollback 失败（随后的 symlink_to 会拿到 FileExistsError，落回 .txt）。
        """
        for path in (self._current_symlink, self._current_symlink.with_suffix('.txt')):
            try:
                stale = path.is_symlink() or path.exists()
            except OSError:
                stale = True
            if not stale:
                continue
            try:
                path.unlink()
            except OSError:
                shutil.rmtree(path, ignore_errors=True)
