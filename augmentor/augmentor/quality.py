# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""数据质量评分模块 - 优化版"""

import hashlib
import inspect
import json
import logging
import re
import threading
from collections import OrderedDict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, List, Dict, Optional
from dataclasses import dataclass
import numpy as np
from .model_manager import model_download_allowed, model_manager
from .exceptions import QualityError, DataValidationError, ModelNotConfiguredError
from .validation import require_bool, require_count, require_item_text, require_ratio, require_ratio_list
from .config import QUALITY_THRESHOLD_RANGE

logger = logging.getLogger(__name__)

# 字符 n-gram 的阶数（多样性维度与 fallback 兜底口径共用，改动会改变这些分数）
_NGRAM_SIZE = 2
# judge 分数解析模式（t375）：模块级预编译，避免热路径上字面量 re.search 的重复编译
_JUDGE_SCORE_PATTERN = re.compile(r"(-?\d+(?:\.\d+)?)")

#: 质量评分器的审计版本（T385）：评分/判分口径变化时手动 bump，
#: 审计记录按它区分「不同版本的分数不可比」。
QUALITY_SCORER_VERSION = "quality-1"

#: 进程内审计去重表的键上限。审计是旁路，不能自己变成无界内存：
#: 超出按最旧淘汰，跨进程的重复由记录里的 key 交给消费者去重。
_AUDIT_DEDUPE_MAX = 1024


def _char_ngrams(text: str, n: int = _NGRAM_SIZE) -> frozenset:
    """字符 n-gram 集合（文本短于 n 时为空集）

    口径与原实现一致：**不做大小写归一**，`How` 与 `how` 的 bigram 不视为相同。
    """
    if len(text) < n:
        return frozenset()
    return frozenset(text[i:i + n] for i in range(len(text) - n + 1))


def _jaccard(a: frozenset, b: frozenset) -> float:
    """Jaccard 相似度

    并集用容斥（`|A| + |B| - |A∩B|`）而不是物化第三个集合：结果相同，
    少一次全量插入。
    """
    if not a or not b:
        return 0.0
    intersection = len(a & b)
    union = len(a) + len(b) - intersection
    return intersection / union if union else 0.0


@dataclass
class QualityScore:
    """质量评分结果"""
    semantic_similarity: float  # 语义相似度
    relevance: float  # 回答相关性
    diversity: float  # 多样性
    total_score: float  # 总分
    passed: bool  # 是否通过质量检查（构造时必须 bool() 收敛，见下）
    # 语义维度是否真实参与评分。当调用方无法提供原始种子问题（如对已落盘的数据集
    # 做离线评估）时，语义相似度无从计算，此时该维度被跳过、权重在剩余维度上重归一化，
    # 本字段为 False 且 semantic_similarity 不代表任何测量结果。
    semantic_evaluated: bool = True
    # LLM-as-judge 可选维度（t375）：默认关闭时三字段均为哨兵值，三维总分与旧版逐字一致。
    # judge_score 是本次判分（0-1）；judge_reliable 是位置交换一致性结果；
    # judge_evaluated 表示本次是否真的调用了 judge（False 时前两字段无意义）。
    judge_score: Optional[float] = None
    judge_reliable: Optional[bool] = None
    judge_evaluated: bool = False

    # 注意：passed 必须由 numpy 比较结果经 bool() 收敛为 Python 布尔。
    # numpy 的 np.bool_ 不是 bool 的子类，且 json.dumps 无法序列化它
    # （TypeError: Object of type bool is not JSON serializable），
    # 一旦该字段进入任何 JSON 响应或落盘路径就会 500。
    # total_score 无需转换：np.float64 是 float 的子类，可直接序列化。


