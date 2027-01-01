# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""AI 训练数据增强主流程 - 优化版"""

import json
import logging
import os
import time
import hashlib
import threading
import copy
from typing import List, Dict, Optional, Callable
from pathlib import Path

from .atomic_write import atomic_write_json
import asyncio
from concurrent.futures import ThreadPoolExecutor, as_completed
from queue import Empty, Queue

from .config import (REQUEST_TIMEOUT_RANGE, AppConfig, load_config,
                     get_model_config)
from .validation import require_count, require_ratio, require_seconds, require_within_dir
from .retry import MAX_RETRY_AFTER
from .models import create_model_backend, extract_json_array
from .exceptions import DataFormatError, DataLoadError, ModelNotConfiguredError
from .quality import QualityScorer
from .dedup import Deduplicator
from .export import Exporter, ExportFormat, NATIVE_FORMATS
from .streaming import _iter_json_array_items, _peek_first_non_space
from .exceptions import DataValidationError
from .checkpoint import CheckpointManager
from .memory_monitor import MemoryMonitor, get_memory_summary
from .versioning import VersionManager
from .sampler import ActiveSampler
# L341/A273：扩展器仍由 augmentor/__init__.py 导出，管道不再构造（理由见卷二 L341）
# L341/A273：追踪器同上；A364 的 run 把手在 SDK 层继续有效
from .visualizer import DataVisualizer
from .semantic import persist_index

logger = logging.getLogger(__name__)

# A365：并行增强里「这一笔的结果」的有界等待秒数。消费侧等到这一步时对应的工作
# 函数已经结束（`as_completed` 只交付完成的 future），所以信箱要么有货要么永远
# 不会有货——这一格给的是「永远不会有货」那一档的上界，不是单条处理的耗时预算。
RESULT_WAIT_SECONDS = 60


def _iter_export_items(input_file: str):
    """流式读导出输入（t631）：JSON 数组逐条产出，其余形状保持旧口径整份 `json.load`

    数组路径用 strict 模式（截断 / 尾随逗号 / 数组后多余内容都抛
    `DataFormatError`），这里接住后回退到 `json.load`，让错误类型与文案与改前
    **逐字一致**。回退只发生在错误路径上：正常路径的内存上界与文件大小无关。

    Yields:
        输入文件中的每个数据条目
    """
    with open(input_file, 'r', encoding='utf-8') as f:
        first = _peek_first_non_space(f)
        f.seek(0)
        if first == '[':
            try:
                yield from _iter_json_array_items(f, strict=True)
                return
            except DataFormatError:
                # 合法数组不会走到这里；只为复刻 json.load 的异常而重读。
                f.seek(0)
        yield from json.load(f)


