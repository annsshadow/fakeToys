# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据质量趋势追踪模块

功能：记录数据集质量指标随时间变化，支持趋势方向分析、
报告生成和数据集间趋势比较，支持持久化到 JSON 文件。

使用示例：
    from augmentor.quality_trend import QualityTrendTracker
    tracker = QualityTrendTracker(storage_path="trends.json")
    tracker.record_quality_metrics("v1", {"completeness": 0.85})
    report = tracker.generate_trend_report()
"""

import logging
from typing import List, Dict, Optional
from datetime import datetime
from pathlib import Path

from .benchmark import METRIC_DIRECTIONS

from .atomic_write import atomic_write_json, path_lock
import json

from augmentor.exceptions import DataFormatError

logger = logging.getLogger(__name__)


class QualityTrendTracker:
    """数据质量趋势追踪器"""
    
    def __init__(self, storage_path: Optional[str] = None):
        self.storage_path = Path(storage_path) if storage_path else None
        self._trend_history: List[Dict] = []
        # 损坏文件尚未完成备份的标志：True 时 _save_history 跳过写入 (L146, B216)
        self._corrupt_unquarantined = False
        if self.storage_path and self.storage_path.exists():
            self._load_history()
    
    def _load_history(self):
        """从文件加载历史记录

        畸形文件（JSON 解析失败，或 `trends` 非列表）会先备份到 `.corrupt-<时间戳>` 再重置为空，
        备份失败则置 `self._corrupt_unquarantined`：后续 `_save_history` 跳过写入，避免
        `open('w')` 把原文件截断成「仅含新条目」而永久丢失既有历史（L146，B216）
        """
        try:
            with open(self.storage_path, 'r', encoding='utf-8') as f:
                data = json.load(f)
            trends = data.get("trends", []) if isinstance(data, dict) else None
            if not isinstance(trends, list):
                raise DataFormatError("趋势文件 'trends' 字段必须是列表")
            self._trend_history = trends
        except Exception as e:
            self._quarantine_corrupt_file(e)
    
    def _quarantine_corrupt_file(self, error):
        """把损坏的趋势文件备份为 `.corrupt-<时间戳>`；备份也失败则标记禁写、原样保留"""
        self._corrupt_unquarantined = True
        logger.warning(f"加载趋势历史失败: {error}；尝试备份损坏文件")
        try:
            stamp = datetime.now().strftime("%Y%m%d%H%M%S")
            backup = self.storage_path.with_name(f"{self.storage_path.name}.corrupt-{stamp}")
            n = 0
            while backup.exists():
                n += 1
                backup = self.storage_path.with_name(f"{self.storage_path.name}.corrupt-{stamp}-{n}")
            try:
                self.storage_path.rename(backup)
            except OSError:
                # Windows 上被占用的句柄会挡掉 rename（WinError 32）：退化成复制式备份，
                # 原文件留在原地，后续保存可以写新文件（L146）
                backup.write_bytes(self.storage_path.read_bytes())
            self._corrupt_unquarantined = False
            logger.warning(f"损坏趋势文件已备份到 {backup}（原内容保留可恢复）")
        except Exception as e2:
            logger.error(f"备份损坏趋势文件失败: {e2}；后续保存跳过，避免覆盖原文件")
    
    def _save_history(self):
        """保存历史记录到文件"""
        if not self.storage_path:
            return
        if self._corrupt_unquarantined:
            logger.error("存在未备份的损坏趋势文件，跳过本次保存（避免新条目覆盖原始数据）")
            return
        self.storage_path.parent.mkdir(parents=True, exist_ok=True)
        try:
            # L169 收原子写：趋势历史是累积记录，半份会让下次加载走检疫路径
            # （备份+重置）——原子替换让检疫只留给真正的磁盘故障（纵深防御）。
            atomic_write_json(self.storage_path, {"trends": self._trend_history})
        except Exception as e:
            logger.error(f"保存趋势历史失败: {e}")
    
    def record_quality_metrics(self,
                                dataset_name: str,
                                metrics: Dict[str, float],
                                sample_count: int = 0) -> Dict:
        """记录质量指标
        
        Args:
            dataset_name: 数据集名称
            metrics: 质量指标字典
            sample_count: 样本数量
        
        Returns:
            记录结果
        """
        entry = {
            "dataset_name": dataset_name,
            "timestamp": datetime.now().isoformat(),
            "metrics": metrics,
            "sample_count": sample_count
        }
        if self.storage_path:
            # T190：与 backup / version_control 同一族 —— 写前在锁内重读，
            # 否则「构造时的旧账 + 新条目」整份写回会把别人刚记的条目抹掉。
            with path_lock(self.storage_path):
                self._refresh_history()
                self._trend_history.append(entry)
                self._save_history()
        else:
            self._trend_history.append(entry)
        logger.info(f"记录质量趋势: {dataset_name} (样本: {sample_count})")
        return entry

    def get_trend_for_metric(self, metric_name: str, dataset_name: Optional[str] = None) -> List[Dict]:
        """获取指定指标的趋势数据
        
        Args:
            metric_name: 指标名称
            dataset_name: 数据集名称（可选过滤）
        
        Returns:
            趋势数据列表
        """
        self._refresh_history()
        return self._trend_for_metric(metric_name, dataset_name)

    def _trend_for_metric(self, metric_name: str, dataset_name: Optional[str] = None) -> List[Dict]:
        """`get_trend_for_metric` 的纯内存版（报告在刷新一次之后复用）"""
        trend = []
        for entry in self._trend_history:
            if dataset_name is not None and entry.get("dataset_name") != dataset_name:
                continue
            if metric_name in entry.get("metrics", {}):
                trend.append({
                    "timestamp": entry["timestamp"],
                    "value": entry["metrics"][metric_name],
                    "dataset_name": entry.get("dataset_name", "unknown"),
                    "sample_count": entry.get("sample_count", 0)
                })
        return trend
    
    def calculate_trend_direction(self, metric_name: str, dataset_name: Optional[str] = None) -> str:
        """计算趋势方向
        
        Args:
            metric_name: 指标名称
            dataset_name: 数据集名称
        
        Returns:
            趋势方向（"improving", "declining", "stable", "insufficient_data"）
        """
        self._refresh_history()
        return self._direction_for(metric_name, dataset_name)

    def _direction_for(self, metric_name: str, dataset_name: Optional[str] = None) -> str:
        """`calculate_trend_direction` 的纯内存版"""
        values = [t["value"] for t in self._trend_for_metric(metric_name, dataset_name)]
        if len(values) < 2:
            return "insufficient_data"

        # values 长度已保证 ≥2，最近窗口长度随之 ≥2，无需二次检查
        recent_values = values[-min(5, len(values)):]

        first = recent_values[0]
        last = recent_values[-1]
        
        # 计算变化率
        change_rate = (last - first) / (abs(first) + 1e-6)
        
        if abs(change_rate) < 0.05:
            return "stable"
        # 与基准比较共用指标方向：duplication_rate 越低越好，上升应为恶化（t758）
        higher_is_better = METRIC_DIRECTIONS.get(metric_name, True)
        improved = (change_rate > 0) == higher_is_better
        return "improving" if improved else "declining"
    
    def generate_trend_report(self, dataset_name: Optional[str] = None) -> Dict:
        """生成趋势报告
        
        Args:
            dataset_name: 数据集名称（可选）
        
        Returns:
            趋势报告字典
        """
        self._refresh_history()
        if dataset_name:
            entries = [e for e in self._trend_history if e.get("dataset_name") == dataset_name]
        else:
            entries = self._trend_history
        
        if not entries:
            return {"status": "no_data", "message": "无趋势数据"}
        
        # 提取所有指标
        all_metrics = set()
        for entry in entries:
            all_metrics.update(entry.get("metrics", {}).keys())
        
        trends = {}
        for metric in all_metrics:
            # 刷新已在入口做过一次：这里必须走纯内存版，否则每个指标都重读一遍文件
            direction = self._direction_for(metric, dataset_name)
            values = [t["value"] for t in self._trend_for_metric(metric, dataset_name)]
            trends[metric] = {
                "direction": direction,
                "latest_value": values[-1] if values else None,
                "value_count": len(values),
                "min_value": min(values) if values else None,
                "max_value": max(values) if values else None
            }
        
        return {
            "status": "ok",
            "dataset_filter": dataset_name,
            "total_entries": len(entries),
            "metrics_trends": trends,
            "latest_timestamp": entries[-1].get("timestamp") if entries else None
        }
    
    def compare_trends(self, dataset_a: str, dataset_b: str, metric_name: str) -> Dict:
        """比较两个数据集的趋势
        
        Args:
            dataset_a: 数据集 A 名称
            dataset_b: 数据集 B 名称
            metric_name: 指标名称
        
        Returns:
            比较结果
        """
        self._refresh_history()
        trend_a = self._trend_for_metric(metric_name, dataset_a)
        trend_b = self._trend_for_metric(metric_name, dataset_b)
        
        return {
            "dataset_a": dataset_a,
            "dataset_b": dataset_b,
            "metric_name": metric_name,
            "dataset_a_values": len(trend_a),
            "dataset_b_values": len(trend_b),
            "dataset_a_latest": trend_a[-1]["value"] if trend_a else None,
            "dataset_b_latest": trend_b[-1]["value"] if trend_b else None,
            "comparison": (
                "dataset_a_higher" if (trend_a and trend_b and trend_a[-1]["value"] > trend_b[-1]["value"])
                else ("dataset_b_higher" if (trend_a and trend_b and trend_b[-1]["value"] > trend_a[-1]["value"])
                      else "tie")
            ),
        }

    def _refresh_history(self) -> None:
        """把内存历史刷成磁盘最新内容（读侧与写前重读共用，T190）

        与 backup.py / version_control.py 的 `_reload_index` 同一族：本类在构造
        时缓存历史，之后不再刷新 ⇒ 同一份存储上的第二只 tracker 读到旧账，而它
        下一次 `record_quality_metrics` 会把旧账 + 新条目整份写回，把别人刚记的
        条目抹掉（实测两只 tracker 各记一条，盘上只剩后一条）。

        检疫都失败（禁写标记）时直接返回：`_save_history` 本就会跳过，再试一次
        只会重复一份告警。

        边界与 L273 / L290 同口径：`path_lock` 是**进程内**的线程锁，跨进程的
        并发写仍靠原子替换保证「读者看不见半份」，不保证「写者不互相覆盖」。
        """
        if not self.storage_path or self._corrupt_unquarantined:
            return
        with path_lock(self.storage_path):
            if not self.storage_path.exists():
                return
            self._load_history()