class QualityScorer:
    """数据质量评分器 - 优化版"""
    
    def __init__(self, 
                 threshold: float = 0.6,
                 weights: Optional[List[float]] = None,
                 diversity_sample_size: int = 30,
                 enable_llm_judge: bool = False,
                 judge_backend: Optional[Any] = None,
                 judge_weight: float = 0.2,
                 judge_swap_tolerance: float = 0.15,
                 audit_log_path: Optional[str] = None):
        """初始化质量评分器
        
        Args:
            threshold: 质量阈值，低于此分数的样本被过滤
            weights: 评分权重 [语义相似度, 回答相关性, 多样性]
            diversity_sample_size: 多样性参照集的采样条数，不小于 1 的整数
            enable_llm_judge: 是否启用 LLM-as-judge 维度，默认关闭（零行为变化）
            judge_backend: 具备 generate(prompt) -> str 的判分后端；显式开启时必填，否则 fail-loud
            judge_weight: judge 分数混入总分的权重（0-1），None 回落 0.2
            judge_swap_tolerance: 位置交换两次判分差值的容忍上界（0-1），None 回落 0.15
            audit_log_path: 可选审计轨迹的 JSONL 落点。None（默认）= 关闭，
                零行为变化；给路径时每次评分追加一条记录（输入 sha256、三维分、
                judge 元数据、passed、版本），同一输入在同一进程内只写一次。
                写入失败只告警，不改变评分结果。
        """
        # 窗口没有「0 条」这个合法读法：`existing[:0]` 是空参照，而空参照在回退路径上
        # 被判成「完全多样」→ 候选与参照逐字相同也拿 diversity=1.0，总分 0.063 → 0.492
        # （真实调用实测）；负数走尾部截断，症状随数据变。承 A41：判据与 L33 同一处。
        require_count("diversity_sample_size", diversity_sample_size, minimum=1)
        # A125 收口（L151，B221）：threshold 七档坏值（None/'x'/NaN/bool/越界）原先全放行、
        # 判负迟到 score() 的 >= 比较；界与 DedupConfig 共引同一常数（A77）
        if threshold is None:
            raise DataValidationError("quality.threshold 不能为 None")
        require_ratio("quality.threshold", threshold, *QUALITY_THRESHOLD_RANGE)
        self.threshold = threshold
        # A124 收口（L153，B223）：形状判据权威搬进 validation 族，配置层与
        # 静态回放共引同一份（改前两行手抄只判长度与和：'abc' 死在 sum() 的
        # TypeError、[-1.0, 2.0, 0.0] 静默放行）；None 回落默认，[] 等坏形即拒
        self.weights = require_ratio_list("quality.weights", weights) or [0.3, 0.4, 0.3]
        self.diversity_sample_size = diversity_sample_size

        # LLM-as-judge 配置（t375）：沿用 validation 族坏值口径；None 按「未显式传」回落，
        # 不用 `or`（0.0 是合法权重，不能被吞掉）。显式开启却无后端时立即出声，
        # 绝不静默降级成空成功（t55/t56 教训）。
        self.enable_llm_judge = bool(require_bool("quality.enable_llm_judge", enable_llm_judge))
        checked_weight = require_ratio("quality.judge_weight", judge_weight)
        self.judge_weight = 0.2 if checked_weight is None else checked_weight
        checked_tolerance = require_ratio("quality.judge_swap_tolerance", judge_swap_tolerance)
        self.judge_swap_tolerance = 0.15 if checked_tolerance is None else checked_tolerance
        self.judge_backend = judge_backend
        if self.enable_llm_judge and self.judge_backend is None:
            raise ModelNotConfiguredError("LLM-as-judge 已启用但未提供判分后端，拒绝静默空成功")

        # T385：可选审计轨迹。默认关闭 ⇒ 不建目录、不写文件、不变返回值。
        # 去重表按进程有界（见 _AUDIT_DEDUPE_MAX）；写盘只在显式开启时发生。
        self.audit_log_path = audit_log_path
        self._audit_keys: "OrderedDict[str, None]" = OrderedDict()
        self._audit_lock = threading.Lock()
        
        self._model = None
        self._cross_encoder = None
        # 两份参照集缓存都用「上一轮真正缓存的那一段列表」本身作失效判据，
        # 不做内容指纹——理由见 :meth:`_calculate_diversity`；行范数是 embeddings 的纯函数，不另设判据，只随那一次编码同处刷新（A327 / L246）。三份参照属性与批量编码缓存的「判据 → 刷新 → 读取」由 `self._cache_lock` 罩在同一临界区里，理由与实测读数见 A364 / L279。
        self._existing_embeddings, self._existing_norms, self._embedding_cache, self._cache_lock = [], [], {}, threading.Lock()  # 参照缓存 + 批量编码 FIFO；`_cache_lock` 罩住它们全部的「判据 → 刷新 → 读取」（A364 / L279）
        self._existing_texts: List[str] = []  # 向量侧缓存对应的参照切片
        # n-gram 侧的参照集缓存**独立于向量侧**：两份缓存装的是同一段文本的不同
        # 表示，共用一份判据的话，`_model` 一旦变化（测试与降级路径都会）就会让
        # 一边认定「缓存有效」而另一边根本没填。
        self._existing_ngrams: List[frozenset] = []
        self._existing_ngram_texts: List[str] = []
    
    def _load_models(self):
        """延迟加载模型（使用共享实例）"""
        if self._model is None:
            self._model = model_manager.get_sentence_model()
        
        if self._cross_encoder is None:
            try:
                from sentence_transformers import CrossEncoder
                self._cross_encoder = CrossEncoder('cross-encoder/ms-marco-MiniLM-L-6-v2', local_files_only=not model_download_allowed())
                logger.info("加载 cross-encoder 模型成功")
            except Exception:
                logger.warning("cross-encoder 未安装或加载失败，使用简化评分")
                self._cross_encoder = "fallback"
    
    def _ngram_similarity(self, text1: str, text2: str, n: int = _NGRAM_SIZE) -> float:
        """基于 n-gram 的相似度计算（fallback 方法）

        Args:
            text1: 文本 1
            text2: 文本 2
            n: n-gram 大小

        Returns:
            相似度分数 (0-1)
        """
        return _jaccard(_char_ngrams(text1, n), _char_ngrams(text2, n))

    def _calculate_semantic_similarity(self, text1: str, text2: str) -> float:
        """计算语义相似度
        
        Args:
            text1: 文本 1
            text2: 文本 2
        
        Returns:
            相似度分数 (0-1)
        """
        if self._model == "fallback":
            return _fallback_semantic_similarity(text1, text2)
        
        embeddings = self._model.encode([text1, text2])
        similarity = np.dot(embeddings[0], embeddings[1]) / (
            np.linalg.norm(embeddings[0]) * np.linalg.norm(embeddings[1])
        )
        return float(max(0.0, min(1.0, similarity)))
    
    def _calculate_relevance(self, question: str, answer: str) -> float:
        """计算回答相关性
        
        Args:
            question: 问题
            answer: 回答
        
        Returns:
            相关性分数 (0-1)
        """
        if self._cross_encoder == "fallback":
            # 使用 n-gram 相似度
            return _fallback_relevance(question, answer)
        
        score = self._cross_encoder.predict([(question, answer)])
        # 归一化到 0-1
        return float(max(0.0, min(1.0, (score + 1) / 2)))
    
    def _calculate_diversity(self, text: str, existing_texts: List[str],
                             text_embedding: Optional[np.ndarray] = None) -> float:
        """计算多样性 - 优化版
        
        Args:
            text: 当前文本
            existing_texts: 已有文本列表
            text_embedding: 当前文本的向量。调用方若已批量编码过则传入，
                避免对同一条文本重复编码（为 None 时本方法自行编码）
        
        Returns:
            多样性分数 (0-1)
        """
        if not existing_texts:
            return 1.0
        
        if self._model == "fallback":
            # fallback: 使用 n-gram 相似度
            #
            # 参照集的 n-gram 集合整批只算一次。原实现每条候选都把它比的那
            # 30 条参照文本重新切成 bigram：真实 1500 条 × 参照窗 100 实测
            # `_ngram_similarity` 调 46500 次（每条 31 次）、`get_ngrams` 建
            # 93000 个集合（每条 62 个，其中参照侧 30 个是纯重复），
            # 234 万次解释器迭代占了整条 `batch_score` 的 78%。
            # 失效判据是「上一轮缓存的那一段列表」与本轮切片逐元素相等。
            # 早期版本比的是 md5("|".join(切片[:100]))，两处不忠实：
            # ①分隔符非单射——`["a", "b"]` 与 `["a|b"]` 拼出同一个串，于是
            #   参照集换了内容还会命中旧缓存（实测多样性虚高 0.565）；
            # ②只覆盖前 100 条——`diversity_sample_size > 100` 时第 101 条起
            #   无论怎么变都不失效（实测虚高 0.837）。
            # 顺带还便宜：真实语料 30 条参照切片，md5 那套 32.7 µs/次（每条候选
            # 付一次），列表相等 0.042 µs/次。
            # 两份缓存**用独立的属性**，理由见 `__init__`。
            with self._cache_lock:
                sample_texts = existing_texts[:self.diversity_sample_size]
                if sample_texts != self._existing_ngram_texts:
                    self._existing_ngrams = [_char_ngrams(text) for text in sample_texts]
                    self._existing_ngram_texts = sample_texts
                candidate = _char_ngrams(text)
                max_sim = 0.0
                for ref_ngrams in self._existing_ngrams:
                    sim = _jaccard(candidate, ref_ngrams)
                    max_sim = max(max_sim, sim)
                return float(max(0.0, 1.0 - max_sim))

        # 编码当前文本（调用方已编码时直接复用）
        if text_embedding is None:
            text_embedding = self._model.encode([text])[0]
        
        # 使用缓存的 embeddings
        # 失效判据必须精确等于「被缓存的东西」：这里缓存的是
        # `existing_texts[:diversity_sample_size]` 那一段的向量，所以就直接拿
        # 那一段列表本身作判据（同一口径的来龙去脉见上面的 fallback 分支）。
        with self._cache_lock:
            sample_texts = existing_texts[:self.diversity_sample_size]
            if sample_texts != self._existing_texts:
                # 需要重新计算
                # 入口 :181 已保证 existing_texts 非空、diversity_sample_size 判据最低 1，
                # sample_texts 恒非空，原恒真守卫已在 L126 删除（偏支 222->230 随之消失）
                self._existing_embeddings = self._model.encode(
                    sample_texts, show_progress_bar=False, batch_size=32
                )
                # 行范数与向量同批刷新：逐条候选重算这份 sample_size×dim 的平方和，n=4000 实测占全程 5.1%~13.5%（A327 / L246，现量见账）
                self._existing_norms = np.linalg.norm(self._existing_embeddings, axis=1)
                self._existing_texts = sample_texts
            
            if len(self._existing_embeddings) == 0:
                return 1.0
            
            # 计算与所有已有文本的最大相似度
            similarities = np.dot(self._existing_embeddings, text_embedding) / (
                self._existing_norms * np.linalg.norm(text_embedding)
            )
            max_similarity = float(np.max(similarities))
        
        # 多样性 = 1 - 最大相似度
        return float(max(0.0, 1.0 - max_similarity))
    
    def reset_cache(self):
        """重置缓存"""
        with self._cache_lock:
            self._existing_embeddings, self._existing_norms = [], []
            self._existing_texts = []
            self._existing_ngrams = []
            self._existing_ngram_texts = []
    
    def effective_weights(self, include_semantic: bool) -> List[float]:
        """计算实际生效的权重

        语义维度不可用时，其权重按比例分摊到其余维度，保证权重和仍为 1.0，
        使总分继续落在 [0, 1] 区间，可与 threshold 直接比较。

        Args:
            include_semantic: 语义维度是否参与评分

        Returns:
            长度为 3 的权重列表；跳过语义时首元素为 0.0
        """
        if include_semantic:
            return list(self.weights)

        remaining = self.weights[1] + self.weights[2]
        if remaining <= 0:
            # 退化情形：相关性与多样性权重均为 0，无从重归一化
            return [0.0, 0.5, 0.5]
        scale = 1.0 / remaining
        return [0.0, self.weights[1] * scale, self.weights[2] * scale]

    def _audit_key(self, original: str, generated: str, output: str,
                   include_semantic: bool):
        """审计键：输入内容哈希 + 影响分数的配置，返回 (输入 sha256, 审计键)。

        输入部分用规范 JSON 而不是分隔符拼接：拼接不是单射
        （`["a", "b\\x00c"]` 与 `["a\\x00b", "c"]` 会撞），本仓在嵌入缓存那里
        已实测过同形。配置进键是为了「同输入、不同 judge 口径」不被误去重。
        """
        payload = json.dumps(
            [original, generated, output, bool(include_semantic)],
            ensure_ascii=False, sort_keys=True,
        )
        input_sha256 = hashlib.sha256(payload.encode("utf-8")).hexdigest()
        key = hashlib.sha256(
            f"{input_sha256}|{QUALITY_SCORER_VERSION}|{self.enable_llm_judge}|"
            f"{self.judge_weight}|{self.threshold}".encode("utf-8")
        ).hexdigest()
        return input_sha256, key

    def _audit(self, original: str, generated: str, output: str,
               include_semantic: bool,
               score: Optional[QualityScore] = None,
               error: Optional[str] = None) -> None:
        """写一条审计记录（T385）

        三条约定的边界：
        - 默认关闭（audit_log_path 为 None）⇒ 直接返回，零行为变化；
        - 去重表只在**本进程**有界保留（_AUDIT_DEDUPE_MAX），同键不重复膨胀；
          跨进程的重复由记录里的 key 交给消费者去重；
        - 写入失败只警告，绝不把一次成功的评分变成失败（审计是旁路）。
        """
        if not self.audit_log_path:
            return
        input_sha256, key = self._audit_key(original, generated, output, include_semantic)
        record = {
            "timestamp": datetime.now(timezone.utc).isoformat(),
            "scorer_version": QUALITY_SCORER_VERSION,
            "key": key,
            "input_sha256": input_sha256,
            "include_semantic": bool(include_semantic),
            "ok": error is None,
            "threshold": float(self.threshold),
            "judge_enabled": bool(self.enable_llm_judge),
            "judge_weight": float(self.judge_weight),
        }
        if score is not None:
            record.update({
                "semantic_similarity": float(score.semantic_similarity),
                "relevance": float(score.relevance),
                "diversity": float(score.diversity),
                "total_score": float(score.total_score),
                "passed": bool(score.passed),
                "judge_score": score.judge_score,
                "judge_reliable": score.judge_reliable,
                "judge_evaluated": bool(score.judge_evaluated),
            })
        if error is not None:
            record["error"] = error

        with self._audit_lock:
            if key in self._audit_keys:
                return
            try:
                path = Path(self.audit_log_path)
                path.parent.mkdir(parents=True, exist_ok=True)
                with open(path, "a", encoding="utf-8") as handle:
                    handle.write(json.dumps(record, ensure_ascii=False, sort_keys=True) + "\n")
            except OSError as exc:
                logger.warning("质量审计写入失败（不影响评分）: %s", exc)
                return
            self._audit_keys[key] = None
            while len(self._audit_keys) > _AUDIT_DEDUPE_MAX:
                self._audit_keys.popitem(last=False)

    def _judge_pair_audited(self, original: str, generated: str, output: str,
                            include_semantic: bool):
        """跑 judge，坏响应也留审计：失败要如实记录，不能只抛异常。"""
        try:
            return self._judge_pair(generated, output)
        except QualityError as exc:
            self._audit(original, generated, output, include_semantic, error=str(exc))
            raise

    def _parse_judge_score(self, response: str) -> float:
        """从 judge 响应里解析 0-1 标量；解析失败明确报错，绝不静默回落到 0。"""
        match = _JUDGE_SCORE_PATTERN.search(response)
        if match is None:
            raise QualityError("LLM-as-judge 响应中无可解析的分数")
        score = float(match.group(1))
        if not 0.0 <= score <= 1.0:
            raise QualityError(f"LLM-as-judge 分数越界: {score}")
        return score

    def _judge_pair(self, question: str, answer: str):
        """位置交换一致性判分：正向 + 交换各一次，返回 (正向分数, 是否可靠)。

        两次差值超过 judge_swap_tolerance 即判不可靠：该条 judge 分数只作记录，
        不混入总分，以免不稳定的判分污染 passed 判定。
        """
        prompt = (
            "请作为质量评审员判断回答是否高质量地回答了问题，"
            "只输出一个 0 到 1 之间的分数，随后用一句话说明理由。\n"
            f"问题：{question}\n回答：{answer}"
        )
        swapped = (
            "请作为质量评审员判断回答是否高质量地回答了问题，"
            "只输出一个 0 到 1 之间的分数，随后用一句话说明理由。\n"
            f"问题：{answer}\n回答：{question}"
        )
        first = self._parse_judge_score(self.judge_backend.generate(prompt))
        second = self._parse_judge_score(self.judge_backend.generate(swapped))
        return first, abs(first - second) <= self.judge_swap_tolerance

    def score(self, 
              original: str, 
              generated: str, 
              output: str,
              existing_generated: Optional[List[str]] = None,
              include_semantic: bool = True) -> QualityScore:
        """计算质量评分
        
        Args:
            original: 原始种子问题
            generated: 生成的问题
            output: 对应的回答
            existing_generated: 已生成的问题列表（用于多样性计算）
            include_semantic: 是否计算语义相似度维度。无法提供原始种子问题时传 False，
                该维度将被跳过，权重在剩余维度上重归一化。
        
        Returns:
            QualityScore 实例
        """
        self._load_models()
        
        weights = self.effective_weights(include_semantic)
        
        semantic_sim = (
            self._calculate_semantic_similarity(original, generated)
            if include_semantic else 0.0
        )
        relevance = self._calculate_relevance(generated, output)
        diversity = self._calculate_diversity(generated, existing_generated or [])
        
        total_score = (
            weights[0] * semantic_sim +
            weights[1] * relevance +
            weights[2] * diversity
        )

        judge_score, judge_reliable, judge_evaluated = None, None, False
        if self.enable_llm_judge:
            judge_score, judge_reliable = self._judge_pair_audited(
                original, generated, output, include_semantic)
            judge_evaluated = True
            if judge_reliable:
                total_score = (
                    (1.0 - self.judge_weight) * total_score +
                    self.judge_weight * judge_score
                )
        
        result = QualityScore(
            semantic_similarity=semantic_sim,
            relevance=relevance,
            diversity=diversity,
            total_score=total_score,
            passed=bool(total_score >= self.threshold),
            semantic_evaluated=include_semantic,
            judge_score=judge_score,
            judge_reliable=judge_reliable,
            judge_evaluated=judge_evaluated,
        )
        self._audit(original, generated, output, include_semantic, score=result)
        return result
    
    def batch_score(self, 
                    items: List[Dict],
                    existing_generated: Optional[List[str]] = None,
                    include_semantic: bool = True) -> List[QualityScore]:
        """批量计算质量评分 - 优化版
        
        Args:
            items: 数据列表，每项包含 original, generated, output 字段
            existing_generated: 已生成的问题列表
            include_semantic: 是否计算语义相似度维度。为 False 时跳过语义相似度计算
                （同时省去一次批量编码），权重在相关性与多样性上重归一化。
                对已落盘的数据集做离线评估时应传 False——此时不存在原始种子问题，
                若把 instruction 同时当作 original 与 generated，语义相似度会恒为 1.0，
                使总分虚高。
        
        Returns:
            评分结果列表
        """
        self._load_models()
        
        if not items:
            return []
        
        weights = self.effective_weights(include_semantic)
        
        # 提取文本
        originals = [item.get("original", "") for item in require_item_text(items, "original", "generated", "output")]
        generateds = [item.get("generated", "") for item in items]
        outputs = [item.get("output", "") for item in items]
        
        # 批量编码优化：缓存已编码文本（避免重复计算相同文本嵌入），驻留上限见下面的有界 FIFO
        # `_embedding_cache` 改由 `__init__` 建好：改前这里是 `self._embedding_cache = getattr(self, "_embedding_cache", {})`，并发首调时两只线程各造一枚空字典再赋回，后赋那一只把前一只已插入的批次整份顶掉（A364 / L279 附带的一格）
        
        def cached_encode(texts, batch_key):
            # 缓存键就是「被缓存的那份输入」本身（batch_key + 元组化的文本列表），不做内容指纹：
            # ①指纹不忠实——原实现用 md5("\x00".join(texts))，`["a", "b\x00c"]` 与 `["a\x00b", "c"]`
            #   拼出同一个串，等长时新批次会静默拿到旧批次的向量（实测语义分 0.7189/0.8174，
            #   真值 0.8104/0.8486），变长时直接 IndexError；
            # ②更便宜——1500 条真实文本 join+md5 是 646 µs/查，元组键 4.3 µs；它多持的那份指针
            #   数组（约 12 KB）相对所保护的整批向量（float32×1500×模型维度，数 MB 级）可忽略。
            cache_key = (batch_key, tuple(texts))
            if cache_key in self._embedding_cache:
                return self._embedding_cache[cache_key]
            embeddings = self._model.encode(texts, show_progress_bar=False, batch_size=32)
            # 有界 FIFO（A334 / L247）：一次 batch_score 最多插 orig/gen 两个键，上限 2 就等于
            # 「只留最近一批」；不设界则逐 chunk 的流式调用会把历史批次向量一直挂在实例上。
            # 淘汰与插入罩进同一临界区（A364 / L279）：改前两处写分居 `self._cache_lock` 之外，
            # 两只线程各自看过 `len()>=2` 再取同一枚最老键时，后落盘那一只 `pop` 当场 KeyError。
            with self._cache_lock:
                while len(self._embedding_cache) >= 2:
                    self._embedding_cache.pop(next(iter(self._embedding_cache)))
                self._embedding_cache[cache_key] = embeddings
            return embeddings

        # 生成文本的批量编码是「语义相似度」与「多样性」共用的输入。
        # 这里惰性求值：只有真正需要向量时才编码，且整批只编一次。
        # 原实现在 _calculate_diversity 内对每条文本单独编码，同一条文本
        # 在语义维度已批量编码过之后又被单条编码一次。
        generated_embeddings = None

        def get_generated_embeddings():
            nonlocal generated_embeddings
            if generated_embeddings is None:
                generated_embeddings = cached_encode(generateds, "gen")
            return generated_embeddings
        
        # 计算语义相似度（仅在需要时编码，跳过时省去两次批量编码）
        if not include_semantic:
            semantic_sims = np.zeros(len(items))
        elif self._model != "fallback":
            original_embeddings = cached_encode(originals, "orig")
            generated_embeddings = get_generated_embeddings()
            
            # 计算语义相似度
            semantic_sims = np.array([
                np.dot(original_embeddings[i], generated_embeddings[i]) / (
                    np.linalg.norm(original_embeddings[i]) * np.linalg.norm(generated_embeddings[i])
                )
                for i in range(len(items))
            ])
            semantic_sims = np.clip(semantic_sims, 0, 1)
        else:
            semantic_sims = np.array([
                _fallback_semantic_similarity(orig, gen)
                for orig, gen in zip(originals, generateds)
            ])
        
        # 计算回答相关性
        if self._cross_encoder != "fallback":
            pairs = [(gen, out) for gen, out in zip(generateds, outputs)]
            relevance_scores = self._cross_encoder.predict(pairs)
            relevance_scores = np.clip((relevance_scores + 1) / 2, 0, 1)
        else:
            relevance_scores = np.array([
                _fallback_relevance(gen, out)
                for gen, out in zip(generateds, outputs)
            ])
        
        # 计算多样性（逐步更新）
        existing = list(existing_generated) if existing_generated else []
        diversity_scores = []
        
        for i, gen in enumerate(generateds):
            # 仅在多样性真正需要向量时才取：existing 为空时它会提前返回 1.0，
            # 此时不该为此触发一次批量编码。
            text_embedding = None
            if existing and self._model != "fallback":
                text_embedding = get_generated_embeddings()[i]
            diversity = self._calculate_diversity(gen, existing, text_embedding)
            diversity_scores.append(diversity)
            # 只有质量达标的样本才进入多样性参照集，避免劣质样本污染基线。
            # 语义维度被跳过时它恒为 0，若仍用它作门槛则参照集永不增长、
            # 多样性会退化成恒 1.0，因此改用当前可用的质量维度（相关性）把关。
            gate = semantic_sims[i] if include_semantic else relevance_scores[i]
            if gate >= self.threshold:
                existing.append(gen)
        
        diversity_scores = np.array(diversity_scores)
        
        # 计算总分
        total_scores = (
            weights[0] * semantic_sims +
            weights[1] * relevance_scores +
            weights[2] * diversity_scores
        )
        
        # 构建结果
        scores = []
        for i in range(len(items)):
            judge_score, judge_reliable, judge_evaluated = None, None, False
            if self.enable_llm_judge:
                judge_score, judge_reliable = self._judge_pair_audited(
                    originals[i], generateds[i], outputs[i], include_semantic)
                judge_evaluated = True
                if judge_reliable:
                    total_scores[i] = (
                        (1.0 - self.judge_weight) * total_scores[i] +
                        self.judge_weight * judge_score
                    )
            entry = QualityScore(
                semantic_similarity=float(semantic_sims[i]),
                relevance=float(relevance_scores[i]),
                diversity=float(diversity_scores[i]),
                total_score=float(total_scores[i]),
                passed=bool(total_scores[i] >= self.threshold),
                semantic_evaluated=include_semantic,
                judge_score=judge_score,
                judge_reliable=judge_reliable,
                judge_evaluated=judge_evaluated,
            )
            self._audit(originals[i], generateds[i], outputs[i], include_semantic, score=entry)
            scores.append(entry)
        
        return scores
    
    def filter_by_quality(self, 
                          items: List[Dict],
                          existing_generated: Optional[List[str]] = None) -> List[Dict]:
        """根据质量过滤数据
        
        Args:
            items: 数据列表
            existing_generated: 已生成的问题列表
        
        Returns:
            过滤后的数据列表
        """
        scores = self.batch_score(items, existing_generated)
        
        filtered = []
        for item, score in zip(items, scores):
            if score.passed:
                filtered.append(item)
            else:
                logger.debug(f"过滤低质量样本: {score.total_score:.3f} < {self.threshold}")
        
        return _ScoredFilterList(filtered, scores)
    
    def generate_report(self, 
                       items: List[Dict],
                       existing_generated: Optional[List[str]] = None) -> Dict:
        """生成质量报告
        
        Args:
            items: 数据列表
            existing_generated: 已生成的问题列表
        
        Returns:
            质量报告字典
        """
        scores = self.batch_score(items, existing_generated)
        
        total_scores = [s.total_score for s in scores]
        semantic_scores = [s.semantic_similarity for s in scores]
        relevance_scores = [s.relevance for s in scores]
        diversity_scores = [s.diversity for s in scores]
        passed_count = sum(1 for s in scores if s.passed)
        
        return {
            "total_samples": len(items),
            "passed_samples": passed_count,
            "filtered_samples": len(items) - passed_count,
            "pass_rate": passed_count / len(items) if items else 0,
            "total_score": {
                "mean": float(np.mean(total_scores)) if total_scores else 0,
                "std": float(np.std(total_scores)) if total_scores else 0,
                "min": float(np.min(total_scores)) if total_scores else 0,
                "max": float(np.max(total_scores)) if total_scores else 0,
            },
            "semantic_similarity": {
                "mean": float(np.mean(semantic_scores)) if semantic_scores else 0,
                "std": float(np.std(semantic_scores)) if semantic_scores else 0,
            },
            "relevance": {
                "mean": float(np.mean(relevance_scores)) if relevance_scores else 0,
                "std": float(np.std(relevance_scores)) if relevance_scores else 0,
            },
            "diversity": {
                "mean": float(np.mean(diversity_scores)) if diversity_scores else 0,
                "std": float(np.std(diversity_scores)) if diversity_scores else 0,
            },
            "threshold": self.threshold,
            "weights": self.weights
        }

    @property
    def semantic_fallback(self) -> bool:
        """语义相似度维度当前是否退化为 n-gram 近似

        结论只对**已加载**的槽位成立：`_model is None`（还没跑过
        `_load_models`）时按「未退化」返回，不猜。
        """
        return self._model == "fallback"

    @property
    def relevance_fallback(self) -> bool:
        """回答相关性维度当前是否退化为 n-gram 近似（未加载时同上，不猜）"""
        return self._cross_encoder == "fallback"

    def degradation(self) -> Dict[str, bool]:
        """各评分维度是否退化为 n-gram 近似

        Returns:
            `{维度名: 是否退化}`。维度名与 `generate_report` 的指标键
            （`semantic_similarity` / `relevance`）一致，报告可直接引用，
            不必再维护第二套名字。
        """
        return {
            "semantic_similarity": self.semantic_fallback,
            "relevance": self.relevance_fallback,
        }


