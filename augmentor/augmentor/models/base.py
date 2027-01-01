# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""模型后端基类 - 优化版"""

import asyncio
import hashlib
import json
import logging
import threading
import time
from abc import ABC, abstractmethod
from typing import Optional, Tuple
from ..config import (DEFAULT_REQUEST_TIMEOUT, REQUEST_TIMEOUT_RANGE, ModelConfig)
from ..cache import MemoryCache, DiskCache
from ..exceptions import ModelGenerateError, ModelResponseError
from ..retry import with_retries, async_with_retries, classify_error, MAX_RETRY_AFTER
from ..validation import require_count, require_ratio, require_seconds

logger = logging.getLogger(__name__)


def extract_json_array(response: str) -> list:
    """从模型响应中提取 JSON 数组

    先尝试直接解析，失败后截取首个 '[' 到末个 ']' 之间的内容再解析。

    Args:
        response: 模型响应文本

    Returns:
        JSON 数组

    Raises:
        ModelResponseError: 无法提取出 JSON 数组
    """
    try:
        result = json.loads(response)
        if isinstance(result, list):
            return result
    except json.JSONDecodeError:
        pass

    start = response.find('[')
    end = response.rfind(']') + 1

    if start >= 0 and end > start:
        try:
            return json.loads(response[start:end])
        except json.JSONDecodeError as e:
            raise ModelResponseError(f"响应片段无法解析为 JSON 数组: {e}") from e

    raise ModelResponseError("无法从响应中提取 JSON 数组")