class AugmentorPipeline:
    """AI 训练数据增强管道 - 优化版"""
    
    def __init__(self,
                 config: Optional[AppConfig] = None,
                 config_path: Optional[str] = None,
                 response_cache_dir: Optional[str] = None,
                 response_cache_ttl: Optional[float] = None,
                 response_cache_max_bytes: Optional[int] = None):
        """初始化增强管道

        Args:
            config: 应用配置，为 None 时从文件加载
            config_path: 配置文件路径
            response_cache_dir: 模型响应磁盘缓存目录。**默认 None 即不启用**——
                启用意味着把 prompt 与模型响应写入磁盘，属于需要显式选择的行为
            response_cache_ttl: 磁盘缓存生存时间（秒），None 表示不按时间过期
            response_cache_max_bytes: 磁盘缓存容量上限（字节）
        """
        self.config = config or load_config(config_path)
        self._lock = threading.Lock()
        # L206：失败明细的出口。改前它是失败分支里惰性首建的，而**全仓零读者**
        # ——整批里哪些条目失败了、为什么失败，除了 logger.error 之外没有任何
        # 可编程出口，而那段注释明明写着「以便后续分析和重试」。
        self._process_errors: List[Dict] = []
        self._response_cache_dir = response_cache_dir
        self._response_cache_ttl = response_cache_ttl
        self._response_cache_max_bytes = response_cache_max_bytes

        # 初始化组件
        self._init_components()
    
    def _init_components(self):
        """初始化各组件"""
        # 重试与超时旋钮先判后建：下面那个 try/except 的既定语义是「模型没配好就降级」，
        # 配置文件里写坏的 max_retries / retry_delay / max_retry_wait / retry_jitter /
        # request_timeout 若让它去抛，症状会被读成
        # 「后端不可用」，而真实原因是参数越界——所以判据必须在 try 之外。
        require_count("augmentation.max_retries", self.config.augmentation.max_retries)
        require_seconds("augmentation.retry_delay", self.config.augmentation.retry_delay)
        require_seconds("augmentation.max_retry_wait",
                        self.config.augmentation.max_retry_wait,
                        minimum=0.0, maximum=MAX_RETRY_AFTER)
        require_ratio("augmentation.retry_jitter",
                      self.config.augmentation.retry_jitter)
        lo, hi = REQUEST_TIMEOUT_RANGE
        require_seconds("augmentation.request_timeout",
                        self.config.augmentation.request_timeout,
                        minimum=lo, maximum=hi)

        # 模型后端（可选：未配置模型/密钥时降级，避免阻断断点续传等只读能力）
        try:
            model_config = get_model_config(self.config, self.config.default_model)
            self.model_backend = create_model_backend(
                model_config,
                response_cache_dir=self._response_cache_dir,
                response_cache_ttl=self._response_cache_ttl,
                response_cache_max_bytes=self._response_cache_max_bytes,
                default_attempts=self.config.augmentation.max_retries,
                default_retry_delay=self.config.augmentation.retry_delay,
                default_max_retry_wait=self.config.augmentation.max_retry_wait,
                default_retry_jitter=self.config.augmentation.retry_jitter,
                default_request_timeout=self.config.augmentation.request_timeout,
            )
        except Exception as exc:
            logger.warning("模型后端初始化失败，增强功能将不可用：%s", exc)
            self.model_backend = None
        
        # 质量评分器
        self.quality_scorer = QualityScorer(
            threshold=self.config.quality.threshold,
            weights=self.config.quality.weights
        )
        
        # 去重器
        self.deduplicator = Deduplicator(
            threshold=self.config.dedup.threshold
        )
        
        # 导出器
        self.exporter = Exporter(
            default_format=self.config.export.default_format
        )
        
        self.checkpoint_manager = CheckpointManager(
            checkpoint_dir="checkpoints",
            auto_save_interval=self.config.augmentation.auto_save_interval
        )
        

        # 版本管理器
        # A409：`max_versions` 是**保留份数**——自动快照这一路每跑一次增强就落
        # 一份全量副本，而这一族此前没有任何一侧封顶 ⇒ N 次增强在盘上留 N 份
        # 全量。封顶由 `VersionManager` 自己负责（谁建版本谁收旧）。
        # A399：`history_limit` 是**保留条数**——`history.jsonl` 只追加不封顶 ⇒
        # 行数线性放大磁盘与读取耗时。
        self.version_manager = VersionManager(
            storage_dir=self.config.versioning.storage_dir,
            max_versions=self.config.versioning.max_versions,
            history_limit=self.config.versioning.history_limit
        )
        
        # 主动学习选样器
        self.sampler = ActiveSampler()
        
        self.visualizer = DataVisualizer()

    def _seed_context(self, item: Dict) -> Dict:
        """仅保留本条种子的最近几轮历史，不跨样本拼接。"""
        history = item.get("history")
        if not self.config.context.enabled or not history:
            return {}
        if not isinstance(history, list):
            raise DataValidationError("history 必须是对话列表")
        limit = self.config.context.num_turns
        if isinstance(history[0], dict) and "role" in history[0]:
            limit *= 2

        return {"history": history[-limit:]}
    
    @staticmethod
    def build_task_id(input_file: str) -> str:
        """基于输入文件生成稳定的任务 ID
        
        任务 ID 必须跨进程稳定，断点续传才能识别出「同一次任务」。
        使用时间戳会导致每次运行都是新任务，从而永远无法恢复。
        
        Args:
            input_file: 输入文件路径
        
        Returns:
            任务 ID
        """
        resolved = str(Path(input_file).resolve())
        digest = hashlib.md5(resolved.encode('utf-8')).hexdigest()[:12]
        return f"augment_{digest}"
    
    def _variants_prompt(self, item: Dict) -> str:
        """构造「把 instruction 改写成 N 种问法」的提示词。

        同步与异步两支**必须**用同一份提示词：两处各拼一遍，改一处忘另一处
        的症状是「异步档生成的变体风格不一样」，而那不是任何测试会红的东西。
        """
        instruction = item.get("instruction", "")

        # 原 JSON 用 json.dumps 生成而不是手拼字符串字面量：instruction 里带引号或
        # 换行时，手拼的 `"instruction": "{instruction}"` 会把发给模型的 prompt 里的
        # JSON 结构撑破（A109）。
        seed_json = json.dumps([{**self._seed_context(item), "instruction": instruction}], ensure_ascii=False)
        return f"""作为AI领域数据增强专家，你的任务是把原JSON对象中的instruction字段内容在保持相同含义的情况下，扩充为{self.config.augmentation.variants_per_seed}种不同的提问方式，新JSON对象只需包含instruction字段，并将新JSON对象追加到JSON数组里面，注意最终结果只需要JSON数组，不需要任何说明文字，原JSON对象如下：{seed_json}"""

    def _parse_variants(self, response: str, output: str, seed_input: str = "", context=None) -> List[Dict]:
        """把模型响应解析成变体列表（同步/异步共用）。

        # 为什么复用 `extract_json_array`

        仓库里那个提取器已带自测（直接解析 / 代码围栏 / 首个 '[' 到末个 ']'
        的括号切片），而不是「首个字符必须是 [」的手搓判据 —— 后者会让
        ```json 围栏或前置一句说明的正常响应静默变成 0 个变体（A108）。
        它无法解析时抛 `ModelResponseError`，由调用方收成一行 warning。
        """
        variants = extract_json_array(response)
        result = []
        for v in variants[:self.config.augmentation.variants_per_seed]:
            if isinstance(v, dict) and "instruction" in v:
                result.append({
                    **(context or {}), "instruction": v["instruction"],
                    "input": seed_input,
                    "output": output
                })
        return result

    def _generate_variants(self, item: Dict) -> List[Dict]:
        """为单条数据生成变体
        
        Args:
            item: 原始数据
        
        Returns:
            生成的变体列表
        """
        if self.model_backend is None:
            return []

        output = item.get("output", "")
        try:
            response = self.model_backend.generate(self._variants_prompt(item))
            return self._parse_variants(response, output, item.get("input", ""), self._seed_context(item))
        except Exception as e:
            logger.warning(f"生成变体失败: {e}")

        return []

    def _require_model_backend(self):
        """写路径的前置判据：没有模型后端＝本笔失败，而不是空成功。

        `_generate_variants` 对「没配模型」按契约回空列表（只读能力仍要可用），
        但增强是写路径：把它记成成功会让任务显示 3/3「完成」、failed_items 0、
        产物 []，报告里连一条错误都没有。抛进调用方的失败分支才会说真话。
        """
        if self.model_backend is None:
            raise ModelNotConfiguredError(
                "模型后端不可用：未配置可用模型，无法生成增强变体"
            )

    async def _agenerate_variants(self, item: Dict) -> List[Dict]:
        """`_generate_variants` 的异步孪生体。

        **异常语义必须与同步版一字不差**：模型侧的任何失败都被吞成一行 warning +
        空列表。改成"抛给调用方"会让一条坏数据把整批 `gather` 打挂 —— 而
        同步档的行为是「这条没有变体，继续下一条」。

        提示词与解析共用 `_variants_prompt` / `_parse_variants`，两支只差
        `await` 那一格。
        """
        if self.model_backend is None:
            return []

        output = item.get("output", "")
        try:
            response = await self.model_backend.agenerate(self._variants_prompt(item))
            return self._parse_variants(response, output, item.get("input", ""), self._seed_context(item))
        except Exception as e:
            logger.warning(f"生成变体失败（异步）: {e}")

        return []

    def _filter_by_score(self, item: Dict, variants: List[Dict]) -> List[Dict]:
        """逐条打分，只留 `passed` 的变体（同步/异步两支共用）。

        返回值是 `_QualityFilteredVariants`：列表之外还带 `filtered_count`
        （被质量闸挡下的条数），供报告统计用；调用方按普通列表用即可。

        ⚠️ 这里刻意**逐条** `score` 而不是走 `filter_by_quality`：后者会拿
        `existing_generated` 当参照集，而并行档下多个工作线程共用同一个
        scorer 时那会变成锁竞争 —— 流水线的并行路径一直用「不使用已有生成
        文本」的简化口径，别在重构时顺手改回批量版（会改变多样性判定的语义）。
        """
        filtered, scores = [], []
        for v in variants:
            score = self.quality_scorer.score(
                item.get("instruction", ""),
                v.get("instruction", ""),
                v.get("output", "")
            )
            scores.append(getattr(score, "total_score", None))
            if score.passed:
                filtered.append({
                    **self._seed_context(item), "instruction": v.get("instruction", ""),
                    "input": item.get("input", ""),  # 血缘：seed input（无则空串）
                    "output": v.get("output", "")
                })
        return _QualityFilteredVariants(filtered, filtered_count=len(variants) - len(filtered),
            avg_quality_score=_mean_scores(scores))

    def _process_single_item(self, 
                            idx: int, 
                            item: Dict, 
                            use_quality_check: bool,
                            result_queue: Queue,
                            errors: Optional[List[Dict]] = None):
        """处理单条数据（线程安全）
        
        Args:
            idx: 索引
            item: 数据项
            use_quality_check: 是否使用质量检查
            result_queue: 本笔结果的信箱（A365 后由 `augment_dataset` 按条目各建一只；
                直接调用方仍可传任意 `Queue`，本方法只往里 `put` 一次）
            errors: 失败明细的落点。`augment_dataset` 传的是**本批局部清单**（L275）；
                `None` 留给直接调用本方的旧调用方，那时仍落实例属性
        """
        try:
            variants = self._generate_variants(item)

            self._require_model_backend()

            # 质量检查
            if use_quality_check and variants:
                variants = self._filter_by_score(item, variants)
            
            result_queue.put((idx, True, variants))
            
        except Exception as e:
            logger.error(f"处理第 {idx} 条数据失败: {e}")
            # 错误恢复增强：记录详细错误信息以便后续分析和重试。
            # 本方法会由 ThreadPoolExecutor 里多个工作线程同时调用（augment_dataset
            # 的并行路径），而 `_process_errors` 是惰性首用才建的共享 list——
            # 「没有就建」+「append」两步不是原子的，须持锁包住，否则并发下会
            # 重复建 list 丢掉错误记录。__init__ 里的 self._lock 就是为此留的。
            error_info = {
                "index": idx,
                "error_type": type(e).__name__,
                "message": str(e),
                "item_preview": str(item)[:100] if item else ""
            }
            with self._lock:
                # L206：列表在 __init__ 就建好，这里只 append（仍持锁：
                # 多工作线程并发 append 到同一个 list）。
                # L275：落点优先是 `augment_dataset` 传下来的本批清单。改前两个任务
                # 共用这一个 pipeline 实例时都往 `self._process_errors` 写，实测 A 的
                # 报告里 139 笔明细**全部**来自对方。不传才落实例属性。
                (errors if errors is not None else self._process_errors).append(error_info)
            result_queue.put((idx, False, []))

    async def _process_single_item_async(self,
                                         idx: int,
                                         item: Dict,
                                         use_quality_check: bool,
                                         errors: List[Dict]) -> tuple:
        """`_process_single_item` 的异步版：直接返回 `(idx, ok, variants)`。

        # 为什么不用信箱

        同步档用「每条目一只 `Queue`」是因为工作线程的返回值不可靠（A365 的三个
        坑：少投一次就整批挂死、`future` 的返回值没人读、配对靠顺序）。协程里
        `gather` **本身就带返回值且顺序确定**，再套一层信箱只会把那些坑重新引入。

        # 打分为什么丢线程

        `_filter_by_score` 可能走 embedding 编码（CPU/阻塞），放在事件循环里会
        卡住所有并发中的协程 —— 那正好抵消了异步省下来的等待。`to_thread` 把它
        挪出去，并发度仍由外层信号量约束，不会出现线程爆炸。
        """
        try:
            variants = await self._agenerate_variants(item)

            # 与同步版一字不差的失败判据：无模型后端 = 本笔失败，而不是空成功。
            self._require_model_backend()

            if use_quality_check and variants:
                variants = await asyncio.to_thread(self._filter_by_score, item, variants)

            return idx, True, variants
        except Exception as e:
            logger.error(f"处理第 {idx} 条数据失败（异步）: {e}")
            # 事件循环里单线程追加，不需要 self._lock；落点与同步版一致（本批清单）。
            errors.append({
                "index": idx,
                "error_type": type(e).__name__,
                "message": str(e),
                "item_preview": str(item)[:100] if item else ""
            })
            return idx, False, []

    async def _run_batch_async(self,
                               remaining_indices: List[int],
                               items: List[Dict],
                               use_quality_check: bool,
                               errors: List[Dict],
                               concurrency: int,
                               should_cancel: Optional[Callable[[], bool]] = None) -> List[tuple]:
        """并发跑一批，返回**与 `remaining_indices` 同序**的 `(idx, ok, variants)`。

        `gather` 保序 ⇒ 后面的进度与断点按原下标推进，不会出现「结果记到别人名下」。
        信号量约束在飞请求数：它替代的是线程池大小，但等待期间不占线程。
        """
        sem = asyncio.Semaphore(max(1, concurrency))

        async def _one(idx: int) -> Optional[tuple]:
            if should_cancel is not None and should_cancel():
                return None
            async with sem:
                return await self._process_single_item_async(
                    idx, items[idx], use_quality_check, errors
                )

        return [outcome for outcome in await asyncio.gather(
            *(_one(idx) for idx in remaining_indices)
        ) if outcome is not None]

    def _supports_native_async(self) -> bool:
        """当前后端有没有**原生**异步实现（覆写了 `_acall_api`）。

        没有原生实现时 `agenerate` 走 `asyncio.to_thread` —— 语义等价，但每个在飞
        请求仍占一个线程，等于把线程池换了个壳。那种情况下用同步线程池更直白，
        也少一层协程开销，所以这里据实判定而不是"有 agenerate 就算支持"。
        """
        backend = self.model_backend
        if backend is None:
            return False
        from .models.base import ModelBackend

        # `getattr` 而不是直接取属性：测试里常用鸭子类型的替身（只实现
        # `generate` / `agenerate`），直接取属性会 AttributeError。
        impl = getattr(type(backend), "_acall_api", None)
        return impl is not None and impl is not ModelBackend._acall_api

    def _absorb_outcome(self,
                        idx: int,
                        success: bool,
                        variants: List[Dict],
                        *,
                        all_results: List[Dict],
                        existing_generated: List[str],
                        max_existing_window: int,
                        use_checkpoint: bool,
                        ckpt,
                        processed: int,
                        total: int):
        """把一笔结果并入累计。返回 `(existing_generated, processed, filtered_count)`。

        ⚠️ 必须返回 `existing_generated`：滑动窗口那一步是**重新绑定**（切片），
        不是原地改。不返回就会让窗口失效 —— 症状是内存随批数无界增长，而
        任何功能测试都不会红。

        `filtered_count` 是这一笔被质量闸挡下的条数（T199）：由
        `_filter_by_score` 挂在返回列表上，这里只负责把它带到调用方的本批累计里。

        抽出来是因为同步（线程池 + 信箱）与异步（gather）两支都要做这件事，
        而这里恰恰是最容易分叉的地方（断点推进的成功/失败两支必须对称）。
        """
        filtered_count = getattr(variants, "filtered_count", 0) if success else 0
        if success:
            all_results.extend(variants)
            existing_generated.extend([v.get("instruction", "") for v in variants])
            # 滑动窗口，限制内存使用
            if len(existing_generated) > max_existing_window:
                existing_generated = existing_generated[-max_existing_window:]

            if use_checkpoint:
                self.checkpoint_manager.update_progress(idx, True, quality_score=getattr(variants, "avg_quality_score", None), checkpoint=ckpt)

            processed += 1
            if processed % 10 == 0:
                logger.info(f"已处理 {processed}/{total}")
        else:
            if use_checkpoint:
                self.checkpoint_manager.update_progress(idx, False, checkpoint=ckpt)
        return existing_generated, processed, filtered_count

    def _quality_report_fields(self, use_quality_check: bool,
                               filtered_count: int) -> Dict:
        """质量闸的可观测出口（T199）。

        `quality_check` 只说「开没开」，不说「开着的时候丢了多少、这次的分数
        是不是 n-gram 近似」：两维同时 fallback 时它仍是 `true`，用户看到的只是
        「成功但产物变少」。这几个键把那一面补出来，且**不改**既有的
        `quality_check` 语义（新增键，不改旧键）。

        退化结论读的是 scorer 当前**已加载**的槽位（见
        `QualityScorer.degradation`）；质量检查关掉时不做任何推断，
        直接报 `disabled` / 零。

        Args:
            use_quality_check: 本次运行是否开启了质量检查
            filtered_count: 本运行被质量闸挡下的变体条数

        Returns:
            四个新增报告键
        """
        degradation = self.quality_scorer.degradation() if use_quality_check else {}
        degraded_dimensions = sorted(
            name for name, degraded in degradation.items() if degraded
        )
        if not use_quality_check:
            mode = "disabled"
        elif all(degradation.values()):
            # 两维都退化 ⇒ 总分完全由 n-gram 近似构成，必须点名
            mode = "ngram_approximation"
        elif degraded_dimensions:
            mode = "partial_ngram"
        else:
            mode = "model"
        return {
            "quality_filtered_count": filtered_count,
            "quality_degraded": bool(degraded_dimensions),
            "quality_degraded_dimensions": degraded_dimensions,
            "quality_scoring_mode": mode,
        }

    def augment_dataset(self,
                       input_file: str,
                       output_file: str,
                       use_checkpoint: bool = True,
                       use_quality_check: Optional[bool] = None,
                       use_dedup: Optional[bool] = None,
                       use_parallel: bool = True,
                       use_async: bool = False,
                       should_cancel: Optional[Callable[[], bool]] = None) -> Dict:
        """增强整个数据集 - 优化版
        
        Args:
            input_file: 输入文件路径
            output_file: 输出文件路径
            use_checkpoint: 是否使用断点续传；任务 ID 由输入文件路径派生，
                因此对同一输入文件重复运行会跳过已完成的条目并复用已有输出。
                如需从头重跑，先调用 checkpoint_manager.delete_checkpoint(task_id)
            use_quality_check: 是否使用质量检查。`None`（默认）= 调用方没点，
                交给 `config.quality.enabled`；显式 True/False = 调用方点了，配置让位
            use_dedup: 是否使用去重，同上，交给 `config.dedup.enabled`
            use_parallel: 是否使用并行处理
            use_async: 并行档是否走**异步**引擎（默认 False = 原线程池路径）。

                打开后：每个条目的等待（模型 HTTP）不再占线程，并发度由信号量
                约束而不是线程池大小 —— 同样的并发数下线程数从 N 降到 1。
                只有后端**覆写了** `_acall_api`（原生异步）才真的生效；否则
                自动回退线程池并打一条 warning（功能相同，只是不省线程）。

                ⚠️ **输出顺序会变**：线程档用 `as_completed`，落盘顺序是**完成序**
                （哪条先跑完先写，同一输入跑两遍可能不同）；异步档用 `gather`，
                落盘顺序是**提交序**（下标序，可复现）。变体之间本无序，内容逐条
                相同，但"输出文件长什么样"确实变了 —— 需要逐字节复现的场景请用
                异步档，需要与历史输出逐字节比对请保持默认档。

                默认关闭是刻意的：现有测试与调用方都按同步口径 mock `generate`，
                默认切异步会让它们悄悄走到另一条路径上。
        
        Returns:
            处理报告。含 `errors` 键（L206）：本批失败条目的明细清单
            （下标 / 异常类型 / 消息 / 条目预览）；无失败时是空列表。
            报告里的 `quality_check` / `dedup` 是**解析后的**布尔值，不是 `None`
            （L215：加了配置臂之后，报告若回显 `None` 就等于说「这一阶段没定」，
            而实际是定了的——由配置定的）。
        """
        # L215（A138/B5 的 enabled 族第一批：出厂四只 true 键里落在本阶段的三只）：
        # 权威序 调用参数 > 配置键 > 内置默认。`None` 是「调用方没点」的哨兵，
        # 不是「关掉」——所以这两只键接上之后，随包配置（两只都 true）下行为零漂移。
        if use_quality_check is None:
            use_quality_check = self.config.quality.enabled
        if use_dedup is None:
            use_dedup = self.config.dedup.enabled

        # L206：每次运行前清空。改前不清 ⇒ 同一个实例跑第二批时，第一批的
        # 错误记录还留在里面，报告于是混进与本次无关的错。
        # L275：本批明细住在局部清单里，`self._process_errors` 只留作直接调用方
        # （不传 `errors=` 的旧写法）的默认出口。改前「同时跑两批」时这一格是共享的：
        # B 的 start 会把 A 已记录的错抹掉，A 的报告反过来全是 B 的错。
        errors: List[Dict] = []
        ckpt = None
        with self._lock:
            self._process_errors = []

        # 加载输入数据
        with open(input_file, 'r', encoding='utf-8') as f:
            items = json.load(f)
        
        logger.info(f"加载 {len(items)} 条种子数据")
        
        # 生成任务 ID（基于输入文件，保证跨进程稳定以便续传）
        task_id = self.build_task_id(input_file)
        
        # 创建或恢复断点
        # L275：把**本运行自己那一份**断点对象握在手里，之后每一笔进度与收尾都显式
        # 交给它。改前这些调用不带断点，落到 `CheckpointManager._current_checkpoint`
        # 这一格共享环境态上 ⇒ 两个任务同时在跑时，后加载的一方决定所有进度写进谁的
        # 文件（实测 230 笔里 170 笔写错对象）。
        if use_checkpoint:
            ckpt = self.checkpoint_manager.load_checkpoint(task_id)
            if ckpt is None:
                ckpt = self.checkpoint_manager.create_checkpoint(task_id, len(items))
            # A406：传入实际长度用于断点校平
            remaining_indices = self.checkpoint_manager.get_remaining_indices(ckpt, actual_length=len(items))
            skipped = len(items) - len(remaining_indices)
            if skipped > 0:
                logger.info(f"检测到断点，跳过 {skipped} 条已完成数据")
        else:
            remaining_indices = list(range(len(items)))
        
        # 初始化内存监控（集成到增强流程）
        memory_monitor = MemoryMonitor(interval_mb=50)
        memory_monitor.take_snapshot()
        
        # 处理数据
        all_results = []
        existing_generated = []
        max_existing_window = 500  # 滑动窗口大小，限制内存使用
        # T199：本运行被质量闸挡下的条数（只在本方法的局部累计，不落共享实例态）
        quality_filtered = 0
        
        # 续传时载入上一轮已生成的输出，否则会把已完成的结果覆盖为空
        if use_checkpoint and skipped > 0:
            output_path = Path(output_file)
            if output_path.exists():
                with open(output_path, 'r', encoding='utf-8') as f:
                    all_results = json.load(f)
                # 第 51 轮：把上一轮产物回填进多样性参照窗。
                # 此前 existing_generated 恒为空 —— 串行分支的
                # augment_seed → filter_by_quality 拿不到上一轮已生成的
                # instruction，跨运行近重复项通过质量过滤（白花模型调用
                # 并产重复数据）。
                existing_generated = [
                    r.get("instruction", "")
                    for r in all_results[-max_existing_window:]
                ]
                logger.info(f"载入上一轮已生成的 {len(all_results)} 条数据")
            else:
                ckpt, remaining_indices, skipped = self._recover_missing_output(task_id, ckpt, items, remaining_indices, skipped)
        
        # 异步档的准入判定放在分支之前：`use_async=True` 但后端没有原生异步时，
        # 下面会落回线程池那条分支（而不是让 to_thread 把线程池换个壳）。
        async_ok = bool(use_async) and self._supports_native_async()
        if use_async and not async_ok:
            logger.warning(
                "use_async=True 但当前后端没有原生异步实现（未覆写 _acall_api），"
                "已回退线程池：功能相同，但等待期间仍占线程"
            )

        if use_parallel and len(remaining_indices) > 1 and async_ok:
            # 并发度沿用 num_threads 这个旋钮：它就是"同时发多少请求"，
            # 与线程池大小是同一语义，只是现在不再等于线程数。
            #
            # 第 24 轮：异步档不再乘 `available_cores * 2`。
            # 同步线程池档乘 2 是合理的 —— 线程受 CPU 约束；而异步档的
            # 在飞请求**不占线程、不占 CPU**，乘上核心数只会让用户配置
            # 的 num_threads 在 2 核虚机上被静默压到 4，配置形同虚设。
            # 并发上限只由「用户要多少」和「还剩多少条目」决定。
            available_cores = max(1, (os.cpu_count() or 1) - 1)
            concurrency = min(
                self.config.augmentation.num_threads,
                len(remaining_indices)
            )
            logger.info(
                f"异步引擎: 并发 {concurrency}（用户配置: {self.config.augmentation.num_threads}, "
                f"任务: {len(remaining_indices)}；核心数不再参与封顶）"
            )

            # 同步入口与事件循环边界显式分流：已在循环中时不允许嵌套 asyncio.run，
            # 让调用方改用 await augment_async(...)，而不是撞上含糊的运行时错误。
            try:
                asyncio.get_running_loop()
            except RuntimeError:
                pass
            else:
                raise DataValidationError(
                    "augment_dataset 是同步入口，不能在已运行的事件循环中调用；"
                    "请在 async 上下文中改用 await augment_async(...)"
                )
            outcomes = asyncio.run(self._run_batch_async(
                remaining_indices, items, use_quality_check, errors, concurrency,
                should_cancel=should_cancel,
            ))
            processed = 0
            for idx, success, variants in outcomes:
                existing_generated, processed, dropped = self._absorb_outcome(
                    idx, success, variants,
                    all_results=all_results,
                    existing_generated=existing_generated,
                    max_existing_window=max_existing_window,
                    use_checkpoint=use_checkpoint,
                    ckpt=ckpt,
                    processed=processed,
                    total=len(remaining_indices),
                )
                quality_filtered += dropped

        elif use_parallel and len(remaining_indices) > 1:
            # 优化线程池：根据任务规模动态调整线程数，避免过度并发
            available_cores = max(1, (os.cpu_count() or 1) - 1)
            num_threads = min(
                self.config.augmentation.num_threads,
                len(remaining_indices),
                available_cores * 2  # 限制为核心数的2倍，避免过度上下文切换
            )
            logger.info(f"优化线程池: 使用 {num_threads} 个线程 (核心: {available_cores}, 任务: {len(remaining_indices)})")
            
            # A365 修法①（用户拍板「条目失败继续」）：结果按**这一笔**配对。
            # 改前一个共享队列配一条不带超时的 `get()`，三格同族缺陷：
            # ① 任一 worker 少投一次 ⇒ 整批零 CPU 永久挂死（L275 门禁实测停在 62%）；
            # ② `future` 的返回值一次也不读 ⇒ worker 里逃出 `_process_single_item`
            #    的异常无声吞掉，日志里连那笔 `TypeError` 都没有；
            # ③ 配对纯靠顺序（`futures[future] = idx` 建了从不读）⇒ worker 多投一条时
            #    进度与变体记到别的条目名下。
            # 每条目一只信箱之后，「这一笔的结果」与「下一条结果」不再可能是两回事。
            mailboxes = {idx: Queue() for idx in remaining_indices}
            
            with ThreadPoolExecutor(max_workers=num_threads) as executor:
                # 提交所有任务
                futures = {}
                for idx in remaining_indices:
                    if should_cancel is not None and should_cancel():
                        logger.info("收到取消信号，停止提交其余条目")
                        break
                    item = items[idx]
                    future = executor.submit(
                        self._process_single_item,
                        idx, item, use_quality_check, mailboxes[idx], errors
                    )
                    futures[future] = idx
                
                # 消费侧仍按 as_completed + futures[future] 逐笔配对（A365 / L276）；
                # 先收集到 collected，再按 idx 提交序归并，与异步 gather 同序 ⇒
                # 两条路径 all_results 顺序与断点推进次序一致（#541）。
                processed = 0
                collected: Dict[int, tuple] = {}
                for future in as_completed(futures):
                    idx = futures[future]
                    # ②出声：worker 里逃出本方法的异常不再被吞掉（本方法自己 catch
                    # 不到的那一格，例如 except 支内部再抛），此处读到就记进日志。
                    escaped = future.exception()
                    if escaped is not None:
                        logger.error(f"第 {idx} 条的工作线程逃出异常: {escaped}")
                    
                    try:
                        # 走到这里说明这一笔的工作函数已经返回或抛出 ⇒ 信箱里要么
                        # 已经有货，要么永远不会有货。有界等待取代无限等待（①）。
                        _, success, variants = mailboxes[idx].get(
                            timeout=RESULT_WAIT_SECONDS
                        )
                    except Empty:
                        # ③少投那一笔算**条目失败并继续**，整批不再挂死。
                        errors.append({
                            "index": idx,
                            "error_type": "ResultNotDelivered",
                            "message": (f"工作线程结束但未投递本笔结果"
                                        f"（等待超过 {RESULT_WAIT_SECONDS}s）"),
                            "item_preview": str(items[idx])[:100] if items[idx] else ""
                        })
                        success, variants = False, []
                    collected[idx] = (success, variants)
                
                for idx in remaining_indices:
                    if idx not in collected:
                        continue
                    success, variants = collected[idx]
                    existing_generated, processed, dropped = self._absorb_outcome(
                        idx, success, variants,
                        all_results=all_results,
                        existing_generated=existing_generated,
                        max_existing_window=max_existing_window,
                        use_checkpoint=use_checkpoint,
                        ckpt=ckpt,
                        processed=processed,
                        total=len(remaining_indices),
                    )
                    quality_filtered += dropped
        else:
            # 串行处理
            for idx in remaining_indices:
                if should_cancel is not None and should_cancel():
                    logger.info("收到取消信号，提前收尾并保存断点")
                    break
                item = items[idx]
                logger.info(f"处理 {idx + 1}/{len(items)}: {item.get('instruction', '')[:50]}...")
                
                try:
                    self._require_model_backend()
                    variants = self.augment_seed(
                        item,
                        use_quality_check=use_quality_check,
                        existing_generated=existing_generated
                    )
                    # T199：串行支路的质量闸在 augment_seed 内（filter_by_quality），
                    # 被挡下的条数挂在返回列表上。
                    quality_filtered += getattr(variants, "filtered_count", 0)
                    
                    all_results.extend(variants)
                    existing_generated.extend([v.get("instruction", "") for v in variants])
                    # 滑动窗口，限制内存使用
                    if len(existing_generated) > max_existing_window:
                        existing_generated = existing_generated[-max_existing_window:]
                    
                    # 更新断点
                    if use_checkpoint:
                        self.checkpoint_manager.update_progress(idx, True, quality_score=getattr(variants, "avg_quality_score", None),
                                                                checkpoint=ckpt)
                    
                    logger.info(f"生成 {len(variants)} 个变体")
                    
                except Exception as e:
                    logger.error(f"处理失败: {e}")
                    # L206：串行支路此前只打日志、**不记 `_process_errors`** ⇒
                    # `use_parallel=False`（或只剩一条数据）时 `errors` 恒为空，
                    # 「失败明细有出口」这件事只在并行档成立。两支出同一份明细。
                    # L275 之后这一支不持锁：写的是本运行自己的 `errors`，而一次运行
                    # 只走串行或并行其中一支，串行这一支只有调用方那一个线程在 append。
                    errors.append({
                        "index": idx,
                        "error_type": type(e).__name__,
                        "message": str(e),
                        "item_preview": str(item)[:100] if item else "",
                    })
                    if use_checkpoint:
                        self.checkpoint_manager.update_progress(idx, False,
                                                                checkpoint=ckpt)
        
        # 合并增量并落盘，确保中断后可恢复
        if use_checkpoint:
            self.checkpoint_manager.save_checkpoint(ckpt)
        
        # 去重
        if use_dedup and all_results:
            logger.info(f"去重前: {len(all_results)} 条")
            all_results = self.deduplicator.deduplicate_and_filter(all_results)
            logger.info(f"去重后: {len(all_results)} 条")
        
        # 保存输出
        # L168 收原子写：本方法是管线的最终交付落盘口（API 链落数据根、
        # list_data_files 扫描读者在写窗口内拿半份）
        atomic_write_json(output_file, all_results)
        
        logger.info(f"保存 {len(all_results)} 条数据到 {output_file}")
        
        # 记录最终内存状态（集成监控）
        memory_monitor.take_snapshot()
        memory_summary = get_memory_summary()
        logger.info(f"增强流程内存监控完成，峰值: {memory_monitor.get_peak_usage_mb():.2f} MB，趋势: {memory_monitor.get_trend()}")
        
        # 创建版本快照
        # L215（enabled 族）：`versioning.enabled` 是这一族的总闸，`auto_snapshot`
        # 是「增强结束时自动打点」这一路的闸，两只串联而不是互相覆盖——总闸关掉之后
        # 仍然自动打点，等于用户说「版本管理别跑」而代码回答「但自动打点你没关」。
        if self.config.versioning.enabled and self.config.versioning.auto_snapshot:
            self.version_manager.create_version(
                all_results,
                label=f"增强数据_{int(time.time())}",
                description=f"从 {input_file} 增强生成"
            )

        # L216（vector 族）：`vector.enabled` 是「增强结束时自动建语义索引并落盘」的闸。
        # 出厂值是 `false` ⇒ 默认完全不建，与本轮之前的行为一字不差；建与不建的差别
        # 只在 `data/vectors` 里有没有那两份 `{collection}_vectors.npy` / `_meta.json`。
        vector_index = None
        if self.config.vector.enabled:
            vector_index = self.build_vector_index(all_results)

        # 返回报告
        return {
            "task_id": task_id,
            "input_file": input_file,
            "output_file": output_file,
            "input_count": len(items),
            "output_count": len(all_results),
            "quality_check": use_quality_check,
            # T199：质量闸这一面（丢了多少 / 是否退化）就在下面四个键里
            **self._quality_report_fields(use_quality_check, quality_filtered),
            "dedup": use_dedup,
            "parallel": use_parallel,
            # L216：语义索引的落点与规模；`None` 是「配置没让建」，不是「建了但空」。
            "vector_index": vector_index,
            # L206：失败明细出得来了。放在 progress 之前——报告形键集中在
            # 一起，`progress` / `memory_monitor` 是运行期诊断，错误是结果。
            # L275：取本批局部清单，不再取共享的实例属性。
            "errors": list(errors),
            "progress": self._finalize_progress(ckpt) if use_checkpoint else None,
            "memory_monitor": {
                "peak_usage_mb": memory_monitor.get_peak_usage_mb(),
                "trend": memory_monitor.get_trend(),
                "final_usage_mb": memory_summary.get("current_usage_mb", 0.0),
                "monitor_available": memory_summary.get("monitor_available", False)
            }
        }
    
    def build_vector_index(self, items: List[Dict],
                           text_key: str = "instruction") -> Dict:
        """按 `config.vector.*` 的生效值建语义索引并落盘（L216）

        这是 `vector` 节五只键在增强侧的消费点：`backend` 选后端类、`dimension` 定
        嵌入宽度、`collection` 定文件名与 ID 前缀、`storage_dir` 定落盘目录。
        返回体就是这些生效值的回执，调用方（报告 / 状态端点）据此可核对「配了什么、建了什么」。

        Args:
            items: 待入库的数据条目
            text_key: 参与嵌入的字段名

        Returns:
            `persist_index` 的回执：`count` / `backend` / `dimension` / `collection` / `storage_dir`
        """
        vector = self.config.vector
        return persist_index(
            items,
            backend=vector.backend,
            dimension=vector.dimension,
            collection=vector.collection,
            storage_dir=vector.storage_dir,
            text_key=text_key
        )

    def augment_seed(self, 
                    seed_item: Dict,
                    use_quality_check: bool = True,
                    existing_generated: Optional[List[str]] = None) -> List[Dict]:
        """增强单条种子数据
        
        Args:
            seed_item: 种子数据
            use_quality_check: 是否使用质量检查
            existing_generated: 已生成的文本列表
        
        Returns:
            增强后的数据列表。质量检查开启时返回的是带 `filtered_count`
            （被质量闸挡下的条数）的列表子类，形状与普通列表一致。
        """
        variants = self._generate_variants(seed_item)
        
        if use_quality_check and variants:
            # 添加原始数据用于质量评估
            items_to_score = []
            for v in variants:
                items_to_score.append({
                    "original": seed_item.get("instruction", ""),
                    "generated": v.get("instruction", ""),
                    "output": v.get("output", "")
                })
            
            # 过滤低质量样本
            filtered = self.quality_scorer.filter_by_quality(
                items_to_score,
                existing_generated
            )
            
            # 重建数据格式
            result = []
            for item in filtered:
                result.append({
                    **self._seed_context(seed_item), "instruction": item["generated"],
                    "input": seed_item.get("input", ""),  # 血缘：seed input
                    "output": item["output"]
                })
            # T199：条数挂在返回值上，串行支路据此累计（不落共享实例态）
            return _with_avg_quality(
                result, items_to_score, filtered
            )
        
        return variants
    
    def export_dataset(self,
                      input_file: str,
                      output_dir: str,
                      formats: Optional[List[str]] = None) -> Dict[str, str]:
        """导出数据集为多种格式

        读侧与写侧都是流式的（t631）：JSON 数组文件逐条产出，导出器逐条写盘，
        进程峰值不再随数据集大小线性增长。非数组文件（旧口径能读的其他 JSON）
        仍走整份 `json.load`，错误类型与文案与改前一致。

        Args:
            input_file: 输入文件路径
            output_dir: 输出目录
            formats: 导出格式列表，元素可传字符串（如 "jsonl"）或 `ExportFormat` 成员

        Returns:
            格式到文件路径的映射
        """
        output_dir_path = Path(output_dir)
        output_dir_path.mkdir(parents=True, exist_ok=True)

        # 判据是 `is not None` 而不是 truthiness（A343 族）：显式送空清单是
        # 「这一族一个格式都不导」，交回空映射；只有不表态才走默认全格式。
        # 从前 `if formats:` 把空清单读成没传，实测落进 `export_all_formats`
        # 那支、照样按默认格式写出文件。
        if formats is not None:
            results = {}
            for fmt in formats:
                # 归一化为字符串：ExportFormat 成员直接进 f-string 会渲染成
                # "ExportFormat.OPENAI"，把枚举类名写进文件名与返回值的键。
                name = fmt.value if isinstance(fmt, ExportFormat) else fmt
                # #719：显式 formats 分支必须与默认分支使用同一套扩展名规则，
                # 否则 CSV/TSV 表格内容会被写成 .json 文件。
                ext = self.exporter.format_extension(name)
                output_path = require_within_dir(
                    "导出格式名", f"train_data_{name}{ext}", output_dir_path)
                self.exporter.export_stream(
                    _iter_export_items(input_file), str(output_path), name)
                results[name] = str(output_path)
            return results

        # 与 `export_all_formats` 同一批产物与文件名，但逐格式流式导出：
        # 每种格式重新打开一次输入，换掉「先把整份数据读进内存」。
        results = {}
        for fmt in NATIVE_FORMATS:
            ext = self.exporter.format_extension(fmt)
            output_path = require_within_dir(
                "导出基础名", f"train_data_{fmt.value}{ext}", output_dir_path)
            self.exporter.export_stream(
                _iter_export_items(input_file), str(output_path), fmt.value)
            results[fmt.value] = str(output_path)
        return results
    
    def analyze_dataset(self, input_file: str) -> Dict:
        """分析数据集
        
        Args:
            input_file: 输入文件路径
        
        Returns:
            分析报告
        """
        try:
            with open(input_file, 'r', encoding='utf-8') as f:
                items = json.load(f)
        except UnicodeDecodeError as e:
            # t548 / t538-F2：不是 UTF-8 是调用方那份文件的问题 ⇒ 点名叫它，
            # 不让 codecs 的英文内部措辞冒充服务端故障。
            raise DataLoadError(
                f"数据文件不是 UTF-8 编码：{Path(input_file).name}"
                f"（第 {e.start} 字节起无法解码）"
            ) from e
        
        # 覆盖分析
        coverage = self.sampler.analyze_coverage(items) if self.config.sampler.enabled else {}  # L346/A271
        
        # 统计信息
        stats = self.visualizer.generate_statistics(items)
        
        # 去重报告
        dedup_report = self.deduplicator.generate_report(items)
        
        return {
            "coverage_analysis": coverage,
            "statistics": stats,
            "dedup_report": dedup_report
        }
    
    def visualize_dataset(self,
                         input_file: str,
                         output_dir: str = "visualizations") -> Dict[str, str]:
        """可视化数据集

        Args:
            input_file: 输入文件路径
            output_dir: 输出目录

        Returns:
            图表文件路径字典。`config.visualization.enabled` 为 False 时是**空字典**
            而不是抛错（L215）：这一族键是阶段开关，关掉的意思是「这一步别做」，
            不是「这个能力不存在」。显式请求出图的 API 和 CLI 会报告未启用。

        Raises:
            VisualizationError: 缺少所请求图表需要的可选依赖（由
                `DataVisualizer.generate_all_visualizations` 显式抛出，不再静默回空字典）

        出厂配置下这一节是 `true` ⇒ 接上之后随包行为零漂移。
        """
        # L215（enabled 族第一批第四只）
        if not self.config.visualization.enabled:
            logger.info("config.visualization.enabled=false，跳过可视化阶段")
            return {}

        with open(input_file, 'r', encoding='utf-8') as f:
            items = json.load(f)
        
        # A363 / A407：只改这一份**局部视图**的 output_dir。直改共享单例会让
        # 并发请求把落点互相搬走（最后写的那一支赢），也会把调用方的默认值
        # 永久改掉。浅拷贝保留单例上已加载的 wordcloud / matplotlib 引用与
        # 调用方注入的替身方法，代价只有一次对象复制。
        visualizer = copy.copy(self.visualizer)
        visualizer.output_dir = Path(output_dir)
        return visualizer.generate_all_visualizations(items, types=self.config.visualization.types)  # L339/A267
    
    async def augment_async(self,
                            input_file: str,
                            output_file: str,
                            use_checkpoint: bool = True,
                            use_quality_check: Optional[bool] = None,
                            use_dedup: Optional[bool] = None,
                            max_workers: int = 4) -> Dict:
        """异步增强数据集 - 性能优化版，使用 asyncio 并行处理
        
        Args:
            input_file: 输入文件路径
            output_file: 输出文件路径
            use_checkpoint: 是否使用断点续传。与同步入口同式：任务 ID 由
                `input_file` 派生，命中断点时只跑未完成的条目，并把上一轮已生成的
                产物载入输出文件（否则整份写回会覆盖掉已完成的成果）
            use_quality_check: 是否使用质量检查。`None`（默认）交给
                `config.quality.enabled`，与同步入口 `augment_dataset` 同一道判
            use_dedup: 是否使用去重，同上，交给 `config.dedup.enabled`
            max_workers: 最大并发工作线程数
        
        Returns:
            处理报告
        """
        # L215：两个入口同一权威序，否则「同步读配置、异步不读」会变成同一份配置
        # 下两条路径出两种结果——这类分歧在报告里看不出来，只在产物里看得出来。
        if use_quality_check is None:
            use_quality_check = self.config.quality.enabled
        if use_dedup is None:
            use_dedup = self.config.dedup.enabled

        with open(input_file, 'r', encoding='utf-8') as f:
            items = json.load(f)
        
        logger.info(f"异步增强启动: {len(items)} 条种子数据")
        
        # 断点续传接线（L277）：`use_checkpoint` 在本入口从前是**死参数** —— 文档承诺
        # 「跳过已完成条目 + 记进度」，而函数体一个字没读它，实测每次从零重跑、
        # 进度面恒为空态。用法与同步入口 `augment_dataset` 逐字同式（同一份
        # `CheckpointManager`、同样显式携带本运行那一份 `ckpt`，不靠管理器上的共享环境态）。
        task_id = self.build_task_id(input_file)
        ckpt = None
        remaining_indices = list(range(len(items)))
        all_results = []
        max_existing_window = 500  # 与同步入口同一滑动窗口大小
        existing_generated: List[str] = []
        if use_checkpoint:
            ckpt = self.checkpoint_manager.load_checkpoint(task_id)
            if ckpt is None:
                ckpt = self.checkpoint_manager.create_checkpoint(task_id, len(items))
            # A406：传入实际长度用于断点校平
            remaining_indices = self.checkpoint_manager.get_remaining_indices(ckpt, actual_length=len(items))
            skipped = len(items) - len(remaining_indices)
            if skipped > 0:
                logger.info(f"检测到断点，跳过 {skipped} 条已完成数据")
                # 续传时必须载入上一轮的产物，否则这一轮的整份写回会把已完成的结果覆盖为空
                output_path = Path(output_file)
                if output_path.exists():
                    with open(output_path, 'r', encoding='utf-8') as f:
                        all_results = json.load(f)
                    # 与同步入口一致：把上一轮产物回填进多样性参照窗
                    existing_generated = [
                        r.get("instruction", "")
                        for r in all_results[-max_existing_window:]
                    ]
                else:
                    ckpt, remaining_indices, skipped = self._recover_missing_output(
                        task_id, ckpt, items, remaining_indices, skipped)
        
        # 使用原生异步批处理：模型等待期间不占线程（AU-P1）。
        # `_run_batch_async` 用信号量约束在飞请求数，`gather` 保序返回
        # `(idx, ok, variants)`，与 `remaining_indices` 同序；失败记入 errors。
        errors: List[Dict] = []
        outcomes = await self._run_batch_async(
            remaining_indices, items, use_quality_check, errors, max_workers
        )

        # `gather` 的返回顺序与提交顺序一致 ⇒ 结果与**它自己的**下标配对，
        # 失败的那一笔记进断点而不是只留一行日志
        # T199：本运行被质量闸挡下的条数，只在本方法的局部累计
        quality_filtered = 0
        processed = 0
        for idx, ok, variants in outcomes:
            existing_generated, processed, dropped = self._absorb_outcome(
                idx, ok, variants,
                all_results=all_results,
                existing_generated=existing_generated,
                max_existing_window=max_existing_window,
                use_checkpoint=False,
                ckpt=ckpt,
                processed=processed,
                total=len(remaining_indices),
            )
            quality_filtered += dropped
            if use_checkpoint:
                if ok:
                    self.checkpoint_manager.update_progress(
                        idx, True,
                        quality_score=getattr(variants, "avg_quality_score", None),
                        checkpoint=ckpt)
                else:
                    self.checkpoint_manager.update_progress(idx, False, checkpoint=ckpt)
        
        if use_checkpoint:
            self.checkpoint_manager.save_checkpoint(ckpt)
        
        # 去重
        if use_dedup and all_results:
            logger.info(f"异步去重前: {len(all_results)} 条")
            all_results = self.deduplicator.deduplicate_and_filter(all_results)
            logger.info(f"异步去重后: {len(all_results)} 条")
        
        # L168 收原子写：本方法是管线的最终交付落盘口（API 链落数据根、
        # list_data_files 扫描读者在写窗口内拿半份）
        atomic_write_json(output_file, all_results)
        
        logger.info(f"异步保存 {len(all_results)} 条数据到 {output_file}")

        # L216：与同步入口同一道判（「只接一个入口」在报告里看不出来，只在产物里看得出来）
        vector_index = None
        if self.config.vector.enabled:
            vector_index = self.build_vector_index(all_results)

        return {
            # 第 35 轮：与断点 task_id 统一（build_task_id）—— 报告按同一个
            # id 存取，前端轮询到终态后能用 progress 的 task_id 拉报告。
            "task_id": task_id,
            "input_file": input_file,
            "output_file": output_file,
            "input_count": len(items),
            "output_count": len(all_results),
            "async_mode": True,
            "quality_check": use_quality_check,
            # T199：与同步入口同一组键（退化标记对两条入口必须一致）
            **self._quality_report_fields(use_quality_check, quality_filtered),
            "dedup": use_dedup,
            "vector_index": vector_index,
            # 与同步入口同一组失败明细与进度出口（#502/#540）
            "errors": list(errors),
            "progress": self._finalize_progress(ckpt) if use_checkpoint else None,
        }

    def _finalize_progress(self, ckpt):
        """两条入口共用的进度读数出口（身份参数显式传递，见 L275）"""
        return self.checkpoint_manager.get_progress(ckpt)

    def _recover_missing_output(self, task_id, ckpt, items, remaining_indices, skipped):
        """断点声称全部完成、产物却不存在时，丢弃陈旧断点并从头重跑。

        产物文件才是真相，断点只是加速缓存。同一输入换输出路径重跑时
        task_id 仍由输入路径派生（见 build_task_id），命中的旧断点声称
        "已完成"，remaining 为空，三个处理分支都不进循环，末尾会把空
        all_results 写成"成功产物"——静默空成功。这里作废旧断点、新建
        一份，让本轮重新处理全部条目，进度也以新断点为准。

        只在 remaining 为空（断点声称无待处理项）时才兜底：部分进度续传
        （remaining 非空、上一轮产物尚未写出）必须保持原语义，只跑剩余
        条目，否则会把已完成条目的产物重复生成、破坏 R4 断点续传契约。
        """
        if remaining_indices:
            return ckpt, remaining_indices, skipped
        logger.warning(
            f"断点显示已处理 {skipped} 条，但输出文件不存在；"
            "判定断点与产物脱节，丢弃该断点并从头重跑全部条目"
        )
        self.checkpoint_manager.delete_checkpoint(task_id)
        fresh = self.checkpoint_manager.create_checkpoint(task_id, len(items))
        return fresh, list(range(len(items))), 0