def build_offline_scoring_items(items: List[Dict]) -> List[Dict]:
    """为已落盘数据集构造评分输入（#667）

    离线数据集只有 instruction / output，没有原始种子问题；若把 instruction
    同时填入 original 与 generated，语义相似度会恒为 1.0，虚高总分并放过
    与问题完全无关的回答。这里只构造 generated / output，由调用方配合
    ``include_semantic=False`` 跳过语义维度。
    """
    return [
        {"generated": item.get("instruction", ""), "output": item.get("output", "")}
        for item in items
    ]


def score_offline_items(scorer: Any, items: List[Dict]) -> List[QualityScore]:
    """离线评分统一入口：按评分器契约跳过语义维度（#667）

    对不支持 ``include_semantic`` 关键字的窄签名测试替身退化为仅传评分输入，
    避免破坏外部 stub；生产 ``QualityScorer`` 一定会走到跳过语义的分支。
    """
    scoring_items = build_offline_scoring_items(items)
    params = inspect.signature(scorer.batch_score).parameters
    accepts_flag = "include_semantic" in params or any(
        p.kind == inspect.Parameter.VAR_KEYWORD for p in params.values()
    )
    if accepts_flag:
        return scorer.batch_score(scoring_items, include_semantic=False)
    return scorer.batch_score(scoring_items)


