# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据集操作工具模块

提供数据集的合并、采样、分割等常用操作。
"""

import json
import random
import logging
from typing import Any, List, Dict, Optional, Tuple, Union
from pathlib import Path

from .atomic_write import atomic_write_json
from dataclasses import dataclass
import hashlib
from .exceptions import DataValidationError
from .validation import require_count, require_item_text, require_ratio, require_ratio_list, require_within_dir
from .allocation import largest_remainder
from .data_splitter import DataSplitter, stratify_key_of

logger = logging.getLogger(__name__)


@dataclass
class MergeConfig:
    """合并配置"""
    deduplicate: bool = True  # 合并时是否去重
    dedup_threshold: float = 0.9  # 去重阈值（< 0.9 启用宽松键：大小写折叠 + 空白归一并删近似重复，L150）
    preserve_order: bool = True  # 保持原始顺序
    max_items: Optional[int] = None  # 最大保留条数


@dataclass
class SampleConfig:
    """采样配置"""
    method: str = "random"  # random, stratified, systematic
    size: Optional[int] = None  # 采样数量
    ratio: Optional[float] = None  # 采样比例
    seed: Optional[int] = None  # 随机种子
    stratify_key: str = "instruction"  # 分层采样的字段


@dataclass
class SplitConfig:
    """分割配置"""
    ratios: Tuple[float, float, float] = (0.8, 0.1, 0.1)  # 训练/验证/测试比例
    shuffle: bool = True  # 是否打乱
    seed: Optional[int] = None  # 随机种子
    stratify: bool = False  # 是否分层分割
    stratify_key: str = "instruction"  # 分层字段


def _position_table(items: List[Dict]) -> Dict[int, Any]:
    """一次走查建「对象 → 它在语料里的位置」表

    只出现一次的引用把位置存成整数，被引用多次的对象把位置升序存进列表 —— 后者要靠
    `_in_original_order` 按「第 k 次出现取第 k 个位置」还原，见那里的实测反例。

    Args:
        items: 语料（划分只搬运引用，期间全程存活）

    Returns:
        `id(item) -> 下标 或 升序下标列表`
    """
    positions: Dict[int, Any] = {}
    for index, item in enumerate(items):
        pid = id(item)
        got = positions.get(pid)
        if got is None:
            positions[pid] = index
        elif isinstance(got, list):
            got.append(index)
        else:
            positions[pid] = [got, index]
    return positions


def _in_original_order(positions: Dict[int, Any],
                       assigned: List[Dict]) -> List[Dict]:
    """把 `assigned` 按它在语料里的相对顺序重排（成员与条数都不变）

    代价口径（A58）：整份语料只被 `_position_table` 走查一次，本函数只在段内排序，
    不再「每段各整份走查一遍」（HEAD 是三段三次全量走查）。数 `id()` 而不是比值：
    值相等但不是同一对象的条目本可互换，而同一对象被引用多次时必须各归其位 —— 第 k
    次出现的引用要取该对象的第 k 个位置（实测反例：语料 `A@{0,5} + B@{1}`、段
    `[A, A, B]` 必须交出 `[A, B, A]`，拿首次位置当键交出 `[A, A, B]`，差分 120/120
    全部分歧）。

    刻意只留这把键，不加「语料无重复引用 ⇒ 用无状态键」的快路：快路实测能把本阶段从
    ×0.854 再压到 ×0.561（真实 6,902 条三段合计 2.739 → 1.801 ms，min 与中位同向），
    但开工前立的采纳门槛是「比单路径快 ≥2 倍」，实测只有 1.52 倍 ⇒ 按门槛退回单路径，
    差价留在 A61，不靠「都写到这儿了」把分支留下。

    Args:
        positions: `_position_table(items)` 的返回值
        assigned: 某一段的成员（按划分结果的次序）

    前提：语料必须活到重排结束（`_stratified` 里 `items` 是入参，天然满足）。表里存的
    是 `id()`，对象一旦被回收，它的地址可能被别的对象复用而**假命中**这张表 —— 那时
    既不报错也不排序到位。旧写法拿着 `items` 走查，顺带把这条前提钉住了，改成表以后
    前提就只在调用方手里。

    Returns:
        同一些成员，按它们在语料里的位置升序

    Raises:
        KeyError: `assigned` 里有语料之外的对象 —— 旧写法会把它整条静默丢掉，
            段少一条却无人报错，正是 A47 那一族的形状
        IndexError / TypeError: 段里同一对象的副本数超过语料（划分不可能产生，
            真产生了就是上游坏了；抛哪个取决于该对象在语料里的副本形状）
    """
    taken: Dict[int, int] = {}

    def key(item: Dict) -> int:
        pid = id(item)
        nth = taken.get(pid, 0)
        taken[pid] = nth + 1
        slot = positions[pid]
        return slot[nth] if isinstance(slot, list) else slot

    return sorted(assigned, key=key)


class DatasetOperations:
    """数据集操作工具类"""
    
    def __init__(self):
        """初始化操作工具"""
        self._last_stratify_group_count = 0  # L336/A296：分层组数回执
    
    # ==================== 合并操作 ====================
    
    def _merge_and_count(self,
                         datasets: List[List[Dict]],
                         config: Optional[MergeConfig] = None) -> Tuple[List[Dict], int]:
        """合并 + 顺带回报「去重删了几条」（L196 起 merge 与 merge_files 的唯一实现）

        `merge()` 与 `merge_files()` 必须共用这一份合并口径：后者以前为拿一个
        `removed_duplicates` 计数，把整份数据**又去重了一遍**（实测占 merge_files
        端到端 20%+）。多传一个返回值比抄第二份合并逻辑便宜。

        Args:
            datasets: 数据集列表
            config: 合并配置

        Returns:
            `(合并后的数据集, 去重删除条数)`；`config.deduplicate` 为假时第二部分是 0
        """
        config = config or MergeConfig()
        # max_items 只接受非负整数或 None：负数落进 merged[:max_items] 会变成
        # 「从尾部丢掉若干条」的负切片，必须在合并之前就判掉（L440）。
        require_count("max_items", config.max_items)

        # 合并数据（保序与否只差在末尾那次洗牌）
        merged = []
        for dataset in datasets:
            merged.extend(dataset)
        if not config.preserve_order:
            random.Random().shuffle(merged)

        # 去重
        removed = 0
        if config.deduplicate:
            deduped = self._deduplicate(merged, config.dedup_threshold)
            removed = len(merged) - len(deduped)
            merged = deduped

        # 限制最大条数（`is not None` 而非 falsy：max_items=0 语义是「一条不留」，
        # 写成 `if config.max_items` 会把 0 读成「不限」而返回全量）
        if config.max_items is not None and len(merged) > config.max_items:
            merged = merged[:config.max_items]

        logger.info(f"合并完成: {len(datasets)} 个数据集, 共 {len(merged)} 条数据")
        return merged, removed

    def merge(self,
             datasets: List[List[Dict]],
             config: Optional[MergeConfig] = None) -> List[Dict]:
        """合并多个数据集
        
        Args:
            datasets: 数据集列表
            config: 合并配置
        
        Returns:
            合并后的数据集
        """
        merged, _ = self._merge_and_count(datasets, config)
        return merged
    
    def merge_files(self,
                   file_paths: List[str],
                   output_path: str,
                   config: Optional[MergeConfig] = None) -> Dict:
        """合并多个数据集文件
        
        Args:
            file_paths: 文件路径列表
            output_path: 输出文件路径
            config: 合并配置
        
        Returns:
            合并结果统计
        """
        datasets = []
        for file_path in file_paths:
            with open(file_path, 'r', encoding='utf-8') as f:
                data = json.load(f)
                datasets.append(data)
                logger.info(f"加载 {file_path}: {len(data)} 条数据")
        
        # L196：走与 merge() 同一份口径（_merge_and_count），一次去重同时喂产物与
        # 报表；旧实现在这里把整份数据又去重了一遍只为拿一个计数。
        merged, dedup_removed = self._merge_and_count(datasets, config)
        total_input = sum(len(d) for d in datasets)
        # A403：`config=None` 时报表**报真数**，不再报 0。
        # 改前这一格刻意记 0（「没传配置就不统计去重数」，L148/B218 起的旧行为），而
        # 产物侧照旧按 `MergeConfig()` 默认去重 ⇒ 同一件事在报表与产物上是两种读法
        # （实测 5 条进、产物 1 条出，报表说「没去重」）。**改的是回执口径，不是产物**：
        # 产物侧去重是既有行为（`_merge_and_count` 里 `config or MergeConfig()`），
        # 改它属更重的行为变更；回执报真数则与产物、与 HTTP / CLI 两个产品面
        # （两者都显式传 `MergeConfig`）都同口径 ⇒ 只有 SDK 直调 `merge_files(..., None)`
        # 这一条路读数变了，而那条路读到的本来就是「产物真去了多少」。
        removed_duplicates = dedup_removed
        # 去重删除与 max_items 截断分开报（旧实现混成一个数，L148，B218）。截断那一格只报
        # 「真截过」的：`MergeConfig()` 的 `max_items` 默认是 None ⇒ 截断根本没发生过
        # （L291，A400 ①）；真截过时残差是「去重 + 截断」的差，去重那一格已是真数 ⇒
        # 减掉它，剩下的才是截断的账。**这一行保持单行**（L291 那支守卫按「赋值号右边
        # 含 `max_items is None`」判牙齿，拆成多行会让那一支读不到判决）。
        truncated_by_max_items = (0 if (config or MergeConfig()).max_items is None else total_input - removed_duplicates - len(merged))
        
        # 保存结果
        output = Path(output_path)
        output.parent.mkdir(parents=True, exist_ok=True)
        atomic_write_json(output, merged)
        
        return {
            "input_files": len(file_paths),
            "output_file": output_path,
            "total_input": total_input,
            "total_output": len(merged),
            "removed_duplicates": removed_duplicates,
            "truncated_by_max_items": truncated_by_max_items
        }
    
    def _deduplicate(self, items: List[Dict], threshold: float = 0.9) -> List[Dict]:
        """基于哈希的去重，threshold 分档近似相似度口径（L150，B220）
        
        改前 threshold 形参从不被读（文档承诺「去重阈值」实为死旋钮，auto_config
        逐条推荐的数值全部空转）：
        - threshold >= 0.9：只删 instruction 完全相同（原默认行为，保守）
        - threshold <  0.9：追加宽松键（大小写折叠 + 空白归一），近似重复一并删
        
        Args:
            items: 数据列表
            threshold: 去重阈值（< 0.9 启用宽松键档）
        
        Returns:
            去重后的数据列表
        """
        loose = threshold < 0.9
        seen_hashes = set()
        seen_loose = set()
        unique_items = []
        
        for item in require_item_text(items, "instruction"):
            # 缺失去重键的异构记录不构成重复证据：跳过按键去重，原样保留
            if "instruction" not in item:
                unique_items.append(item)
                continue
            # 使用instruction字段生成哈希
            text = item.get("instruction", "")
            item_hash = hashlib.md5(text.encode('utf-8')).hexdigest()
            
            if item_hash in seen_hashes:
                continue
            if loose:
                loose_hash = hashlib.md5("".join(text.casefold().split()).encode('utf-8')).hexdigest()
                if loose_hash in seen_loose:
                    continue
                seen_loose.add(loose_hash)
            seen_hashes.add(item_hash)
            unique_items.append(item)
        
        return unique_items
    
    # ==================== 采样操作 ====================
    
    def sample(self,
              items: List[Dict],
              config: Optional[SampleConfig] = None) -> List[Dict]:
        """对数据集进行采样
        
        Args:
            items: 数据列表
            config: 采样配置
        
        Returns:
            采样后的数据列表
        """
        config = config or SampleConfig()
        # 方法枚举与分层字段的合法性独立于实际抽取条数：即使 size=0 或 ratio 小到
        # 折算成 0，错误配置也必须照常报错，不能靠提前返回写出空结果（t613）。
        if config.method not in ("random", "systematic", "stratified"):
            raise DataValidationError(f"不支持的采样方法: {config.method}")
        if not config.stratify_key and config.method in ("stratified",):
            raise DataValidationError("分层采样需要非空的 stratify_key")
        # 每次采样只描述本次分组：复用同一实例时不能沿用上一轮分层采样的组数（t606）
        self._last_stratify_group_count = 0
        
        # 先判参，再区分「没给 size」与「给的是 0」：`if config.size:` 把 0 读成前者，
        # 于是「采 0 条」交付整份数据集（真实 6902 条实测 size=0 → 6902 条）。
        require_count("size", config.size)
        if config.size is not None:
            sample_size = min(config.size, len(items))
        # `is not None` 而非 falsy：ratio=0 语义是「采 0 条」，写成 `if config.ratio`
        # 会把 0 读成「未设置」而采全量（L149，B219；下游 0 条由下面的短路守卫接住）
        # 界取 `require_ratio` 默认的 0-1：`ratio=2.0` 算出 2×全量，random 那支
        # 当场抛裸 `ValueError: Sample larger than population`（实测 20 条 ⇒ API 500），
        # 而「采两倍」本来就不是一个比例。
        elif config.ratio is not None:
            sample_size = int(len(items) * require_ratio("ratio", config.ratio))
        else:
            sample_size = len(items)

        # 三条路径都可能算出 0：size=0，或 ratio 小到 int() 归零。0 就是「一条都不要」，
        # 必须在 method 分发之前短路 —— systematic 那支的 `len(items) // sample_size`
        # 在 0 上是 ZeroDivisionError（实测 ratio=0.0001），random / stratified 那两支
        # 各自抛 `Sample larger than population`：同一个 0，三种 method 三种后果。
        if sample_size == 0:
            return []
        
        # 局部 Random：`random.seed()` 会改写进程级 RNG 状态，污染同进程内
        # 其它调用方的随机性（`seed=None` 时等价于取系统熵，行为不变）。
        rng = random.Random(config.seed)
        
        # 根据方法采样
        if config.method == "random":
            sampled = rng.sample(items, sample_size)
        elif config.method == "systematic":
            step = max(1, len(items) // sample_size)
            sampled = items[::step][:sample_size]
        elif config.method == "stratified":
            sampled = self._stratified_sample(
                items, sample_size, config.stratify_key, rng)
        
        logger.info(f"采样完成: {len(items)} -> {len(sampled)} 条数据")
        return sampled
    
    def _stratified_sample(self,
                          items: List[Dict],
                          sample_size: int,
                          key: str,
                          rng: "random.Random") -> List[Dict]:
        """分层采样
        
        Args:
            items: 数据列表
            sample_size: 采样数量
            key: 分层字段
            rng: 调用方给的局部 Random，不得图省事用进程级 `random`
        
        Returns:
            采样后的数据列表
        """
        # 按字段值分组：用类型感知的键区分 0 / False / 空值 / 字面 "empty"，
        # 数组或对象字段在构造分组前就报出字段与行号（t610 / t612）。
        groups = {}
        for index, item in enumerate(items):
            group_key = stratify_key_of(item.get(key), index, key)
            if group_key not in groups:
                groups[group_key] = []
            groups[group_key].append(item)
        
        # 每组的配额一次算清。HEAD 两头都不守恒，中间靠砍：`max(1, int(...))` 先超发
        # （20 组各 1 条、要 5 条 → 先攒 20 条），再 `rng.sample(sampled, 5)` 随机砍
        # （实测三个种子交出三组互不相干的类别，「分层」退化成「随机挑组」）；而
        # 4 组等权要 7 条时逐组 `int(1.75)` 只交回 4 条，少 3 条且无人提示。
        names = list(groups); self._last_stratify_group_count = len(groups)  # L336/A296 回执出声
        group_sizes = [len(groups[name]) for name in names]
        quotas = largest_remainder(sample_size, group_sizes,
                                   caps=group_sizes, minimum_each=1)
        sampled: List[Dict] = []
        for name, quota in zip(names, quotas):
            group_items = groups[name]
            if quota >= len(group_items):
                sampled.extend(group_items)
            else:
                sampled.extend(rng.sample(group_items, quota))

        return sampled
    
    def sample_file(self,
                   input_path: str,
                   output_path: str,
                   config: Optional[SampleConfig] = None) -> Dict:
        """对数据集文件进行采样
        
        Args:
            input_path: 输入文件路径
            output_path: 输出文件路径
            config: 采样配置
        
        Returns:
            采样结果统计
        """
        with open(input_path, 'r', encoding='utf-8') as f:
            items = json.load(f)
        
        sampled = self.sample(items, config)
        
        # 保存结果
        output = Path(output_path)
        output.parent.mkdir(parents=True, exist_ok=True)
        atomic_write_json(output, sampled)
        
        # L336/A296：真实组数随回执出声，调用方能核对「有没有塌组」
        return {
            "input_file": input_path, "output_file": output_path,
            "input_count": len(items), "output_count": len(sampled),
            "stratify_group_count": self._last_stratify_group_count,
        }
    
    # ==================== 分割操作 ====================
    
    def split(self,
             items: List[Dict],
             config: Optional[SplitConfig] = None) -> Tuple[List[Dict], List[Dict], List[Dict]]:
        """分割数据集
        
        Args:
            items: 数据列表
            config: 分割配置；`stratify=True` 时走 `_stratified` 的分层支路，
                默认的 `stratify=False` 走「打乱后按最大余数法切三段」
        
        Returns:
            (训练集, 验证集, 测试集)
        """
        config = config or SplitConfig()
        
        # 验证比例：判据只住 `validation.require_ratio_list` 一处（A324 / L256）。改前那三行手抄
        # `abs(total_ratio - 1.0) > 0.01`——不含端点，于是最自然的「留两位凑 1.0」被误拒（实测
        # 0.4/0.3/0.29 判「当前为 0.99」，A320 已判过的浮点噪声形状），且不判长度与逐项类型。
        require_ratio_list("ratios", config.ratios)
        
        if config.stratify:
            # 分层的算法口径只有 `DataSplitter` 那一份，这里只接线（见 `_stratified`）
            train, val, test = self._stratified(items, config)
        else:
            # L337/A289：成员分配恒由 seed 决定，与分层支同一口径
            data = items.copy()
            random.Random(config.seed).shuffle(data)  # shuffle 只管三段内部顺序

            # 计算各部分大小：余数不得整份偏给 test（实测 n=7 名义 10% 的测试集
            # 实际拿到 28.6%，而 0.1 的验证集在 n ≤ 9 时交出 0 条）
            n = len(data); train_size, val_size, _ = largest_remainder(n, config.ratios)

            # 分割：shuffle=False 时三段各自按 items 原始相对顺序回排
            train = data[:train_size]
            val = data[train_size:train_size + val_size]
            test = data[train_size + val_size:]
            if not config.shuffle:
                train, val, test = tuple(_in_original_order(_position_table(items), s) for s in (train, val, test))

        logger.info(f"分割完成: 训练集 {len(train)}, 验证集 {len(val)}, 测试集 {len(test)}")
        return train, val, test

    def _stratified(self,
                   items: List[Dict],
                   config: SplitConfig) -> Tuple[List[Dict], List[Dict], List[Dict]]:
        """分层分割支路：三段的目标与成员分配交给 `DataSplitter`

        「哪几条进哪一段」只有 `DataSplitter._stratified_split` 一份实现（全体算一次
        目标、逐组按「还欠多少条」摊派、组序按大小降序 + 同尺寸随机），本方法不复刻它，
        只把 `SplitConfig` 的三个旋钮接上。分工要写清，三个旋钮各管一件事：

        - `seed` 管**可复现**：分层时组序与组内成员选择都要消耗随机数，`seed=None`
          时同一份输入两次跑出的成员分配不同（只有不分层且 `shuffle=False` 才全确定）。
        - `shuffle` 管**三段内部的顺序**：True 沿用 `DataSplitter` 的打乱结果，False
          把每段成员按 `items` 的原始相对顺序排回去（成员与条数都不变）。
        - `stratify_key` 是分组字段；空值直接报错，不让「开了分层但没字段」静默退化成
          不分层（那正是本方法以前对所有取值都在做的事）。
        """
        if not config.stratify_key:
            raise DataValidationError("分层分割需要非空的 stratify_key")

        result = DataSplitter(*config.ratios, seed=config.seed,
                              stratify_field=config.stratify_key).split(items)
        segments = (result.train, result.val, result.test)
        if not config.shuffle:
            positions = _position_table(items)
            segments = tuple(_in_original_order(positions, seg) for seg in segments)
        return segments
    
    def split_file(self,
                  input_path: str,
                  output_dir: str,
                  config: Optional[SplitConfig] = None,
                  prefixes: Tuple[str, str, str] = ("train", "val", "test")) -> Dict:
        """分割数据集文件
        
        Args:
            input_path: 输入文件路径
            output_dir: 输出目录
            config: 分割配置
            prefixes: 输出文件前缀
        
        Returns:
            分割结果统计
        """
        with open(input_path, 'r', encoding='utf-8') as f:
            items = json.load(f)
        
        train, val, test = self.split(items, config)
        
        # 创建输出目录
        output_path = Path(output_dir)
        output_path.mkdir(parents=True, exist_ok=True)
        
        # 写入前一次性规划并核对三个目标路径：前缀数量不对或不同前缀解析到同一
        # 文件（如 ("train", "train", "test")）必须在任何写入之前拒绝，否则后写
        # 的分片会悄悄覆盖先写好的训练集（t605）。
        if len(prefixes) != 3:
            raise DataValidationError(
                f"split_file 需要恰好 3 个输出前缀，当前 {len(prefixes)} 个"
            )
        targets = [
            require_within_dir("分片前缀", f"{prefix}.json", output_path)
            for prefix in prefixes
        ]
        if len(set(targets)) != 3:
            raise DataValidationError("split_file 的 3 个分片前缀必须指向互不相同的文件")

        # 保存各部分
        results = {}
        for prefix, file_path, data in zip(prefixes, targets, [train, val, test]):
            atomic_write_json(file_path, data)
            results[prefix] = {
                "file": str(file_path),
                "count": len(data)
            }
        
        return {
            "input_file": input_path,
            "output_dir": output_dir,
            "splits": results
        }
    
    # ==================== 其他操作 ====================
    
    def shuffle(self,
               items: List[Dict],
               seed: Optional[int] = None) -> List[Dict]:
        """打乱数据集顺序
        
        Args:
            items: 数据列表
            seed: 随机种子
        
        Returns:
            打乱后的数据列表
        """
        shuffled = items.copy()
        random.Random(seed).shuffle(shuffled)
        return shuffled
    
    def head(self, items: List[Dict], n: int = 10) -> List[Dict]:
        """获取前N条数据
        
        Args:
            items: 数据列表
            n: 数量
        
        Returns:
            前N条数据。`n` 允许 0（=「一条都不要」），负数与非整数抛
            `DataValidationError`；HEAD 里 `n=-1` 会静默交出除末条外的全部
        """
        require_count("n", n)
        return items[:n]
    
    def tail(self, items: List[Dict], n: int = 10) -> List[Dict]:
        """获取后N条数据
        
        Args:
            items: 数据列表
            n: 数量
        
        Returns:
            后N条数据。`n` 允许 0，负数与非整数抛 `DataValidationError`；HEAD 里
            `n=0` 因 `[-0:] == [0:]` 返回**全部**，`n=-1` 返回除第 1 条外的全部
        """
        require_count("n", n)
        return items[-n:] if n else []
    
    def filter_by_length(self,
                        items: List[Dict],
                        min_length: int = 0,
                        max_length: int = float('inf'),
                        key: str = "instruction") -> List[Dict]:
        """按文本长度过滤
        
        Args:
            items: 数据列表
            min_length: 最小长度
            max_length: 最大长度
            key: 过滤字段
        
        Returns:
            过滤后的数据列表
        """
        return [
            item for item in items
            if min_length <= len(item.get(key, "")) <= max_length
        ]
    
    def filter_by_keyword(self,
                         items: List[Dict],
                         keywords: List[str],
                         key: str = "instruction",
                         mode: str = "include") -> List[Dict]:
        """按关键词过滤
        
        Args:
            items: 数据列表
            keywords: 关键词列表
            key: 过滤字段
            mode: include（包含）或 exclude（排除）
        
        Returns:
            过滤后的数据列表
        """
        result = []
        for item in items:
            text = item.get(key, "")
            has_keyword = any(kw in text for kw in keywords)
            
            if mode == "include" and has_keyword:
                result.append(item)
            elif mode == "exclude" and not has_keyword:
                result.append(item)
        
        return result
    
    def get_statistics(self, items: List[Dict]) -> Dict:
        """获取数据集统计信息
        
        Args:
            items: 数据列表
        
        Returns:
            统计信息
        """
        if not items:
            return {"total": 0}
        
        # L196：长度清单与唯一 instruction 集合同源，一趟累积；旧实现为这两个数
        # 把整份 items 遍历两遍。
        lengths = []
        unique = set()
        for item in items:
            instruction = item.get("instruction", "")
            lengths.append(len(instruction))
            unique.add(instruction)
        
        return {
            "total": len(items),
            "avg_length": sum(lengths) / len(lengths),
            "min_length": min(lengths),
            "max_length": max(lengths),
            "unique_instructions": len(unique)
        }


# ==================== 便捷函数 ====================

def merge_datasets(file_paths: List[str], output_path: str, **kwargs) -> Dict:
    """合并数据集文件
    
    Args:
        file_paths: 文件路径列表
        output_path: 输出文件路径
        **kwargs: 传递给MergeConfig的参数
    
    Returns:
        合并结果统计
    """
    ops = DatasetOperations()
    config = MergeConfig(**kwargs)
    return ops.merge_files(file_paths, output_path, config)


def sample_dataset(input_path: str, output_path: str, **kwargs) -> Dict:
    """对数据集文件进行采样
    
    Args:
        input_path: 输入文件路径
        output_path: 输出文件路径
        **kwargs: 传递给SampleConfig的参数
    
    Returns:
        采样结果统计
    """
    ops = DatasetOperations()
    config = SampleConfig(**kwargs)
    return ops.sample_file(input_path, output_path, config)


def split_dataset(input_path: str, output_dir: str, **kwargs) -> Dict:
    """分割数据集文件
    
    Args:
        input_path: 输入文件路径
        output_dir: 输出目录
        **kwargs: 传递给SplitConfig的参数
    
    Returns:
        分割结果统计
    """
    ops = DatasetOperations()
    config = SplitConfig(**kwargs)
    return ops.split_file(input_path, output_dir, config)


def batch_merge(datasets: List[List[Dict]], deduplicate: bool = True) -> List[Dict]:
    ops = DatasetOperations()
    config = MergeConfig(deduplicate=deduplicate)
    return ops.merge(datasets, config)


def shuffle_dataset(items: List[Dict], seed: Optional[int] = None) -> List[Dict]:
    result = list(items)
    random.Random(seed).shuffle(result)
    return result
