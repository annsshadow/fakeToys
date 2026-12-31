# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""导出格式预览模块

在真正导出前，预览数据经过格式转换后的结果，并给出潜在问题告警。
"""

import copy
import hashlib
import json
import logging
from collections import OrderedDict
from dataclasses import dataclass, field
from typing import List, Dict, Any, Optional

from .export import Exporter, ExportFormat, NATIVE_FORMATS
from .exceptions import DataValidationError
from .validation import require_count

logger = logging.getLogger(__name__)

# 每种格式在预览时的必要字段
REQUIRED_FIELDS: Dict[str, List[str]] = {
    "jsonl": ["instruction", "output"],
    "llama_factory": ["instruction", "output"],
    "alpaca": ["instruction", "output"],
    "sharegpt": ["instruction", "output"],
    "chatml": ["instruction", "output"],
    "csv": ["instruction", "output"]
}

# 预览时截断的文本长度
PREVIEW_TEXT_LIMIT = 200

#: 预览缓存上限（LRU）。每条是一份 ExportPreview（原始与转换后的样本都在里面），
#: 键含「格式 + 条数 + 整份样本」⇒ 无界时长生命周期实例的内存与不同预览次数成正比。
#: 同仓 MemoryCache / DiskCache 元数据 / FAISS 查询缓存 / 模型响应缓存都有上限，
#: 32 足够覆盖一次会话里的对比（几种格式 × 几档条数），超出按最久未用淘汰。
PREVIEW_CACHE_MAX = 32


@dataclass
class ExportPreview:
    """导出预览结果"""
    format: str = ""
    original_data: List[Dict] = field(default_factory=list)
    converted_data: List[Dict] = field(default_factory=list)
    format_info: Dict[str, Any] = field(default_factory=dict)
    warnings: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        """转换为字典

        Returns:
            预览字典
        """
        return {
            "format": self.format,
            "original_data": self.original_data,
            "converted_data": self.converted_data,
            "format_info": self.format_info,
            "warnings": self.warnings
        }


class PreviewGenerator:
    """导出格式预览生成器"""

    def __init__(self, preview_size: int = 5):
        """初始化预览生成器

        Args:
            preview_size: 预览样本条数，不小于 0 的整数；0 是合法的「只要格式信息和
                告警、不要样本」
        """
        require_count("preview_size", preview_size)

        self.preview_size = preview_size
        # T290：缓存封顶（PREVIEW_CACHE_MAX）之后仍没有出口能回答「有没有命中」。
        # 计数器是标量，不随请求累积对象；出口 `cache_stats` 只读它们与 len。
        self._preview_hits = 0
        self._preview_misses = 0

    def _truncate(self, value: Any) -> Any:
        """截断过长的文本字段

        Args:
            value: 字段值

        Returns:
            截断后的值
        """
        if isinstance(value, str) and len(value) > PREVIEW_TEXT_LIMIT:
            return value[:PREVIEW_TEXT_LIMIT] + "..."
        return value

    def _truncate_record(self, record: Any) -> Any:
        """递归截断记录中的文本

        Args:
            record: 记录（字典 / 列表 / 标量）

        Returns:
            截断后的记录
        """
        if isinstance(record, dict):
            return {k: self._truncate_record(v) for k, v in record.items()}
        if isinstance(record, list):
            return [self._truncate_record(v) for v in record]
        return self._truncate(record)

    def _collect_warnings(self, items: List[Dict], fmt: str) -> List[str]:
        """检查数据并收集告警

        Args:
            items: 数据列表
            fmt: 目标格式

        Returns:
            告警列表
        """
        warnings: List[str] = []

        if not items:
            warnings.append("数据集为空，导出结果将不含任何记录")
            return warnings

        required = REQUIRED_FIELDS.get(fmt, [])
        for field_name in required:
            missing = sum(1 for item in items if not item.get(field_name))
            if missing:
                warnings.append(
                    f"字段 '{field_name}' 在 {missing}/{len(items)} 条记录中为空"
                )

        # 历史对话相关字段仅对 sharegpt / chatml 有意义
        if fmt in ("sharegpt", "chatml"):
            with_history = sum(1 for item in items if item.get("history"))
            if with_history == 0:
                warnings.append("未检测到 history 字段，多轮对话格式将退化为单轮")

        return warnings

    def preview(self,
                items: List[Dict],
                format: Optional[str] = None,
                preview_size: Optional[int] = None) -> ExportPreview:
        """生成导出预览

        Args:
            items: 数据列表
            format: 目标格式，为 None 时使用 jsonl
            preview_size: 预览条数，为 None 时使用默认值；0 不会被当成「没传参数」

        Returns:
            ExportPreview 实例

        Raises:
            DataValidationError: 不支持的导出格式
        """
        fmt = format or "jsonl"
        try:
            export_format = ExportFormat(fmt)
        except ValueError:
            raise DataValidationError(
                f"不支持的导出格式: {fmt}。支持: {[f.value for f in NATIVE_FORMATS]}"
            )

        # `or` 会把 0 读成「没传参数」并回落到实例默认值；`is None` 才分得开两者
        size = self.preview_size if preview_size is None else preview_size
        require_count("preview_size", size)
        sample = items[:size]

        exporter = Exporter(default_format=fmt)
        converter = {
            ExportFormat.JSONL: exporter._convert_to_jsonl,
            ExportFormat.LLAMA_FACTORY: exporter._convert_to_llama_factory,
            ExportFormat.ALPACA: exporter._convert_to_alpaca,
            ExportFormat.SHARE_GPT: exporter._convert_to_sharegpt,
            ExportFormat.CHATML: exporter._convert_to_chatml,
            ExportFormat.CSV: exporter._convert_to_csv
        }.get(export_format)

        # ExportFormat 统一后含 13 个成员，而预览只实现了 6 种转换。
        # 必须用 .get() 而非 []：否则传 openai / tsv 等会抛 KeyError，
        # 而不是这里约定的 ValueError。
        if converter is None:
            raise DataValidationError(
                f"不支持的导出格式: {fmt}。支持: {[f.value for f in NATIVE_FORMATS]}"
            )

        raw_converted = converter(sample)

        # jsonl 转换结果为字符串行，解析回字典以便统一展示
        if export_format == ExportFormat.JSONL:
            converted = [json.loads(line) for line in raw_converted]
        else:
            converted = raw_converted

        # 预览生成优化：缓存预览结果（避免相同数据重复生成预览）
        # 缓存键必须覆盖「同一次预览」的**全部**决定因子：格式、预览条数、样本本身。
        # L123 修的是「只哈希样本」那一半（同数据换格式/换条数会误命中）；L202 修
        # 剩下那一半——**样本被截断成前 5 条**，于是「前 5 条相同、第 6 条起不同」的
        # 两个数据集撞键，第二个调用方拿到的是**第一个数据集的 original_data /
        # converted_data**。`sample` 就是 items[:size] 的全部内容，键却只哈希它的
        # 一角 ⇒ 「数据」这个因子等于又弄丢了。len(sample) 一并进键。
        preview_key = hashlib.md5(
            f"{fmt}|{size}|{len(sample)}|{sample}".encode()
        ).hexdigest()[:8]
        cached_preview = (
            self._preview_cache.get(preview_key)
            if hasattr(self, '_preview_cache') else None
        )
        if cached_preview is not None:
            self._preview_cache.move_to_end(preview_key)
            self._preview_hits += 1
            logger.debug(f"预览缓存命中（优化）: 格式 {fmt}")
            # 只缓存样本转换产物；告警与计数必须按本次完整 items 重算，
            # 否则尾部变化或 0 样本切换会沿用上一份告警（t687）。
            # 深拷贝隔离缓存与返回值，调用方修改结果不会影响后续预览（t688）。
            return ExportPreview(
                format=fmt,
                original_data=copy.deepcopy(cached_preview["original_data"]),
                converted_data=copy.deepcopy(cached_preview["converted_data"]),
                format_info={
                    "format": fmt,
                    "total_items": len(items),
                    "preview_items": len(sample),
                    "fields": list(cached_preview["fields"]),
                    "required_fields": list(REQUIRED_FIELDS.get(fmt, ())),
                },
                warnings=self._collect_warnings(items, fmt),
            )
        
        self._preview_misses += 1
        converted_data = [self._truncate_record(record) for record in converted]
        original_data = [self._truncate_record(item) for item in sample]
        fields = list(converted_data[0].keys()) if converted_data else []
        result = ExportPreview(
            format=fmt,
            original_data=original_data,
            converted_data=converted_data,
            format_info={
                "format": fmt,
                "total_items": len(items),
                "preview_items": len(sample),
                "fields": list(fields),
                "required_fields": list(REQUIRED_FIELDS.get(fmt, ())),
            },
            warnings=self._collect_warnings(items, fmt)
        )
        
        # 缓存独立快照，不与返回值共享任何嵌套对象
        if not hasattr(self, '_preview_cache'):
            self._preview_cache = OrderedDict()
        self._preview_cache[preview_key] = {
            "original_data": copy.deepcopy(original_data),
            "converted_data": copy.deepcopy(converted_data),
            "fields": list(fields),
        }
        while len(self._preview_cache) > PREVIEW_CACHE_MAX:
            self._preview_cache.popitem(last=False)
        
        return result

    @property
    def cache_stats(self) -> Dict[str, Any]:
        """预览缓存的命中读数（不建缓存、不做 IO）

        返回的键与 `MemoryCache` / `DiskCache` 的 stats 同口径
        （`hits` / `misses` / `hit_rate`），另加这一处特有的 `entries` /
        `max_entries`。只是读标量与 `len`，所以没有副作用、也不会长出缓存。
        """
        cache = getattr(self, '_preview_cache', {})
        total = self._preview_hits + self._preview_misses
        return {
            "entries": len(cache),
            "max_entries": PREVIEW_CACHE_MAX,
            "hits": self._preview_hits,
            "misses": self._preview_misses,
            "hit_rate": self._preview_hits / total if total else 0,
        }