# ---------------------------------------------------------------------------
# fallback（无 sentence-transformers / cross-encoder）时的确定性近似评分
#
# 没有模型时，语义相似度与回答相关性都退化为整串字符 bigram 的 Jaccard：
# 它要求两段文本长度接近、字面高度重合。真实的中文增强结果几乎必然被判负
# （例如原问题「如何申请入住」、变体「请问怎么申请入住呢」、回答「您可以通过
# App 提交入住申请，审核通过后办理入住。」：旧口径 semantic=0.30、
# relevance=0.067、total=0.417 < 0.6，好变体被质量闸全部滤光，产物为空）。
#
# 这里改为两个可解释的确定性近似，只在 fallback 分支使用；模型路径与多样性
# 维度（仍用 `_ngram_similarity` 的 bigram Jaccard）都不受影响：
# - 语义相似度：先去掉疑问词/代词/语气词等不承载主题的停用短语，再把剩余内容
#   切成「内容单元」（单个汉字 + 英文/数字词），对单元集合与相邻内容 bigram
#   分别算对称 Dice 后加权平均。同义改写不再被长度差拖垮，无关文本仍接近 0。
# - 回答相关性：问题内容单元被回答覆盖的比例，与问题内容 bigram 被回答覆盖的
#   比例取平均。回答很长时不再因为「分母变大」而被稀释成接近 0。
# ---------------------------------------------------------------------------

