# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据分布可视化模块

分工边界（与 `augmentor.visualize_enhanced`）
    本模块的 `DataVisualizer` 由 `AugmentorPipeline` 使用
    （`pipeline.visualize_dataset`）。
    直接对一份数据出图、或用 `VisualizationConfig` 配置样式，用 `visualize_enhanced`。
"""

import json
import logging
from typing import List, Dict, Optional
from pathlib import Path
from collections import Counter
import re

from augmentor.validation import require_item_text

logger = logging.getLogger(__name__)

# 中文词串切分。编译一次放在模块级：`re.findall(字面模式, text)`
# 每次都要走一遍 `re._compile()` 的缓存查找，而 `generate_statistics` 的逐条
# 循环对每条记录各调一次（真实语料 6902 条实测 6902 次）。
# 本模式是 `\u4e00-\u9fa5`，与 `statistics` / `analytics` 的 `\u4e00-\u9fff`
# 不是同一串，合并会改变词频口径（`龥` 与 `鿿` 之间的
# 字归属不同），故各留一份常量，不共用。
_CJK_WORD_PATTERN = re.compile(r'[\u4e00-\u9fa5]+')


class DataVisualizer:
    """数据可视化器"""
    
    def __init__(self, output_dir: str = "visualizations"):
        """初始化可视化器
        
        Args:
            output_dir: 输出目录；构造时不碰盘，首次出图才建
        """
        self.output_dir = Path(output_dir)
        
        self._wordcloud = None
        self._matplotlib = None
    
    def _load_wordcloud(self):
        """延迟加载 wordcloud"""
        if self._wordcloud is None:
            try:
                from wordcloud import WordCloud
                self._wordcloud = WordCloud
                logger.info("加载 wordcloud 成功")
            except ImportError:
                logger.warning("wordcloud 未安装，无法生成词云图")
    
    def _load_matplotlib(self):
        """延迟加载 matplotlib"""
        if self._matplotlib is None:
            try:
                import matplotlib
                matplotlib.use('Agg')  # 非交互式后端
                import matplotlib.pyplot as plt
                self._matplotlib = plt
                logger.info("加载 matplotlib 成功")
            except ImportError:
                logger.warning("matplotlib 未安装，无法生成图表")
    
    def _output_path(self, output_file: str) -> Path:
        """出图路径，并按需建目录
        
        建目录排在这里而不是构造函数：`matplotlib.savefig` 不会自己建父目录，所以真写图
        时必须有它，而「只是 new 一个可视化器」不该在盘上留下东西 —— 管道构造时会带上这
        一族对象，用户没跑过任何一图，工作目录就已经多了三个空目录。

        **返回值是「拼接」而不是「解析后的落点」**（A342 / L312 写实）：这一面**只借**
        `require_within_dir` 那句判决（坏名字不许落到 `output_dir` 之外），交回的仍是
        `output_dir / 名字` 的原形状；而同族的另两面（`pipeline.export_dataset` 与
        `version_control`）交回的是**解析之后**的落点 ⇒ **两个形状并存**，读代码的人
        拿返回值再拼一层时，看到的会是相对片段而不是绝对路径。这是**有意保留**的：
        响应面上那一句文案（`visualizations/xxx.png`）是既成契约。

        Raises:
            DataValidationError: 输出文件名落到 `output_dir` 之外，或名字里带冒号
                （`C:` 会被当成盘符 ⇒ 落点名会变形，A374 / L312）
        """
        # 延迟导入：本文件第 27 行被账本 A137 按行号点名，顶层加一行会把它平移出跨度。
        from .validation import require_within_dir

        # 判在 mkdir 之前：坏文件名不该在盘上留下目录。返回值保持 `output_dir / 名字`
        # 的原形状（只借那句判决），不把相对路径改成绝对落点。
        require_within_dir("输出文件名", output_file, self.output_dir)
        self.output_dir.mkdir(parents=True, exist_ok=True)
        return self.output_dir / output_file

    def _require_wordcloud(self):
        """加载 wordcloud；缺失时显式抛错，不再静默返回空串"""
        self._load_wordcloud()
        if self._wordcloud is None:
            from .exceptions import VisualizationError

            raise VisualizationError(
                "缺少可视化依赖 wordcloud，无法生成词云图；"
                "请安装 requirements.txt 中的可视化依赖"
            )

    def _require_matplotlib(self, chart_name: str):
        """加载 matplotlib；缺失时显式抛错，不再静默返回空串"""
        self._load_matplotlib()
        if self._matplotlib is None:
            from .exceptions import VisualizationError

            raise VisualizationError(
                f"缺少可视化依赖 matplotlib，无法生成{chart_name}；"
                "请安装 requirements.txt 中的可视化依赖"
            )

    def _missing_dependencies(self, wanted, has_scores: bool) -> List[str]:
        """按出图清单列出缺失的可选依赖（去重、保持稳定顺序）

        Args:
            wanted: 出图类型集合；None 表示向后兼容档（旧四类，不含时间线）
            has_scores: 是否提供了质量评分（无评分时 quality_distribution 本就不出图）

        Returns:
            缺失依赖名列表；空列表表示依赖齐全
        """
        missing: List[str] = []
        if wanted is None or "wordcloud" in wanted:
            self._load_wordcloud()
            if self._wordcloud is None:
                missing.append("wordcloud")
        needs_matplotlib = (
            wanted is None
            or bool(wanted & {"length_distribution", "topic_cluster", "timeline"})
            or ("quality_distribution" in wanted and has_scores)
        )
        if needs_matplotlib:
            self._load_matplotlib()
            if self._matplotlib is None:
                missing.append("matplotlib")
        if wanted is None or "topic_cluster" in wanted:
            try:
                import sklearn  # noqa: F401
            except ImportError:
                missing.append("scikit-learn")
        return missing

    def _require_dependencies(self, wanted, has_scores: bool) -> None:
        """依赖不全时在写任何图之前显式失败

        Raises:
            VisualizationError: 缺少所请求图表需要的可选依赖
        """
        missing = self._missing_dependencies(wanted, has_scores)
        if missing:
            from .exceptions import VisualizationError

            raise VisualizationError(
                "缺少可视化依赖：" + "、".join(missing)
                + "；无法生成所请求的图表，请安装 requirements.txt 中的可视化依赖"
            )
    
    def generate_wordcloud(self,
                          items: List[Dict],
                          text_key: str = "instruction",
                          output_file: str = "wordcloud.png") -> str:
        """生成词云图
        
        Args:
            items: 数据列表
            text_key: 文本字段名
            output_file: 输出文件名
        
        Returns:
            输出文件路径
        """
        self._require_wordcloud()
        
        # 合并所有文本
        text = " ".join([item.get(text_key, "") for item in items])
        
        # 生成词云
        wc = self._wordcloud(
            font_path="C:/Windows/Fonts/simhei.ttf",  # 中文字体
            width=800,
            height=400,
            background_color="white"
        )
        wc.generate(text)
        
        # 保存图片
        output_path = self._output_path(output_file)
        wc.to_file(str(output_path))
        
        logger.info(f"生成词云图: {output_path}")
        return str(output_path)
    
    def generate_length_distribution(self,
                                    items: List[Dict],
                                    text_key: str = "instruction",
                                    output_file: str = "length_distribution.png") -> str:
        """生成长度分布图
        
        Args:
            items: 数据列表
            text_key: 文本字段名
            output_file: 输出文件名
        
        Returns:
            输出文件路径
        """
        self._require_matplotlib("长度分布图")
        
        # 计算长度
        lengths = [len(item.get(text_key, "")) for item in items]
        
        # 创建直方图
        fig, ax = self._matplotlib.subplots()
        ax.hist(lengths, bins=30, edgecolor='black')
        ax.set_xlabel('文本长度')
        ax.set_ylabel('频次')
        ax.set_title('文本长度分布')
        
        # 保存图片
        output_path = self._output_path(output_file)
        self._matplotlib.savefig(str(output_path), dpi=150, bbox_inches='tight')
        self._matplotlib.close(fig)
        
        logger.info(f"生成长度分布图: {output_path}")
        return str(output_path)
    
    def generate_topic_cluster(self,
                              items: List[Dict],
                              text_key: str = "instruction",
                              output_file: str = "topic_cluster.png") -> str:
        """生成话题聚类图
        
        Args:
            items: 数据列表
            text_key: 文本字段名
            output_file: 输出文件名
        
        Returns:
            输出文件路径
        """
        self._require_matplotlib("话题聚类图")

        try:
            from sklearn.feature_extraction.text import TfidfVectorizer
            from sklearn.manifold import TSNE
            import numpy as np
        except ImportError as exc:
            from .exceptions import VisualizationError

            raise VisualizationError(
                "缺少可视化依赖 scikit-learn，无法生成话题聚类图；"
                "请安装 requirements.txt 中的可视化依赖"
            ) from exc

        # 提取文本
        texts = [item.get(text_key, "") for item in items]

        # TF-IDF 向量化
        vectorizer = TfidfVectorizer(max_features=1000)
        X = vectorizer.fit_transform(texts)

        # t-SNE 降维
        tsne = TSNE(n_components=2, random_state=42, perplexity=min(30, len(texts) - 1))
        X_tsne = tsne.fit_transform(X.toarray())

        # 绘制散点图
        fig, ax = self._matplotlib.subplots()
        ax.scatter(X_tsne[:, 0], X_tsne[:, 1], c='blue', alpha=0.6, s=10)
        ax.set_title('话题聚类图 (t-SNE)')
        ax.set_xlabel('t-SNE 维度 1')
        ax.set_ylabel('t-SNE 维度 2')

        # 保存图片
        output_path = self._output_path(output_file)
        self._matplotlib.savefig(str(output_path), dpi=150, bbox_inches='tight')
        self._matplotlib.close(fig)

        logger.info(f"生成话题聚类图: {output_path}")
        return str(output_path)
    
    def generate_quality_distribution(self,
                                     scores: List[float],
                                     output_file: str = "quality_distribution.png") -> str:
        """生成质量评分分布图
        
        Args:
            scores: 质量评分列表
            output_file: 输出文件名
        
        Returns:
            输出文件路径
        """
        self._require_matplotlib("质量评分分布图")
        
        # 创建直方图
        fig, ax = self._matplotlib.subplots()
        ax.hist(scores, bins=20, edgecolor='black', color='green')
        ax.set_xlabel('质量评分')
        ax.set_ylabel('频次')
        ax.set_title('质量评分分布')
        ax.axvline(x=0.6, color='red', linestyle='--', label='阈值 (0.6)')
        ax.legend()
        
        # 保存图片
        output_path = self._output_path(output_file)
        self._matplotlib.savefig(str(output_path), dpi=150, bbox_inches='tight')
        self._matplotlib.close(fig)
        
        logger.info(f"生成质量评分分布图: {output_path}")
        return str(output_path)
    
    def generate_timeline(self,
                         progress_data: List[Dict],
                         output_file: str = "timeline.png") -> str:
        """生成时间线图
        
        Args:
            progress_data: 进度数据列表
            output_file: 输出文件名
        
        Returns:
            输出文件路径
        """
        self._require_matplotlib("时间线图")
        
        if not progress_data:
            return ""
        
        # 提取数据
        timestamps = [p.get("timestamp", "") for p in progress_data]
        counts = [p.get("count", 0) for p in progress_data]
        
        # 创建折线图
        fig, ax = self._matplotlib.subplots()
        ax.plot(range(len(timestamps)), counts, marker='o')
        ax.set_xlabel('时间点')
        ax.set_ylabel('数据条数')
        ax.set_title('数据增强进度')
        ax.set_xticks(range(len(timestamps)))
        ax.set_xticklabels(timestamps, rotation=45, ha='right')
        
        # 保存图片
        output_path = self._output_path(output_file)
        self._matplotlib.savefig(str(output_path), dpi=150, bbox_inches='tight')
        self._matplotlib.close(fig)
        
        logger.info(f"生成时间线图: {output_path}")
        return str(output_path)
    
    def generate_all_visualizations(self, items: List[Dict], text_key: str = "instruction", scores: Optional[List[float]] = None, types: Optional[List[str]] = None) -> Dict[str, str]:  # L339/A267：types 接成出图清单
        """按出图清单生成图表
        
        Args:
            items: 数据列表
            text_key: 文本字段名
            scores: 质量评分列表（`quality_distribution` 专用）
            types: 出图清单；None 是向后兼容档（沿用旧四类，不生成时间线）
        
        Returns:
            图表文件路径字典；缺依赖时在写盘前抛 `VisualizationError`，
            空数据的类型不进字典
        """
        wanted = set(types) if types is not None else None  # None ⇒ 旧行为，产品调用点一律显式传清单
        self._require_dependencies(wanted, bool(scores))
        results = {}
        if wanted is None or "wordcloud" in wanted:
            wordcloud_path = self.generate_wordcloud(items, text_key)
            if wordcloud_path:
                results["wordcloud"] = wordcloud_path
        if wanted is None or "length_distribution" in wanted:
            length_dist_path = self.generate_length_distribution(items, text_key)
            if length_dist_path:
                results["length_distribution"] = length_dist_path
        if wanted is None or "topic_cluster" in wanted:
            topic_cluster_path = self.generate_topic_cluster(items, text_key)
            if topic_cluster_path:
                results["topic_cluster"] = topic_cluster_path
        # L339/A267：数据集条目没有时间字段，出累计条数曲线，不伪造时间轴
        if wanted is not None and "timeline" in wanted:
            progress = [{"timestamp": str(i + 1), "count": i + 1} for i in range(len(items))]
            timeline_path = self.generate_timeline(progress)
            if timeline_path:
                results["timeline"] = timeline_path
        if wanted is None or "quality_distribution" in wanted:
            if scores:
                quality_dist_path = self.generate_quality_distribution(scores)
                if quality_dist_path:
                    results["quality_distribution"] = quality_dist_path
        return results
    
    def generate_statistics(self, items: List[Dict], text_key: str = "instruction") -> Dict:
        """生成统计信息

        委托给模块级 `generate_statistics`：实现只保留一份，实例调用与函数调用
        不会给出不同结果。

        Args:
            items: 数据列表
            text_key: 文本字段名

        Returns:
            统计信息字典
        """
        return generate_statistics(items, text_key)


def generate_statistics(items: List[Dict], text_key: str = "instruction") -> Dict:
    """生成统计信息（模块级便捷函数）

    等价于 `DataVisualizer.generate_statistics`，但**不会构造可视化器实例**——
    `DataVisualizer.__init__` 会 `mkdir` 输出目录，只想拿统计数字的调用方不该
    因此凭空多出一个 `visualizations/` 目录。

    本函数在 `__all__` 里早已声明，此前却只存在于类上，`from augmentor.visualizer
    import *` 会直接 `AttributeError`；这里把它补齐。

    Args:
        items: 数据列表
        text_key: 文本字段名

    Returns:
        统计信息字典
    """
    # A359 / L310：接线 `require_item_text`（l274 那把尺子点名的三只声明盲区之一）。
    # 改前同一形退化语料在这里抛 `TypeError: object of type 'int' has no len()`
    # （下一行的 `len(t)`）⇒ CLI 侧折成一句裸异常消息。现在走与 HTTP 面同一权威，
    # 判决点名条目下标、字段名与当前类型。
    items = require_item_text(items, text_key)
    texts = [item.get(text_key, "") for item in items]
    lengths = [len(t) for t in texts]

    # 词频统计
    all_words = []
    for text in texts:
        words = _CJK_WORD_PATTERN.findall(text)
        all_words.extend(words)

    word_freq = Counter(all_words)

    return {
        "total_items": len(items),
        "avg_length": sum(lengths) / len(lengths) if lengths else 0,
        "min_length": min(lengths) if lengths else 0,
        "max_length": max(lengths) if lengths else 0,
        "unique_words": len(word_freq),
        "top_words": dict(word_freq.most_common(10))
    }


__all__ = [
    "DataVisualizer",
    "generate_statistics",
]