class _QualityFilteredVariants(list):
    """质量闸的输出：过滤后的变体列表，附带被丢弃的条数。

    为什么把条数挂在返回值上而不是管道实例上：`augment_dataset` /
    `augment_async` 可被并发调用，实例级计数器会让两次运行互相污染
    （与 L275 的 `errors` 同一族）。列表子类的形状对既有调用方透明
    ——`len` / 相等比较 / `json.dumps` 看到的都仍是列表，只有需要条数的
    读者去读 `filtered_count`。
    """

    __slots__ = ("filtered_count", "avg_quality_score")

    def __init__(self, iterable=(), filtered_count: int = 0,
                 avg_quality_score: Optional[float] = None):
        super().__init__(iterable)
        self.filtered_count = filtered_count
        self.avg_quality_score = avg_quality_score


def _mean_scores(scores):
    """逐条打分结果的平均总分；无有效分数时返回 None。"""
    values = [float(s) for s in scores if s is not None]
    return sum(values) / len(values) if values else None


def _mean_filter_scores(filtered):
    """批量质量闸返回列表（带 scores）的平均总分；无评分时返回 None。"""
    scores = getattr(filtered, "scores", None) or []
    values = [float(s.total_score) for s in scores if s is not None]
    return sum(values) / len(values) if values else None


def _with_avg_quality(result, items_to_score, filtered):
    """构造串行质量闸的返回列表，附上被挡条数与平均质量分。"""
    return _QualityFilteredVariants(
        result,
        filtered_count=len(items_to_score) - len(filtered),
        avg_quality_score=_mean_filter_scores(filtered),
    )