#: 停用短语：疑问词、代词、语气助词等不承载「在问什么」的成分。
#: 长词在前，避免「怎么样」先被「怎么」切碎；只收中文短语，英文停用词在
#: `_content_units` 里按整词过滤。
_FALLBACK_STOP_PHRASES = tuple(sorted((
    "可不可以", "能不能", "为什么", "有没有", "是不是", "怎么样", "请问", "怎么",
    "怎样", "如何", "为何", "什么", "哪些", "哪个", "哪里", "哪儿", "多少", "是否",
    "能否", "我们", "你们", "他们", "这个", "那个", "这些", "那些", "一下", "帮我",
    "吗", "呢", "吧", "啊", "呀", "嘛", "哦",
), key=len, reverse=True))

#: 英文停用词（整词匹配）
_FALLBACK_STOP_WORDS = frozenset({
    "a", "an", "the", "is", "are", "was", "were", "be", "am", "do", "does", "did",
    "can", "could", "should", "would", "will", "what", "how", "why", "when", "where",
    "which", "who", "whom", "whose", "i", "you", "we", "they", "he", "she", "it",
    "me", "my", "your", "our", "their", "his", "her", "its", "this", "that", "these",
    "those", "to", "of", "in", "on", "for", "and", "or", "but", "with", "about",
    "from", "by", "at", "as", "please",
})

