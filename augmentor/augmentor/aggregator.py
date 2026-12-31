# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""智能数据聚合模块

将多个数据集按策略（并集/交集/加权采样/一致性过滤）聚合为单一
训练集，支持字段映射与去重。
"""

import logging
import random
from dataclasses import dataclass, field
from typing import Any, Callable, Dict, List, Optional, Set, Tuple
from .exceptions import DataValidationError
from .validation import require_count
from .allocation import largest_remainder

logger = logging.getLogger(__name__)

# 加权采样的默认目标量。只有这一处定义：`aggregate()` 透传 `None`，
# 由 `aggregate_weighted` 统一兜住，「未提供」与「0 条」由此分得开。
DEFAULT_TARGET_SIZE = 100


@dataclass
class AggregationResult:
    """聚合结果"""
    aggregated: List[Dict[str, Any]]
    source_counts: Dict[str, int] = field(default_factory=dict)
    removed_duplicates: int = 0
    conflicts: List[Dict[str, Any]] = field(default_factory=list)

    @property
    def total_count(self) -> int:
        return len(self.aggregated)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "total_count": self.total_count,
            "source_counts": self.source_counts,
            "removed_duplicates": self.removed_duplicates,
            "conflict_count": len(self.conflicts),
            "conflicts": self.conflicts,
        }


class DataAggregator:
    """数据集聚合器

    策略：
    - union: 取所有数据并集
    - intersection: 仅保留各源都出现的 key
    - weighted: 按 source_weights 加权随机采样
    - consistent: 仅保留对相同 key 答案一致的数据
    """

    def __init__(self,
                 key_fields: Optional[List[str]] = None,
                 value_fields: Optional[List[str]] = None,
                 random_state: Optional[int] = None):
        """初始化聚合器

        Args:
            key_fields: 用于对齐/去重的字段列表（如 instruction）
            value_fields: 用于一致性判断的字段列表（如 output）
            random_state: 随机种子
        """
        # A343 族：显式送空清单（`key_fields=[]`）从前被 `or` 读成没传而套上
        # `["instruction"]`，调用方「不按任何字段对齐」的表态无声变成按 instruction 对齐。
        self.key_fields = list(key_fields) if key_fields is not None else ["instruction"]
        self.value_fields = list(value_fields) if value_fields is not None else ["output"]
        self._random = random.Random(random_state)

    def _key_of(self, item: Dict) -> Tuple[str, ...]:
        """计算数据项的对齐 key（保留字段边界的元组，避免拼接歧义）"""
        return tuple(str(item.get(f, "")) for f in self.key_fields)

    @staticmethod
    def _format_parts(parts: Tuple[str, ...]) -> str:
        """把内部元组键/答案还原成回执里的可读字符串（单字段保持原值）"""
        if len(parts) == 1:
            return parts[0]
        return "||".join(parts)

    def aggregate_union(self,
                       datasets: Dict[str, List[Dict]]) -> AggregationResult:
        """并集聚合：合并所有源，按 key 去重（保留首次出现）

        Args:
            datasets: 源名 -> 数据列表

        Returns:
            聚合结果
        """
        seen: Dict[Tuple[str, ...], str] = {}
        result: List[Dict] = []
        source_counts: Dict[str, int] = {}
        removed = 0

        for source, items in datasets.items():
            source_counts[source] = len(items)
            for item in items:
                key = self._key_of(item)
                if key in seen:
                    removed += 1
                    continue
                seen[key] = source
                result.append(dict(item))

        return AggregationResult(
            aggregated=result,
            source_counts=source_counts,
            removed_duplicates=removed,
        )

    def aggregate_intersection(self,
                               datasets: Dict[str, List[Dict]]) -> AggregationResult:
        """交集聚合：仅保留所有源中都出现的 key

        保留第一条源的数据。

        Args:
            datasets: 源名 -> 数据列表

        Returns:
            聚合结果
        """
        if not datasets:
            return AggregationResult(aggregated=[], source_counts={})

        source_lists = list(datasets.values())

        key_sets = [
            {self._key_of(item) for item in items}
            for items in source_lists
        ]
        common_keys = set.intersection(*key_sets)

        result: List[Dict] = []
        for item in source_lists[0]:
            if self._key_of(item) in common_keys:
                result.append(dict(item))

        source_counts = {name: len(items) for name, items in datasets.items()}
        return AggregationResult(
            aggregated=result,
            source_counts=source_counts,
        )

    def aggregate_weighted(self,
                           datasets: Dict[str, List[Dict]],
                           weights: Optional[Dict[str, float]] = None,
                           target_size: int = DEFAULT_TARGET_SIZE) -> AggregationResult:
        """加权采样聚合：按权重比例从各源抽取数据

        Args:
            datasets: 源名 -> 数据列表
            weights: 源名 -> 权重（缺省各源等权）
            target_size: 目标采样总量，不小于 0 的整数（判据见 `require_count`）。
                `None` 是调用方「未提供」的表示法（API 的 `Optional[int]` 字段就
                会原样传下来），按默认值读——它和 `0`（「一条都不要」）是两种状态。

        Returns:
            聚合结果（按源顺序拼接，内部已按 key 去重）
        """
        target_size = require_count("target_size", target_size)
        if target_size is None:
            target_size = DEFAULT_TARGET_SIZE
        weights = weights or {}

        names = list(datasets)
        source_counts: Dict[str, int] = {}
        seen: Dict[Tuple[str, ...], str] = {}
        result: List[Dict] = []

        # 逐源先随机排列，再按键归并（同源重复只留首条）：配额上限与后续补发都按
        # 「还能交出的不同键」算，不再按原始行数算 —— 原始行数会把同源重复行算成
        # 名额，去重后该源交不满，缺额也不会转给还有候选的来源。
        pools: List[List[Tuple[Tuple[str, ...], Dict]]] = []
        for source in names:
            items = datasets[source]
            source_counts[source] = len(items)
            shuffled = list(items)
            self._random.shuffle(shuffled)
            unique: List[Tuple[Tuple[str, ...], Dict]] = []
            local_seen: Set[Tuple[str, ...]] = set()
            for item in shuffled:
                key = self._key_of(item)
                if key in local_seen:
                    continue
                local_seen.add(key)
                unique.append((key, item))
            pools.append(unique)

        # 逐源保留游标：第一轮按最大余数法分配；某源因跨源重复交不满留下的缺额，
        # 在下一轮按「仍可用的唯一键数」重新分配，直到凑满 target_size 或没有新键。
        # 逐源 `int(target * 占比)` 会把余数整份丢掉：3 源等权要 1 条 → 三源各 0 条，
        # 「采 1 条」交付空数据集。分配交给一处最大余数法，和恰好等于 target_size。
        source_weights = [max(0.0, weights.get(name, 1.0)) for name in names]
        cursors = [0] * len(names)
        remaining_target = target_size
        while remaining_target > 0:
            available: List[int] = []
            for i, pool in enumerate(pools):
                cursor = cursors[i]
                while cursor < len(pool) and pool[cursor][0] in seen:
                    cursor += 1
                cursors[i] = cursor
                available.append(len(pool) - cursor)
            quotas = largest_remainder(remaining_target, source_weights, caps=available)
            taken_total = 0
            for i, quota in enumerate(quotas):
                pool = pools[i]
                cursor = cursors[i]
                taken = 0
                while cursor < len(pool) and taken < quota:
                    key, item = pool[cursor]
                    cursor += 1
                    if key in seen:
                        continue
                    seen[key] = names[i]
                    result.append(dict(item))
                    taken += 1
                cursors[i] = cursor
                taken_total += taken
            if taken_total == 0:
                break
            remaining_target -= taken_total

        return AggregationResult(
            aggregated=result,
            source_counts=source_counts,
        )

    def aggregate_consistent(self,
                             datasets: Dict[str, List[Dict]]) -> AggregationResult:
        """一致性聚合：仅保留各源对相同 key 答案一致的数据

        不一致的 key 会记录到 conflicts，每条带一格 `same_source`（**True** = 同源内部分歧、**False** = 跨来源分歧，A297）。

        Args:
            datasets: 源名 -> 数据列表

        Returns:
            聚合结果（含 conflicts）
        """
        answers: Dict[Tuple[str, ...], List[Tuple[str, Tuple[str, ...]]]] = {}
        order: Dict[Tuple[str, ...], Dict] = {}

        for source, items in datasets.items():
            for item in items:
                key = self._key_of(item)
                value = tuple(
                    str(item.get(f, "")) for f in self.value_fields
                )
                answers.setdefault(key, []).append((source, value))
                if key not in order:
                    order[key] = item

        result: List[Dict] = []
        conflicts: List[Dict] = []
        source_counts = {name: len(items) for name, items in datasets.items()}

        for key, pairs in answers.items():
            values = {value for _, value in pairs}
            if len(values) == 1:
                item = dict(order[key])
                item["_sources"] = [source for source, _ in pairs]
                result.append(item)
            else:
                sources = [source for source, _ in pairs]
                conflicts.append({
                    "key": self._format_parts(key),
                    "values": [self._format_parts(value) for _, value in pairs],
                    "sources": sources,
                    "same_source": len(set(sources)) == 1,
                })

        return AggregationResult(
            aggregated=result,
            source_counts=source_counts,
            conflicts=conflicts,
        )

    def aggregate(self,
                  datasets: Dict[str, List[Dict]],
                  strategy: str = "union",
                  **kwargs: Any) -> AggregationResult:
        """按策略执行聚合

        Args:
            datasets: 源名 -> 数据列表
            strategy: 聚合策略 (union / intersection / weighted / consistent)
            **kwargs: 传递给具体策略的参数（weighted 支持 weights/target_size）

        Returns:
            聚合结果
        """
        if strategy == "union":
            return self.aggregate_union(datasets)
        if strategy == "intersection":
            return self.aggregate_intersection(datasets)
        if strategy == "weighted":
            return self.aggregate_weighted(
                datasets,
                weights=kwargs.get("weights"),
                target_size=kwargs.get("target_size"),
            )
        if strategy == "consistent":
            return self.aggregate_consistent(datasets)
        raise DataValidationError(f"不支持的聚合策略: {strategy}")


def aggregate_datasets(datasets: Dict[str, List[Dict]],
                       strategy: str = "union",
                       **kwargs: Any) -> AggregationResult:
    """便捷函数：按策略聚合多个数据集

    Args:
        datasets: 源名 -> 数据列表
        strategy: 聚合策略
        **kwargs: 策略参数

    Returns:
        聚合结果
    """
    return DataAggregator().aggregate(datasets, strategy, **kwargs)


__all__ = [
    "DataAggregator",
    "AggregationResult",
    "aggregate_datasets",
]
