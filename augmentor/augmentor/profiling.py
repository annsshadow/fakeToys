# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据集画像模块

对训练数据做全维度画像统计：字段完整性、长度分布、重复率、语言检测、
关键词热度等，输出可直接用于质量报告的画像字典。
"""

import json
import logging
import statistics
from collections import Counter
from dataclasses import dataclass
from typing import Any, Dict, List, Optional

logger = logging.getLogger(__name__)

# 中文字符区间
_CJK_RANGES = (
    (0x4E00, 0x9FFF),
    (0x3400, 0x4DBF),
)


def _item_text(item: Dict, field: str) -> str:
    """取字段文本：显式 None / 缺列归一为空串，合法 0 / False 仍按文本处理"""
    value = item.get(field)
    return "" if value is None else str(value)


def _char_count(text: str) -> int:
    """计算字符数（去除首尾空白）"""
    return len(text.strip())


def _detect_language(text: str) -> str:
    """粗粒度语言检测：中文 / 英文 / 混合 / 未知

    Args:
        text: 文本

    Returns:
        语言标记
    """
    if not text:
        return "unknown"

    cjk = 0
    latin = 0
    for char in text:
        code = ord(char)
        if any(lo <= code <= hi for lo, hi in _CJK_RANGES):
            cjk += 1
        elif char.isascii() and char.isalpha():
            latin += 1

    total = cjk + latin
    if total == 0:
        return "unknown"

    cjk_ratio = cjk / total
    if cjk_ratio >= 0.8:
        return "zh"
    if cjk_ratio <= 0.2:
        return "en"
    # total>0 且 0.2 < cjk_ratio < 0.8 时 cjk 必然 > 0，直接判 mixed
    return "mixed"


@dataclass
class ProfilingConfig:
    """画像配置"""
    length_field: str = "instruction"
    top_keywords: int = 20
    min_keyword_length: int = 2
    language_sample_limit: int = 200


class DataProfiler:
    """数据集画像器"""

    def __init__(self, config: Optional[ProfilingConfig] = None):
        """初始化画像器

        Args:
            config: 画像配置
        """
        self.config = config or ProfilingConfig()

    def profile(self, items: List[Dict]) -> Dict[str, Any]:
        """生成数据集画像

        Args:
            items: 数据列表

        Returns:
            画像字典
        """
        if not items:
            return {
                "total_items": 0,
                "field_completeness": {},
                "length_stats": {},
                "duplicate_rate": 0.0,
                "language_distribution": {},
                "top_keywords": [],
            }

        total = len(items)
        field_completeness = self._field_completeness(items)
        length_stats = self._length_stats(items)
        duplicate_rate = self._duplicate_rate(items)
        language_distribution = self._language_distribution(items)
        top_keywords = self._top_keywords(items)

        return {
            "total_items": total,
            "field_completeness": field_completeness,
            "length_stats": length_stats,
            "duplicate_rate": duplicate_rate,
            "language_distribution": language_distribution,
            "top_keywords": top_keywords,
        }

    def _field_completeness(self, items: List[Dict]) -> Dict[str, float]:
        """计算各字段非空率

        Args:
            items: 数据列表

        Returns:
            字段名 -> 非空率
        """
        all_fields: set = set()
        for item in items:
            all_fields.update(item.keys())

        total = len(items)
        completeness: Dict[str, float] = {}
        for field in sorted(all_fields):
            filled = sum(1 for item in items if _item_text(item, field).strip())
            completeness[field] = filled / total if total else 0.0
        return completeness

    def _length_stats(self, items: List[Dict]) -> Dict[str, float]:
        """计算指定字段的长度统计

        Args:
            items: 数据列表

        Returns:
            min/avg/max/median 长度
        """
        lengths = [
            _char_count(_item_text(item, self.config.length_field))
            for item in items
        ]
        if not lengths:
            return {"min": 0, "max": 0, "avg": 0.0, "median": 0.0}

        # 偶数条取中间两项均值，与统计模块的中位数口径一致（t738）
        median = statistics.median(lengths)
        return {
            "min": min(lengths),
            "max": max(lengths),
            "avg": sum(lengths) / len(lengths),
            "median": median,
        }

    def _duplicate_rate(self, items: List[Dict]) -> float:
        """计算 instruction 字段的重复率

        Args:
            items: 数据列表

        Returns:
            重复条数占比
        """
        if not items:
            return 0.0

        texts = [_item_text(item, self.config.length_field).strip() for item in items]
        counter = Counter(texts)
        duplicates = sum(count - 1 for count in counter.values() if count > 1)
        return duplicates / len(items)

    def _language_distribution(self, items: List[Dict]) -> Dict[str, int]:
        """估算语言分布（抽样）

        Args:
            items: 数据列表

        Returns:
            语言标记 -> 样本数
        """
        sample = items[:self.config.language_sample_limit]
        distribution: Counter = Counter()
        for item in sample:
            text = _item_text(item, self.config.length_field)
            distribution[_detect_language(text)] += 1
        return dict(distribution)

    def _top_keywords(self, items: List[Dict]) -> List[Dict[str, Any]]:
        """提取高频关键词（按单字 + 双字统计，过滤低频）

        Args:
            items: 数据列表

        Returns:
            [{keyword, count}, ...] 按频次降序
        """
        keyword_counter: Counter = Counter()
        min_len = self.config.min_keyword_length

        for item in items:
            text = _item_text(item, self.config.length_field)
            seen: set = set()
            for size in (min_len, min_len + 1):
                for i in range(max(0, len(text) - size + 1)):
                    gram = text[i:i + size]
                    if gram and gram not in seen:
                        keyword_counter[gram] += 1
                        seen.add(gram)

        ranked = keyword_counter.most_common(self.config.top_keywords)
        return [{"keyword": kw, "count": cnt} for kw, cnt in ranked]

    def profile_to_json(self, items: List[Dict]) -> str:
        """生成 JSON 字符串画像

        Args:
            items: 数据列表

        Returns:
            JSON 字符串
        """
        return json.dumps(self.profile(items), ensure_ascii=False, indent=2)

    def save_profile(self, items: List[Dict], output_path: str) -> str:
        """保存画像到文件

        Args:
            items: 数据列表
            output_path: 输出路径

        Returns:
            实际写入的文件路径
        """
        return self.save_profile_report(self.profile(items), output_path)

    def save_profile_report(self, report: Dict[str, Any], output_path: str) -> str:
        """把**已经算好的**画像落盘。

        调用方常常是"先要一份画像返回给前端，同时存一份到磁盘"——
        走 `save_profile` 会按 items 重算一遍画像（分词、关键词、语言分布），
        大文件上等于把最贵的那步做两次。这里直接序列化现成结果。

        Args:
            report: `profile` 的返回值
            output_path: 输出路径

        Returns:
            实际写入的文件路径
        """
        content = json.dumps(report, ensure_ascii=False, indent=2)
        with open(output_path, "w", encoding="utf-8") as f:
            f.write(content)
        logger.info(f"画像已保存到 {output_path}")
        return output_path

    def compare_profiles(self,
                         profile_a: Dict[str, Any],
                         profile_b: Dict[str, Any]) -> Dict[str, Any]:
        """对比两份画像的关键指标变化

        Args:
            profile_a: 第一份画像
            profile_b: 第二份画像

        Returns:
            对比字典：delta 键为 profile_b - profile_a
        """
        keys = ("total_items", "duplicate_rate")
        delta: Dict[str, Any] = {}
        for key in keys:
            value_a = float(profile_a.get(key, 0))
            value_b = float(profile_b.get(key, 0))
            delta[key] = round(value_b - value_a, 6)

        language_a = profile_a.get("language_distribution", {})
        language_b = profile_b.get("language_distribution", {})
        all_langs = set(language_a) | set(language_b)
        delta["language_delta"] = {
            lang: language_b.get(lang, 0) - language_a.get(lang, 0)
            for lang in sorted(all_langs)
        }
        return delta


def profile_dataset(items: List[Dict],
                   output_path: Optional[str] = None) -> Dict[str, Any]:
    """便捷函数：执行数据集画像

    Args:
        items: 数据列表
        output_path: 可选的输出文件路径

    Returns:
        画像字典
    """
    profiler = DataProfiler()
    if output_path:
        profiler.save_profile(items, output_path)
    return profiler.profile(items)


def estimate_memory(items: List[Dict]) -> Dict[str, Any]:
    import sys
    total_bytes = sys.getsizeof(items)
    for item in items:
        total_bytes += sys.getsizeof(item)
        for k, v in item.items():
            total_bytes += sys.getsizeof(k) + sys.getsizeof(v)
    return {
        "total_items": len(items),
        "estimated_bytes": total_bytes,
        "estimated_mb": round(total_bytes / (1024 * 1024), 2),
        "avg_bytes_per_item": total_bytes // max(len(items), 1),
    }


def field_completeness(items: List[Dict], fields: Optional[List[str]] = None) -> Dict[str, float]:
    if not items:
        return {}
    if fields is None:
        fields = list(items[0].keys()) if items else []
    result = {}
    total = len(items)
    for field in fields:
        filled = sum(1 for item in items if item.get(field))
        result[field] = round(filled / total, 4)
    return result


__all__ = [
    "DataProfiler",
    "ProfilingConfig",
    "profile_dataset",
    "estimate_memory",
    "field_completeness",
    "_detect_language",
]