#: 内容单元：连续英文/数字词，或单个汉字（标点与空白自然被丢弃）
_FALLBACK_UNIT_PATTERN = re.compile(r"[a-z0-9]+|[\u4e00-\u9fff]")
#: 连续片段：连续汉字串，或连续英文/数字词（用于取相邻 bigram）
_FALLBACK_RUN_PATTERN = re.compile(r"[a-z0-9]+|[\u4e00-\u9fff]+")


def _strip_fallback_stop_phrases(text: str) -> str:
    """小写化并去掉中文停用短语（替换成空格，切断相邻内容单元）"""
    lowered = text.lower()
    for phrase in _FALLBACK_STOP_PHRASES:
        if phrase in lowered:
            lowered = lowered.replace(phrase, " ")
    return lowered


def _content_units(text: str) -> List[str]:
    """内容单元列表（保留重复，集合比较由调用方做）"""
    cleaned = _strip_fallback_stop_phrases(text)
    units: List[str] = []
    for match in _FALLBACK_UNIT_PATTERN.finditer(cleaned):
        token = match.group(0)
        if token.isascii() and token in _FALLBACK_STOP_WORDS:
            continue
        units.append(token)
    return units


def _content_bigrams(text: str) -> frozenset:
    """内容 bigram 集合：连续汉字串里相邻两字组成的二元组

    停用短语先被替换成空格，因此不会跨过被删掉的词拼出原文里不存在的组合；
    英文/数字按整词参与单元覆盖率，不在这里切 bigram。
    """
    cleaned = _strip_fallback_stop_phrases(text)
    bigrams = set()
    for match in _FALLBACK_RUN_PATTERN.finditer(cleaned):
        run = match.group(0)
        if run.isascii():
            continue
        for index in range(len(run) - 1):
            bigrams.add(run[index:index + 2])
    return frozenset(bigrams)