class ModelBackend(ABC):
    """模型后端抽象基类 - 优化版"""

    # 生成结果缓存上限。原实现是无上限的 dict：批量增强上万条数据时，
    # 每次响应都会永久留在内存里（与 dedup 的 O(n²) 同类的长跑内存问题）。
    # 现在统一复用 cache.MemoryCache，容量与淘汰逻辑只维护一处。
    _GENERATION_CACHE_MAX = 512

    # 退避计算的等待上限（秒），防止指数退避无界增长。**只管退避计算那一支**：
    # 服务端给出 `Retry-After` 时改由 `with_retries` 的 `max_retry_wait` 封顶（默认
    # `retry.MAX_RETRY_AFTER` = 300 s），本常数参不到场（两副封顶为何故意不相犯，
    # 见 docs/projects/augmentor/02-架构.md §3.22）。
    # 抖动默认 0 ⇒ 30 s 在本层是硬上限；`compute_delay` 的抖动加在夹逼**之后**，
    # 所以 `augmentation.retry_jitter` 一旦配了非 0 值，这一支的最坏等待就变成
    # `本常数 × (1 + jitter)`（默认档 0.5 即 45 s）。
    _MAX_RETRY_DELAY = 30.0

    # generate() 未显式传参时的默认档位：总尝试次数与首次退避基数。
    # 二者都可由 `default_attempts` / `default_retry_delay` 覆盖（配置文件的
    # `augmentation.max_retries` / `retry_delay` 经工厂透传到这里）。
    _DEFAULT_ATTEMPTS = 3
    _DEFAULT_RETRY_DELAY = 1.0

    # 等待预算的两条默认值（同上，可经工厂被 `augmentation.max_retry_wait` /
    # `retry_jitter` 覆盖）。上界默认直接取公开常数，**不重抄 300.0** —— 重抄一份
    # 就等于给「两处数字悄悄不同」留位置。
    _DEFAULT_MAX_RETRY_WAIT = MAX_RETRY_AFTER
    _DEFAULT_RETRY_JITTER = 0.0

    # 单次请求超时（秒）的类默认档（A74）。这里**引用**`config.DEFAULT_REQUEST_TIMEOUT`
    # 而不是重抄 120.0：改前六个硬编码是 60 / 120 两种值互不相同，而「两处抄同一个
    # 数」正是 A77 已经付过代价的错误，所以默认档只有一个权威定义点。
    # 配置文件那一半走 `augmentation.request_timeout`（同常数默认）+ 模型条目的
    # `models.<名字>.request_timeout`（优先），两者都经工厂透传到这里。
    _DEFAULT_REQUEST_TIMEOUT = DEFAULT_REQUEST_TIMEOUT

    # 磁盘响应缓存默认容量上限（256 MB）。磁盘缓存必须比内存缓存更保守：
    # 没有上限的磁盘缓存只是把内存泄漏换成了磁盘泄漏。
    DEFAULT_RESPONSE_CACHE_MAX_BYTES = 256 * 1024 * 1024

    def __init__(self,
                 config: ModelConfig,
                 response_cache_dir: Optional[str] = None,
                 response_cache_ttl: Optional[float] = None,
                 response_cache_max_bytes: Optional[int] = None,
                 default_attempts: Optional[int] = None,
                 default_retry_delay: Optional[float] = None,
                 default_max_retry_wait: Optional[float] = None,
                 default_retry_jitter: Optional[float] = None,
                 default_request_timeout: Optional[float] = None):
        """初始化模型后端

        Args:
            config: 模型配置
            response_cache_dir: 磁盘响应缓存目录。**默认 None 即不启用**——
                启用意味着把 prompt 与模型响应写入磁盘，属于需要显式选择的行为
                （既涉及磁盘占用，也涉及数据落盘的隐私语义）
            response_cache_ttl: 磁盘缓存生存时间（秒），None 表示不按时间过期
            response_cache_max_bytes: 磁盘缓存容量上限（字节），
                None 时用 DEFAULT_RESPONSE_CACHE_MAX_BYTES
            default_attempts: 该后端的重试默认档位（**总尝试次数**，含首次调用），
                `generate()` 未显式传 `max_retries` 时用它。None 时用 _DEFAULT_ATTEMPTS。
                口径与 `generate(max_retries=…)` 完全一致：0 读作「只调用一次」
            default_retry_delay: 该后端的退避基数默认值（秒），
                `generate()` 未显式传 `retry_delay` 时用它。None 时用 _DEFAULT_RETRY_DELAY
            default_max_retry_wait: 服务端指令（HTTP `Retry-After`）那一支的等待上限
                （秒），None 时用 _DEFAULT_MAX_RETRY_WAIT（= `retry.MAX_RETRY_AFTER`）。
                **只能把上限夹小、不能放大**：300 s 是对外的承诺，判据
                `require_seconds(..., maximum=MAX_RETRY_AFTER)` 守的就是这一句
            default_retry_jitter: 退避的随机抖动比例（0-1 闭区间），None 时用
                _DEFAULT_RETRY_JITTER（0.0 ⇒ 各档等待与接参前逐字相同）
            default_request_timeout: 单次请求超时（秒），`_call_api` 里每次
                `session.post` 用它；None 时用 _DEFAULT_REQUEST_TIMEOUT。
                配置文件的 `augmentation.request_timeout` 与模型条目的
                `models.<名字>.request_timeout`（后者优先）经工厂透传到这里。
                下界 1 是 `requests` 的硬约束而不是口味：实测 `timeout=0` 抛
                `ValueError: Attempted to set connect timeout to 0, but the timeout
                cannot be set to a value less than or equal to 0`，且它发生在第一次
                真实调用上（A74）

        Raises:
            DataValidationError: default_attempts 不是不小于 0 的整数，
                default_retry_delay 不是不小于 0 的有限数值，
                default_max_retry_wait 不在 0-300 秒内，
                default_retry_jitter 不在 0-1 之间，
                或 default_request_timeout 不在配置区间内
        """
        # 判参必须排在 _build_response_cache 之前：DiskCache.__init__ 会 mkdir，
        # 坏档位不该留下一个建好了却没人用的缓存目录。
        require_count("default_attempts", default_attempts, minimum=0)
        require_seconds("default_retry_delay", default_retry_delay, minimum=0.0)
        require_seconds("default_max_retry_wait", default_max_retry_wait,
                        minimum=0.0, maximum=MAX_RETRY_AFTER)
        require_ratio("default_retry_jitter", default_retry_jitter)
        require_seconds("default_request_timeout", default_request_timeout,
                        minimum=REQUEST_TIMEOUT_RANGE[0],
                        maximum=REQUEST_TIMEOUT_RANGE[1])

        self.config = config
        self._request_count = 0
        self._error_count = 0
        # A66：重试的「实际发生次数」与「累计等待秒」。`_request_count` / `_error_count`
        # 只记「调用几次 / 失败几次」，**不含等待时长**——一次 429 之后按 `Retry-After`
        # 睡满 300 s，在两个计数器上和「一次都没重试」完全一样。这里按「与两个计数同族、
        # 纯加法」补上出口：成功路与会耗尽失败路都累计（经 `with_retries` 的 `on_retry`，
        # 见 `generate`）。
        self._retry_count = 0
        self._retry_wait_seconds = 0.0
        # 2026-10-24：真实 API 调用的**累计耗时**（秒）。LLM 延迟是全系统唯一真
        # 瓶颈，而此前只有次数统计——「平均每次 8 秒」这种最该被看见的数字
        # 没有任何出口。只累计 _call_api 的墙上时间：不含退避等待
        # （那在 _retry_wait_seconds 里）、不含缓存命中（那不走 _attempt）。
        self._total_generate_seconds = 0.0
        self._lock = threading.Lock()
        self._session = None  # 连接池会话
        self._default_attempts = (
            default_attempts if default_attempts is not None else self._DEFAULT_ATTEMPTS
        )
        self._default_retry_delay = (
            default_retry_delay if default_retry_delay is not None
            else self._DEFAULT_RETRY_DELAY
        )
        self._default_max_retry_wait = (
            default_max_retry_wait if default_max_retry_wait is not None
            else self._DEFAULT_MAX_RETRY_WAIT
        )
        self._default_retry_jitter = (
            default_retry_jitter if default_retry_jitter is not None
            else self._DEFAULT_RETRY_JITTER
        )
        self._request_timeout = (
            default_request_timeout if default_request_timeout is not None
            else self._DEFAULT_REQUEST_TIMEOUT
        )
        self._generation_cache = MemoryCache(max_size=self._GENERATION_CACHE_MAX)
        self._response_cache = self._build_response_cache(
            response_cache_dir, response_cache_ttl, response_cache_max_bytes
        )

    def _build_response_cache(self,
                              cache_dir: Optional[str],
                              ttl: Optional[float],
                              max_bytes: Optional[int]) -> Optional[DiskCache]:
        """构造磁盘响应缓存（未启用或目录不可用时返回 None）

        `DiskCache.__init__` 会 `mkdir(parents=True)`，目录不可写/被占用时会抛
        OSError。缓存只是优化手段，不该因为它建不起来就让整个后端不可用，
        因此这里降级为「不缓存」并留一条 warning。
        """
        if not cache_dir:
            return None
        try:
            return DiskCache(
                cache_dir,
                default_ttl=ttl,
                max_bytes=(
                    max_bytes if max_bytes is not None
                    else self.DEFAULT_RESPONSE_CACHE_MAX_BYTES
                ),
            )
        except OSError:
            logger.warning(
                "磁盘响应缓存目录不可用，已降级为不启用: %s", cache_dir, exc_info=True
            )
            return None
    
    def _get_session(self):
        """获取或创建 HTTP 会话（线程安全）
        
        Returns:
            requests.Session（HTTPAdapter 不可用时是无连接池的裸 Session）
        """
        if self._session is None:
            with self._lock:
                if self._session is None:
                    # requests 是硬依赖：真缺它就直接抛 ImportError（fail loud），
                    # 不能落进下面的降级分支——那会在 `requests.Session()` 处变成
                    # 一个与根因无关的 NameError。可降级的只有连接池那一层。
                    import requests

                    session = requests.Session()

                    try:
                        from requests.adapters import HTTPAdapter
                    except ImportError:
                        # 原文案「requests 未安装」在这种情形下必然为假（能走到
                        # 这里说明 import requests 刚成功），会把排查方向带偏。
                        logger.warning(
                            "HTTPAdapter 不可用，已降级为基础会话（无连接池）",
                            exc_info=True,
                        )
                    else:
                        # 只配连接池，**不配传输层重试**。真正的重试口径只有
                        # `with_retries` + `classify_error` 这一层（`generate()` 的
                        # max_retries/retry_delay 旋钮）。urllib3 的 Retry 默认不重
                        # POST，而本仓库 5 个后端一律用 POST，所以原先挂上去的那副
                        # 从未生效过一次，只会让人误以为存在第二层重试；实测数字、
                        # 以及 10/20 这两个数与 requests 默认值的关系，见
                        # docs/projects/augmentor/02-架构.md §3.21。
                        adapter = HTTPAdapter(
                            pool_connections=10,
                            pool_maxsize=20
                        )
                        session.mount("http://", adapter)
                        session.mount("https://", adapter)
                        logger.info("创建 HTTP 会话（带连接池）")

                    self._session = session
        
        return self._session
    
    @abstractmethod
    def _call_api(self, prompt: str) -> str:
        """调用模型 API（子类实现）
        
        Args:
            prompt: 输入提示
        
        Returns:
            模型生成的文本
        """
        pass
    
    def _cache_key(self, prompt: str) -> str:
        """生成缓存键（内存缓存与磁盘缓存共用）

        两个硬约束：

        1. **必须覆盖所有影响输出的输入**——provider / model / 采样参数 / prompt。
           只用 prompt 做键的话，同一个后端实例改了模型或温度之后，会命中上一个
           配置留下的响应，且不会有任何报错。
        2. **必须是跨进程稳定的摘要**。内置 `hash()` 对 str 带进程随机盐
           （PYTHONHASHSEED），拿它当磁盘键会让缓存跨进程永远不命中，
           表现为「磁盘缓存文件越来越多但命中率为 0」。

        还有一条同重的：**同一份语义只能有一个键**（比例两键走 `_ratio_token`，
        见那里的说明）。
        """
        # 推理档位也影响输出：None 与 "none" 语义不同，必须严格区分。
        # 版本前缀确保旧键（不含档位）不会被误复用。
        reasoning = self.config.reasoning_effort
        payload = "\x00".join([
            "v2",
            str(self.config.type or ""),
            str(self.config.model or ""),
            self._ratio_token(self.config.temperature),
            self._ratio_token(self.config.top_p),
            repr(self.config.max_output_tokens),
            repr(reasoning),
            prompt,
        ])
        return hashlib.sha256(payload.encode("utf-8")).hexdigest()

    @staticmethod
    def _ratio_token(value) -> str:
        """把比例类采样参数归一成一个数值的两种字面量

        `require_ratio` 收 int 也收 float，所以 YAML 里 `temperature: 1` 与
        `temperature: 1.0` 是**同一份配置**（`models.<名字>.temperature` 的界
        0.0–2.0 两边都判得下）。直接 `repr()` 会劈成 `'1'` 与 `'1.0'` 两个键，
        症状不是崩而是命中率被字面量写法切开，内存与磁盘两路都劈。

        `max_output_tokens` 不在这里归一：`require_count` 拒非整数，`2048.0`
        两侧同红，那一支劈不了键。

        归一对 int 与 float 同做，但 `repr(float(0.7)) == repr(0.7)` ⇒ **float 写法的
        键与改前逐字节相同**，既有磁盘缓存不会因这行改动整体失效；唯一换键的是本来
        就该并档的 int 写法（它们留下的旧条目再也取不到，属于自然失效）。非数值原样
        交给 `repr`（判据已在构造期把非数值挡在外面，这里不再判一遍）。
        """
        return repr(float(value)) if isinstance(value, (int, float)) else repr(value)

    @property
    def response_cache(self) -> Optional[DiskCache]:
        """磁盘响应缓存实例（未启用时为 None），便于查看 stats"""
        return self._response_cache

    def _cache_get(self, key):
        """读取生成结果缓存（未命中返回 None）"""
        cache = getattr(self, "_generation_cache", None)
        if cache is None:
            return None
        return cache.get(key)

    def _cache_put(self, key, value):
        """写入生成结果缓存（容量由 MemoryCache 依据 max_size 保证有界）"""
        cache = getattr(self, "_generation_cache", None)
        if cache is None:
            cache = MemoryCache(max_size=self._GENERATION_CACHE_MAX)
            self._generation_cache = cache
        cache.set(key, value)

    def _cache_lookup(self, prompt: str) -> Tuple[str, Optional[str]]:
        """内存 → 磁盘两级缓存查询，同时把缓存键带回（第 28 轮）。

        返回 `(cache_key, cached)`：未命中时调用方把同一个 key 传给
        `_cache_store`，长 prompt 不再为同一份输入做两次 sha256。
        命中时**仍然计一次 request**（既有语义，别改）：统计口径问的是
        「有多少次生成请求被回答」，不是「有多少次真的打了网络」。

        抽出来是为了让 `generate` 与 `agenerate` 共用同一份缓存语义 ——
        两处各写一遍迟早会在「磁盘命中要不要回填内存」这类细节上分叉。
        """
        cache_key = self._cache_key(prompt)
        cached = self._cache_get(cache_key)
        if cached is not None:
            logger.debug("内存缓存命中，直接返回结果")
            with self._lock:
                self._request_count += 1
            return cache_key, cached

        disk_cached = (
            self._response_cache.get(cache_key) if self._response_cache is not None else None
        )
        if isinstance(disk_cached, str):
            logger.debug("磁盘缓存命中，回填内存缓存")
            self._cache_put(cache_key, disk_cached)
            with self._lock:
                self._request_count += 1
            return cache_key, disk_cached
        return cache_key, None

    def _cache_store(self, prompt: str, result: str, cache_key: Optional[str] = None) -> None:
        """写回两级缓存。磁盘写失败**不得**让已经成功的生成变成失败。

        第 28 轮：`cache_key` 由 `_cache_lookup` 带回时直接复用，避免对
        同一份 prompt 重复做 sha256（长 prompt 每请求两次数 KB 哈希）。
        """
        if cache_key is None:
            cache_key = self._cache_key(prompt)
        self._cache_put(cache_key, result)
        if self._response_cache is not None:
            try:
                self._response_cache.set(cache_key, result)
            except OSError:
                logger.warning("磁盘响应缓存写入失败，本次结果不回填磁盘", exc_info=True)

    def generate(self, prompt: str, max_retries: Optional[int] = None, retry_delay: Optional[float] = None) -> str:
        """生成文本（带指数退避重试）

        Args:
            prompt: 输入提示
            max_retries: **总尝试次数**（含首次调用），None 时用后端的
                `default_attempts`（构造时未指定则为 3）。必须是不小于 0 的
                整数；0 读作「不重试」（即只调用一次）。
            retry_delay: 首次重试的基础等待（秒），None 时用后端的
                `default_retry_delay`（构造时未指定则为 1.0）
        
        Returns:
            模型生成的文本
        
        Raises:
            ModelGenerateError: 重试次数用尽后仍失败，或遇到不可重试的错误
                （如 401/403/404 —— 重试只会浪费配额）
            DataValidationError: max_retries 为负数或非整数，或 retry_delay 非法
        """
        # max_retries 的既有语义是「总尝试次数」，不是「额外重试次数」
        require_count("max_retries", max_retries, minimum=0)
        require_seconds("retry_delay", retry_delay, minimum=0.0)
        attempts = max(1, max_retries if max_retries is not None else self._default_attempts)
        delay = retry_delay if retry_delay is not None else self._default_retry_delay

        # 缓存复用优化：内存缓存 → 磁盘缓存 → 真正调用
        cache_key, cached = self._cache_lookup(prompt)
        if cached is not None:
            return cached

        attempts_made = 0

        def _attempt() -> str:
            nonlocal attempts_made
            attempts_made += 1
            with self._lock:
                self._request_count += 1
            started = time.monotonic()
            try:
                return self._call_api(prompt)
            except Exception:
                with self._lock:
                    self._error_count += 1
                raise
            finally:
                # 只计 _call_api 的墙上时间（成功与失败路都计——耗时的
                # 大头恰可能是「慢到超时」的那几次）。锁内累加，与其余
                # 统计同族；debug 日志只记长度不记内容（prompt 可能含敏感数据）。
                elapsed = time.monotonic() - started
                with self._lock:
                    self._total_generate_seconds += elapsed
                logger.debug("模型调用完成：prompt %d 字符，耗时 %.3fs", len(prompt), elapsed)

        def _record_retry(_attempt_no: int, _exc: BaseException, wait: float) -> None:
            # 每发生一次「等待后重发」就累计一次。走 `on_retry` 而不是 `with_retries`
            # 返回的那份 `RetryStats`：耗尽/放弃那条路会 `raise`、拿不到 stats，可等待
            # 其实已经付了——只记成功路会系统性低估最该被看见的一类（重试到弹尽才失败）。
            with self._lock:
                self._retry_count += 1
                self._retry_wait_seconds += wait

        try:
            # 统一走 retry.py：退避有上限，且由 classify_error 区分
            # 「限流/网络抖动」（可重试）与「鉴权/参数错误」（立即放弃）。
            # 两副封顶各管一支：退避一支归 _MAX_RETRY_DELAY（再乘上配置的抖动），
            # 服务端指令一支归 _default_max_retry_wait（`augmentation.max_retry_wait`）。
            result, _stats = with_retries(
                _attempt,
                max_retries=attempts - 1,
                base_delay=delay,
                max_delay=self._MAX_RETRY_DELAY,
                max_retry_wait=self._default_max_retry_wait,
                jitter=self._default_retry_jitter,
                classify=classify_error,
                on_retry=_record_retry,
            )
        except Exception as e:
            raise ModelGenerateError(
                f"API 调用失败，共尝试 {attempts_made} 次: {e}"
            ) from e

        self._cache_store(prompt, result, cache_key)
        return result
    
    async def _acall_api(self, prompt: str) -> str:
        """原生异步调用一次（不含重试）。

        默认实现把同步 `_call_api` 丢进线程池：语义完全等价，但**省不下线程**
        —— 等待期间线程仍被占着。真正要省，由后端覆写本方法（如
        `OpenAIBackend` 走 httpx 的异步客户端）。

        这样设计的理由：`agenerate` 对**所有**后端立刻可用（不会因为某个后端
        没实现就抛 NotImplementedError），而原生异步是一个后端一个后端地接，
        不需要一次性改完五个。
        """
        return await asyncio.to_thread(self._call_api, prompt)

    async def agenerate(self, prompt: str,
                        max_retries: Optional[int] = None,
                        retry_delay: Optional[float] = None) -> str:
        """`generate` 的异步版：语义、缓存、统计口径与它**逐位一致**。

        # 与 generate 的唯一差别是"等待时是否占线程"

        重试策略走 `async_with_retries`（与 `with_retries` 共享参数校验、
        `compute_delay`、`classify_error` 与两副封顶），退避期间 `await
        asyncio.sleep`，不占线程。这才是 AU-P1 要的东西 —— 只把同步调用丢线程池
        的话，一次 30 秒退避仍然占着一个 worker。

        # 统计口径刻意保持一致

        `request_count` / `error_count` / `retry_count` / `retry_wait_seconds` /
        `total_generate_seconds` 五个计数器与同步版同义：命中缓存也计一次
        request，`_acall_api` 抛错也计一次 error，退避等待计入 retry_wait。
        两版计数口径一旦不同，"同步跑得慢还是异步跑得慢"就无法对比了。

        Args:
            prompt: 输入提示
            max_retries: **总尝试次数**（含首次），None 时用后端默认档位
            retry_delay: 首次重试的基础等待（秒）

        Returns:
            模型生成的文本

        Raises:
            ModelGenerateError: 重试耗尽仍失败，或遇到不可重试错误
            DataValidationError: 参数非法（在发出任何请求之前）
        """
        require_count("max_retries", max_retries, minimum=0)
        require_seconds("retry_delay", retry_delay, minimum=0.0)
        attempts = max(1, max_retries if max_retries is not None else self._default_attempts)
        delay = retry_delay if retry_delay is not None else self._default_retry_delay

        cache_key, cached = self._cache_lookup(prompt)
        if cached is not None:
            return cached

        attempts_made = 0

        async def _attempt() -> str:
            nonlocal attempts_made
            attempts_made += 1
            with self._lock:
                self._request_count += 1
            started = time.monotonic()
            try:
                return await self._acall_api(prompt)
            except Exception:
                with self._lock:
                    self._error_count += 1
                raise
            finally:
                elapsed = time.monotonic() - started
                with self._lock:
                    self._total_generate_seconds += elapsed
                logger.debug("异步模型调用完成：prompt %d 字符，耗时 %.3fs",
                             len(prompt), elapsed)

        def _record_retry(_attempt_no: int, _exc: BaseException, wait: float) -> None:
            with self._lock:
                self._retry_count += 1
                self._retry_wait_seconds += wait

        try:
            result, _stats = await async_with_retries(
                _attempt,
                max_retries=attempts - 1,
                base_delay=delay,
                max_delay=self._MAX_RETRY_DELAY,
                max_retry_wait=self._default_max_retry_wait,
                jitter=self._default_retry_jitter,
                classify=classify_error,
                on_retry=_record_retry,
            )
        except Exception as e:
            raise ModelGenerateError(
                f"API 调用失败，共尝试 {attempts_made} 次: {e}"
            ) from e

        self._cache_store(prompt, result, cache_key)
        return result

    @property
    def request_count(self) -> int:
        """请求次数"""
        return self._request_count
    
    @property
    def error_count(self) -> int:
        """错误次数"""
        return self._error_count

    @property
    def retry_count(self) -> int:
        """累计发生的重试次数（每次「等待后重发」计 1，不含首次调用；A66）"""
        return self._retry_count

    @property
    def retry_wait_seconds(self) -> float:
        """累计因重试而等待的总秒数（退避与服务端 `Retry-After` 两支都算；A66）"""
        return self._retry_wait_seconds

    @property
    def total_generate_seconds(self) -> float:
        """真实 API 调用的累计耗时（秒；不含缓存命中与退避等待；2026-10-24）"""
        return self._total_generate_seconds

    def reset_stats(self):
        """重置统计信息"""
        with self._lock:
            self._request_count = 0
            self._error_count = 0
            self._retry_count = 0
            self._retry_wait_seconds = 0.0
            self._total_generate_seconds = 0.0
    
    def close(self):
        """关闭连接

        用 getattr 兜底：__init__ 在赋值 _session 之前就抛异常（例如子类校验
        密钥失败）时，对象仍会被 GC 回收并触发本方法，直接访问 self._session
        会再抛 AttributeError 并污染解释器退出流程。
        """
        session = getattr(self, "_session", None)
        if session is not None:
            try:
                session.close()
            except Exception:  # 关闭失败不应影响回收
                logger.debug("关闭 HTTP 会话失败", exc_info=True)
            self._session = None

    def __del__(self):
        """析构函数

        析构中抛出的异常会被解释器忽略并打印，但会干扰测试（pytest 会报
        PytestUnraisableExceptionWarning），因此这里整体兜底。
        """
        try:
            self.close()
        except Exception:
            pass
