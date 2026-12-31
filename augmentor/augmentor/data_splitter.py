# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""分层数据划分模块

在数据集划分（train/val/test）时支持按字段分层采样，
保证各子集的特征分布尽量与整体一致，避免训练/验证集偏差。
"""

import json
import logging
import random
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Sequence, Tuple
from .exceptions import DataValidationError
from .validation import require_ratio_list
from .allocation import largest_remainder

logger = logging.getLogger(__name__)


def stratify_key_of(value: Any, index: int, field: str) -> str:
    """把分层字段值映射为可区分、可序列化的分组键（L336 / L440）

    缺列、None 与空串继续沿用对外既有的 `"empty"` 占位符；真实标签 `"empty"`
    与非字符串标量必须与之分开，否则 `0` / `False` / `"empty"` 会跟空值塌成一组，
    每组至少一条的配额随之失效。数组与对象无法作为稳定标量分层标签，直接点名
    字段与行号报输入错误，而不是让裸 TypeError 变成 HTTP 500。
    """
    if not isinstance(value, (str, int, float, bool, type(None))):
        raise DataValidationError(
            f"分层字段 '{field}' 第 {index} 条的值不是可分层标量"
            f"（当前是 {type(value).__name__}），请改用标量字段或先展平"
        )
    if value is None:
        return "empty"
    if isinstance(value, str):
        if value == "":
            return "empty"
        # 给可能与类型标签撞名的字符串加上 str: 前缀，普通字符串保持原值
        if value == "empty" or value.startswith(("num:", "bool:", "null:", "str:")):
            return "str:" + value
        return value
    return type(value).__name__ + ":" + json.dumps(value, ensure_ascii=False, sort_keys=True)


@dataclass
class SplitResult:
    """划分结果"""
    train: List[Dict]
    val: List[Dict]
    test: List[Dict]
    stratify_field: Optional[str] = None
    stratify_distribution: Dict[str, Dict[str, int]] = field(default_factory=dict)

    @property
    def total_items(self) -> int:
        return len(self.train) + len(self.val) + len(self.test)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "train_count": len(self.train),
            "val_count": len(self.val),
            "test_count": len(self.test),
            "total_items": self.total_items,
            "stratify_field": self.stratify_field,
            "stratify_distribution": self.stratify_distribution,
        }


class DataSplitter:
    """数据划分器（支持分层）"""

    def __init__(self,
                 train_ratio: float = 0.8,
                 val_ratio: float = 0.1,
                 test_ratio: float = 0.1,
                 seed: Optional[int] = None,
                 stratify_field: Optional[str] = None):
        """初始化划分器

        Args:
            train_ratio: 训练集比例
            val_ratio: 验证集比例
            test_ratio: 测试集比例
            seed: 随机种子
            stratify_field: 分层字段（可选）
        """
        # 判据只住 `validation.require_ratio_list` 一处（A324 / L256）：改前这里手抄 ±1e-6 再另判
        # 负数，与 `DatasetOperations.split` 那套「±0.01 不含端点」是两份账，于是同一份
        # (0.4, 0.3, 0.295) 在默认支路通过、在分层支路被判红——一个无关旋钮换一次判决。统一到家族
        # 容差（±0.01 含端点、量化 9 位）不破坏配额不变量：`largest_remainder` 按 share/weight_sum
        # 归一化摊派，三段之和恒等于条目数。逐项的 bool / NaN / 非数值 / 越界判据同时到位（原先只判
        # 负数一种），而 `ratios` 的长度此前在两条支路上都不判，4 个元素会过校验后死在下游 unpack。
        require_ratio_list("比例", (train_ratio, val_ratio, test_ratio))

        self.train_ratio = train_ratio
        self.val_ratio = val_ratio
        self.test_ratio = test_ratio
        self.seed = seed
        self.stratify_field = stratify_field

    def split(self, items: List[Dict]) -> SplitResult:
        """执行划分

        Args:
            items: 数据列表

        Returns:
            划分结果
        """
        if not items:
            return SplitResult(train=[], val=[], test=[])

        # 局部 Random：`random.seed()` 会改写进程级 RNG 状态，污染同进程内其它
        # 调用方的随机性（`seed=None` 时等价于取系统熵，行为不变）。
        rng = random.Random(self.seed)

        if self.stratify_field:
            return self._stratified_split(items, rng)
        return self._random_split(items, rng)

    def _random_split(self, items: List[Dict], rng: "random.Random") -> SplitResult:
        """随机划分（不分层）"""
        shuffled = list(items)
        rng.shuffle(shuffled)

        total = len(shuffled)
        # 余数按最大余数法分给三段，不再整份留给 test
        train_end, val_n, _ = largest_remainder(
            total, (self.train_ratio, self.val_ratio, self.test_ratio))
        val_end = train_end + val_n

        train = shuffled[:train_end]
        val = shuffled[train_end:val_end]
        test = shuffled[val_end:]

        return SplitResult(
            train=train,
            val=val,
            test=test,
            stratify_field=self.stratify_field,
        )

    def _stratified_split(self, items: List[Dict], rng: "random.Random") -> SplitResult:
        """按 stratify_field 分层划分

        口径：三段的目标条数先在**全体**上算一次（`largest_remainder(len(items), ratios)`，
        与 `_random_split` 同答），再逐组把「各段还欠多少条」当权重摊下去。逐组各自
        `int(n * 比例)` 同时犯两种错：名义 10% 的验证集在 `n ≤ 9` 的组里恒取 0 条
        （真实 6902 条按 `instruction` 分层时交出 train 371 / val **0** / test 6531），
        而每组的余数整份堆给 test。

        组的处理顺序是「组大小降序 + 同尺寸随机」，两个条件各挡一种坏形状（数字实测自
        真实语料 `train_data.json`，6902 条 / 6531 组，12 与 40 个种子同值）：
        - 大组先摊，零头只由小组吸收。小组的粒度只有 1 条，吸收零头的单元偏差上限 0.9；
          去掉尺寸序（纯随机组序）实测把偏差推到 **3.0**，改成升序同样是 **3.0** ⇒ 起
          作用的是「大组先」而不是「先随机一下」。按语料出现顺序这一档恰好也是 0.9，
          但那是这份数据大组靠前的巧合，不是保证。
        - 同尺寸必须随机。按出现顺序时「谁进验证集」沿组序成块：实测 690 条验证集里
          有 460 条落在语料后 20% 区段（按分布应约 138 条），test 同样偏尾；本轮改后
          同区段落到 132–162 条。
        """
        groups: Dict[str, List[Dict]] = {}
        for index, item in enumerate(items):
            key = stratify_key_of(item.get(self.stratify_field), index, self.stratify_field)
            groups.setdefault(key, []).append(item)

        ratios = (self.train_ratio, self.val_ratio, self.test_ratio)
        targets = list(largest_remainder(len(items), ratios))
        order = list(groups)
        rng.shuffle(order)
        # 稳定排序 ⇒ 同尺寸组之间保留上面那次 shuffle 的随机序
        order.sort(key=lambda key: -len(groups[key]))

        cells_by_key: Dict[str, Sequence[int]] = {}
        head_end = len(order)
        for pos, key in enumerate(order):
            size = len(groups[key])
            if size == 1:
                head_end = pos
                break
            cells = largest_remainder(size, targets)
            targets = [t - c for t, c in zip(targets, cells)]
            cells_by_key[key] = cells

        # 组按尺寸降序 ⇒ 单条组必然排在尾部，且尾部长度恰等于 `sum(targets)`
        # （不变量：`sum(targets)` == 未处理组的条数）。单条组只能交出 1 条，
        # `largest_remainder(1, targets)` 的答案恰是「还欠最多的那一段 +1、平局取序号小者」，
        # 所以这一段不必逐组调用分配器（实测 2,930 组轨迹逐组同答，单价 2.13 → 0.095 µs）。
        # 前提不能丢：目标一旦转负，通用路径把负权重读成 0、这里比的却是负值，两者会分叉。
        one_hot = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
        for key in order[head_end:]:
            pick = 0
            if targets[1] > targets[pick]:
                pick = 1
            if targets[2] > targets[pick]:
                pick = 2
            targets[pick] -= 1
            cells_by_key[key] = one_hot[pick]

        train: List[Dict] = []
        val: List[Dict] = []
        test: List[Dict] = []
        distribution: Dict[str, Dict[str, int]] = {}

        for key, group in groups.items():
            if len(group) > 1:
                # 单元素列表的 shuffle 不消耗随机数，也不必付这次调用
                rng.shuffle(group)
            train_n, val_n, test_n = cells_by_key[key]

            g_train = group[:train_n]
            g_val = group[train_n:train_n + val_n]
            g_test = group[train_n + val_n:train_n + val_n + test_n]

            train.extend(g_train)
            val.extend(g_val)
            test.extend(g_test)

            distribution[key] = {
                "train": len(g_train),
                "val": len(g_val),
                "test": len(g_test),
            }

        rng.shuffle(train)
        rng.shuffle(val)
        rng.shuffle(test)

        logger.info(f"分层划分完成: {distribution}")

        return SplitResult(
            train=train,
            val=val,
            test=test,
            stratify_field=self.stratify_field,
            stratify_distribution=distribution,
        )


def split_dataset(items: List[Dict],
                  train_ratio: float = 0.8,
                  val_ratio: float = 0.1,
                  test_ratio: float = 0.1,
                  seed: Optional[int] = None,
                  stratify_field: Optional[str] = None) -> SplitResult:
    """便捷函数：执行数据划分

    Args:
        items: 数据列表
        train_ratio: 训练集比例
        val_ratio: 验证集比例
        test_ratio: 测试集比例
        seed: 随机种子
        stratify_field: 分层字段

    Returns:
        划分结果
    """
    splitter = DataSplitter(
        train_ratio=train_ratio,
        val_ratio=val_ratio,
        test_ratio=test_ratio,
        seed=seed,
        stratify_field=stratify_field,
    )
    return splitter.split(items)


__all__ = [
    "DataSplitter",
    "SplitResult",
    "split_dataset",
]