def _dice_sets(left, right) -> float:
    """对称 Dice 系数：2|A∩B| / (|A|+|B|)，任一侧为空返回 0"""
    if not left or not right:
        return 0.0
    total = len(left) + len(right)
    return 2.0 * len(left & right) / total if total else 0.0


def _fallback_semantic_similarity(text1: str, text2: str) -> float:
    """无 embedding 模型时的语义相似度近似（内容单元 Dice + 内容 bigram Dice）"""
    if text1 == text2:
        return 1.0 if _char_ngrams(text1) else 0.0
    units1, units2 = set(_content_units(text1)), set(_content_units(text2))
    if not units1 or not units2:
        # 空串或全停用词：退回原 bigram Jaccard，保持「相同为 1、空串为 0」的口径
        return _jaccard(_char_ngrams(text1), _char_ngrams(text2))
    unit_dice = _dice_sets(units1, units2)
    bigrams1, bigrams2 = _content_bigrams(text1), _content_bigrams(text2)
    if bigrams1 and bigrams2:
        return 0.4 * unit_dice + 0.6 * _dice_sets(bigrams1, bigrams2)
    return unit_dice


def _fallback_relevance(question: str, answer: str) -> float:
    """无 cross-encoder 时的回答相关性近似（问题内容单元与 bigram 的覆盖率）"""
    if question == answer:
        return 1.0 if _char_ngrams(question) else 0.0
    q_units = _content_units(question)
    answer_units = set(_content_units(answer))
    if not q_units or not answer_units:
        return _jaccard(_char_ngrams(question), _char_ngrams(answer))
    q_set = set(q_units)
    shared_units = q_set & answer_units
    coverage = len(shared_units) / len(q_set)
    q_bigrams = _content_bigrams(question)
    bigram_coverage = 0.0
    if q_bigrams:
        answer_bigrams = _content_bigrams(answer)
        bigram_coverage = len(q_bigrams & answer_bigrams) / len(q_bigrams)
    score = coverage if not q_bigrams else 0.5 * coverage + 0.5 * bigram_coverage
    # 无 cross-encoder 时，短中文问答常常只共享一个主题锚点字
    # （「租期最短多久？」↔「一个月起租」仅共享「租」），覆盖率与 bigram
    # 覆盖率都会把同主题回答低估成无关。只要命中至少一个主题内容单元或
    # 内容 bigram，就给一个保守的相关性下限；完全不命中主题词的回答仍为 0。
    if shared_units or bigram_coverage > 0:
        score = max(score, 0.35)
    return score


class _ScoredFilterList(list):
    """`filter_by_quality` 的返回列表：附带本批评分供进度均值读取。

    列表子类对既有调用方透明（`len` / 迭代 / 相等比较 / JSON 序列化都按
    list），只有需要评分的调用方读 `scores`。
    """

    __slots__ = ("scores",)

    def __init__(self, iterable, scores):
        super().__init__(iterable)
        self.scores = scores
