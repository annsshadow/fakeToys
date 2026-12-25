# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""配置管理模块"""

import logging
import os
import yaml
from dataclasses import dataclass, field, fields
from typing import Any, Dict, Optional
from pathlib import Path
from .exceptions import ConfigError, DataValidationError
from .logging_setup import (apply_logging_config, assert_format_renderable,
                            level_number)
from .retry import MAX_RETRY_AFTER
# 三张封闭清单的**权威所在模块**（L82 / A118 余四节）。为什么这里能直接 import
# 而不走 `MODEL_TYPES` 那套「本地抄一份 + 测试钉两集相等」的先例：那一先例是被
# 循环导入逼出来的（`models/factory.py` 要 `from ..config import ModelConfig`），
# 而 `export_enhanced` / `rag` / `vector` 三个模块都不 import 本模块（两解释器实测），
# 于是清单可以只有一份。把清单抄进本模块 = 亲手造出 A77 要封的那个洞。
from .export_enhanced import ExportFormat
from .rag import SUPPORTED_FORMATS
from .vector import SUPPORTED_BACKENDS
from .validation import (is_blank_string, require_bool, require_choice,
                         require_chunk_window, require_count, require_ratio,
                         require_ratio_list,
                         require_seconds, require_string, require_string_list)

# `augmentation` / `web` 两节的取值区间。**校验器与运行时判据共用这一批常量**：
# A77 的根因就是同一个上界在两边各抄一遍（抄完还漏），一边改了另一边不知道，
# 于是出现「校验器独有天花板」（`validate-config` 报红的配置其实跑得起来）与
# 「运行时独有判据」（绿灯跑进流水线才炸）两种症状。区间留在这里而不是校验器里，
# 因为它们是配置对象自己的契约 —— 不经 `validate-config` 的 SDK 直构同样要认。
VARIANTS_PER_SEED_RANGE = (1, 100)
NUM_THREADS_RANGE = (1, 100)
AUTO_SAVE_INTERVAL_MIN = 1
MAX_RETRIES_RANGE = (0, 20)
RETRY_DELAY_RANGE = (0.0, 60.0)
# 单次请求超时（秒）的区间（A74）。下界 1 不是防手滑，是实测出来的硬界：
# `requests` 对 `timeout=0` 抛 `ValueError: Attempted to set connect timeout to 0,
# but the timeout cannot be set to a value less than or equal to 0`（L71 实测，
# py314 + 本机 requests），而它发生在**第一次生成调用**上，症状是「校验绿灯的
# 配置在几小时后跑炸」。上界 600 与 `docs/projects/augmentor/10-部署指南.md:226-227` 的 nginx
# `proxy_read_timeout 600s` 对齐 —— 客户端等得比网关还久没有意义，只会把
# 「网关已断」读成「模型很慢」。
REQUEST_TIMEOUT_RANGE = (1.0, 600.0)
# 单次请求超时的**唯一**默认档（A74）。取改前六个硬编码里的最大值（ollama 120，
# claude / gemini / openai / ernie 推理都是 60），而不是取「最常见的那档」：三值
# 口径要收敛成一值，方向只能朝「不新增任何一次超时截断」那侧 —— 被掐短是崩溃面，
# 被放长只是失败路多等，代价不对称。
# 这一档同时是 `AugmentationConfig` 的字段默认值与模型后端的类默认值：两边都
# **引用**本常数而不各自重抄（A77 的教训：抄第二份就等于给「两处悄悄不同」留位置）。
DEFAULT_REQUEST_TIMEOUT = 120.0
# 模型条目里三个采样键的取值区间（A113 / L72）。与上面那批同级：**校验器规格与
# `ModelConfig.__post_init__` 共用这几个常数**，不在 `config_validator` 里重抄一遍
# （A77 的根因就是同一条界抄两处，抄完还漏）。
#
# `temperature` 上界取 2.0 是「四家公开契约里最宽的那档」（OpenAI / Gemini 0-2、
# Claude 0-1、ERNIE 0-1），它**不是崩溃界**：`base.py` 只把它 `repr()` 进缓存键、
# 五个后端只把它塞进请求体，实测改前 `temperature: 999` 三面全绿（Temp
# `l72q/probe_before.json`），代价是请求被服务端拒成 400、再被 `classify_error`
# 读成「后端不可用」。判在 2 的**代价如实记**：ollama 一档（llama.cpp）本地不夹
# 这个值，于是「今天跑得起来的 >2 写法」本轮起加载即拒 —— 与本仓既有口径同类，
# `num_threads ≤ 100`、`variants_per_seed ≤ 100` 也不是崩溃界，而是「越界即无意义」
# 的天花板；要写 >2 在本仓没有合法表达。
TEMPERATURE_RANGE = (0.0, 2.0)
# `top_p` 的界取闭区间 0-1：上界 1 是各家一致；下界**含 0** 是刻意的松弛 —— 「0 是否
# 等价于关闭 nucleus 采样」五家说法不一致（有的直接拒），本地无从裁定，而 `< 0`
# 才是无争议的坏值。判据族的 `require_ratio` 默认闭区间与此一致，不为其开特例。
TOP_P_RANGE = (0.0, 1.0)
# `max_output_tokens` 只判下界与「必须是整数」，**不设上界**（A113 行的口径决定）：
# 五家的上限各不相同且随模型而变，任何本地天花板都是凭空造的第二个权威；实测它
# 只进请求体与缓存键（`grep max_output_tokens augmentor/` 五后端各 1 处 + `base.py:289`），
# 不参与任何分配或循环 ⇒ 越大的代价是「服务端拒」，与 `max_retries` 那种
# 「越界 = 本地量级失控」不同类。下界 1 与整型两刀都要：实测 `0` / `-5` / `2048.5` /
# `True` 改前全部原样进 HTTP body。
MAX_OUTPUT_TOKENS_MIN = 1
# `models.<名字>.type` 的封闭清单（A115 / L74）。三个消费者：本模块的
# `ModelConfig.__post_init__`、`config_validator.MODEL_ENTRY_FIELDS` 的
# `choices` 规格、`models/factory.py` 那句「支持的类型」文案。
#
# 为什么清单不住工厂而住这里：真正的权威是工厂那张「类型名 → 后端类」的
# 分发表，但 `factory.py` 本身要 `from ..config import ModelConfig`，
# 反过来 import 会成循环导入。于是这里与工厂各持一份、由
# `tests/unit/test_model_type_choices_l74.py` 把「两集相等」钉成断言
# （形状同 `MAX_RETRY_AFTER` / `LOGGING_LEVELS`：一处定义，两侧共引）。
#
# `ernie` **不是**合法取值：类叫 `ERNIEBackend`、出厂模板里那条也叫
# `ernie`，但它的 `type` 写的是 `baidu`；`models.default: ernie` 那一行
# 更不是 type，它是「默认用哪个条目名」的指针（`load_config` 里
# `name == 'default'` 直接跳过）。这两个混淆是本条缺陷存在的原因。
MODEL_TYPES = ("baidu", "openai", "ollama", "claude", "gemini")
# OpenAI 兼容后端的推理强度档（qwen3.5-4b 等推理模型默认把 max_tokens 全花在
# reasoning_content、content 为空；显式 `none` 才直接出正文）。
REASONING_EFFORT_CHOICES = ("none", "low", "medium", "high")
# 模型条目的消息占位前缀（A120 / L75）。`ModelConfig.__post_init__` 不知道自己挂在
# 哪个条目名下 —— 条目名是 `load_config` 那一层的局部变量，而 dataclass 手里只有
# `self`。改前两面的不对称是：静态面按点分路径报错、天然带条目名，运行时那一律写死
# `models.<名字>.xxx` ⇒ 一份有两个坏条目的配置里两次抛错的消息**逐字相同**（实测
# `Temp/l75q/before.json`：`bad-temp-entryA` 与只有一条时同串）。症状不是判错而是
# 「判对了但指不出位置」。修法只搬文案、不动判据：判据仍在 dataclass（唯一权威），
# 加载层捕获后把这一串换成 `models.<真条目名>`。
MODEL_ENTRY_PLACEHOLDER = "models.<名字>"
# `quality` / `dedup` 两节评分阈值的闭区间（A118 / L76）。同一道界此刻住在三个地方，
# 所以它必须只有一个产地：
# - 校验器那一侧早就写了（`quality.threshold` 的规格历史上是**裸数字** `0.0/1.0`），
#   本轮把它换成引这两个常数；`dedup.threshold` 此前**根本没有规格**，本轮补上。
# - 运行时那一侧：`dedup.Deduplicator.__init__` 自己判 `< 0 or > 1` 并抛 `DedupError`
#   （改前那是唯一一道界，但它发生在**建对象时**而不是**读配置时**，且对非数值直接
#   `TypeError`）；`quality` 那一侧改前**两侧都没有**界，实测 `threshold=5.0` 让
#   闸门对任何样本恒判不通过、`-1.0` 让闸门静默失效（`total >= -1.0` 永真）。
# 取 0-1 闭区间是因为「总分是三档 0-1 指标按和为 1 的权重加权」⇒ 阈值落在 [0,1]
# 之外没有任何可读语义。与 `dedup` 那一支的**既有**判据逐字同集合（含两端），
# 所以对齐它不会改变任何一份今天能加载的配置。
QUALITY_THRESHOLD_RANGE = (0.0, 1.0)
DEDUP_THRESHOLD_RANGE = (0.0, 1.0)
# `export` / `vector` / `rag` 三节里「值有一张封闭名单」的四键（`export.default_format`、
# `export.formats` 的元素、`vector.backend`、`rag.default_format`）的清单（A118 / L82）。
# 三条都是**推导**而不是重抄：产物与权威同在一个对象上（枚举成员 / 两个模块级清单），
# 所以本模块与 `config_validator` 之间没有「两集相等」需要测试来钉 —— 它们本来就是同一个
# `tuple`。这与 `MODEL_TYPES` 那一先例的差别只在「有没有循环导入」，不在口味。
EXPORT_FORMATS = tuple(fmt.value for fmt in ExportFormat)
RAG_FORMATS = tuple(SUPPORTED_FORMATS)
VECTOR_BACKENDS = tuple(SUPPORTED_BACKENDS)
# `vector.dimension` 的下界（A118 / L82）。与 `MAX_OUTPUT_TOKENS_MIN` 同一形状：
# 只判下界不判上界，且两侧（`VectorConfig.__post_init__` 与
# `config_validator.KNOWN_FIELDS`）共引本常数。**下界是 1 而不是 0** 的实证来自消费方：
# `create_vector_db('faiss', dimension=0)` 改前就抛 `VectorError: 向量维度必须为正整数`
# —— 界本来就有，只是站在建库那一天，本轮把它搬到读配置时并给静态面同一条。
VECTOR_DIMENSION_MIN = 1
PORT_RANGE = (1, 65535)
RATE_LIMIT_MIN_REQUESTS = 0
RATE_LIMIT_MIN_WINDOW_SECONDS = 0.0
# `web.max_upload_bytes` 的下界（L87 / A149）。**下界是 1 而不是 0**：0 有两种人话
# 读法（「一条都不收」/「不设上限」），而这一格管的是内存与磁盘的边界，不能靠读法
# 决定后果 —— 想放宽就写个大数，想收紧就写个小数，`0` 与负数当场拒。
MAX_UPLOAD_BYTES_MIN = 1

logger = logging.getLogger(__name__)


def _reject_null_fields(section: str, obj: Any,
                        names: Optional[tuple] = None) -> None:
    """配置对象的字段没有「未提供」这种状态：空值就是 `None`。

    实测（L51 改前）YAML 写 `web: {port: }` 之后 `load_config` 把 `None` 原样放进
    字段，而校验器对同一批空值逐个报「类型错误: 期望 int, 实际 NoneType」⇒ 不判
    就是「校验器判红的配置照样能加载」，且下游 `Path(str(p))` 会把 `None` 变成一
    个**名叫 `None` 的白名单根目录**。

    `names` 是可选的白名单（L72 / A113 加）：只在这几个字段上判 null。它是给
    `ModelConfig` 用的 —— 模型条目里 `api_key` / `secret_key` / `base_url` 的 `None`
    与空串是**合法状态**（ollama 就没有 api_key，实测出厂模板给的是 `''`），
    `request_timeout` 的 `None` 更是「不覆盖全局档」这一档本身，所以那一节不能
    整节套用本判据，只能点名判采样三键。

    整节推导那一支**只看 `init` 字段**（A126 / L78）：非 init 字段的值是算出来的，
    用户既写不出它、也就没有「写了键却没给值」这一档。改前它照判，实测（本地探针类，
    见 `Temp/l78q/perf_a126.json` 每跑 `verdicts` 里的 `non-init-None` 档）抛的是
    `probe.derived 不能是 null（配置里写了这个键却没有给值）` —— 一句**指向不存在的
    用户笔误**的报错。过滤写在「值确实是 `None`」之后而不是循环开头，是同进程 A/B 的
    结果：开头那两种写法（每次新建名单 / 每字段查表）让 `AppConfig()` 分别慢
    +15.98 % / +16.18 % 与 +6.23 % / +6.65 %（改后连两跑），本写法与改前打平（同两跑
    −2.14 % / −0.38 %，9 个交替块里 2~3 块略慢 ⇒ 只敢说打平，不说「每轮更快」）。
    逐字读数只住 `Temp/l78q/perf_a126.json` 的 `runs` 键（注释里的差额以最后两跑为准）。
    """
    fields_map = obj.__dataclass_fields__
    for name in (fields_map if names is None else names):
        if getattr(obj, name) is not None:
            continue
        if names is None and not fields_map[name].init:
            continue
        raise DataValidationError(
            f"{section}.{name} 不能是 null（配置里写了这个键却没有给值）"
        )


@dataclass
class ModelConfig:
    """模型配置"""
    type: str
    api_key: Optional[str] = None
    secret_key: Optional[str] = None
    base_url: Optional[str] = None
    model: str = "default"
    temperature: float = 0.99
    top_p: float = 0.95
    max_output_tokens: int = 2048
    # 该模型的单次请求超时（秒），覆盖 `augmentation.request_timeout` 的全局档。
    # `None` 是合法值且**有意为之**：本节与 `api_key` 同族允许「未提供」，因为它
    # 走的是 `conf.get(..., None)` 而非 `_load_section`，没有「写了键没给值」的
    # 混淆面（那个判据在 `augmentation` 节由 `_reject_null_fields` 守）。
    request_timeout: Optional[float] = None
    # 仅 OpenAI 兼容后端透传；`None` 时不进请求体，其它后端不受影响。
    reasoning_effort: Optional[str] = None

    def __post_init__(self):
        """模型条目的取值判据（L71 / A74 + L72 / A113 + L74 / A115 + L75 / A114）。

        运行时这一侧的界全部引本模块常数（`TEMPERATURE_RANGE` / `TOP_P_RANGE` /
        `MAX_OUTPUT_TOKENS_MIN` / `REQUEST_TIMEOUT_RANGE`），静态那一侧的规格
        （`config_validator.MODEL_ENTRY_FIELDS`）引的是同一批 —— A77 立的规矩：
        一条界只住一个地方，两侧同批改，否则就会长出「校验器绿、加载时抛」或
        反过来。为什么必须在**这里**判而不是等后端：实测五个后端只是把这三个值
        塞进请求体（`temperature` / `top_p` / `max_output_tokens` 各 5 处），
        坏值的症状是「服务端 400 → `classify_error` 读成后端不可用」，真因永远
        看不见（L71 取证，Temp `l72q/probe_before.json` 十五例改前全绿）。

        `None` 的读法**按键分档**，不是整节统一：采样三键的 `null` 拒（它们有默认值，
        写了键不给值是手滑，与 `augmentation` 节同一口径），而 `request_timeout`
        的 `None` 是「本模型不覆盖全局档」这一档本身，必须放行（`require_seconds`
        对 `None` 短路）。

        消息里的 `models.<名字>` 一律是 `MODEL_ENTRY_PLACEHOLDER`（A120）：本方法拿不到
        条目名，加载层在换名之后再往上抛。
        """
        if self.type not in MODEL_TYPES:
            # 封闭清单而不是区间：`type` 是模型条目里唯一一个「值有一张名单、
            # 两侧都不判」的键。改前实测 `type: openaii` 构造成功，工厂抛
            # `ConfigError` 之后被 `pipeline._init_components` 那个
            # 「模型没配好就降级」的 `except Exception` 吞掉 ⇒
            # `model_backend = None`，服务照起、日志只有一条 WARNING。
            # 空串一并拒：它是 `load_config` 对「这条没写 type」的回落值
            # （`config.py` 里 `conf.get('type', '')`），语义上就是没配。
            raise DataValidationError(
                f"{MODEL_ENTRY_PLACEHOLDER}.type 不支持: {self.type!r}。"
                f"支持的类型: {', '.join(MODEL_TYPES)}"
            )
        # `model` 是第二个「值没有任何判据」的键（A114 的 `model` 分支）。改前实测
        # `model: ''` / `model:`（null）/ `model: 123` / `model: true` 四形状**两侧全绿**
        # （`Temp/l75q/before.json` 的 `model_shapes` 档），而它是要直发后端的：
        # openai / claude / ollama 的请求体带 `"model": ""`，gemini 更糟 —— 模型名在
        # **URL 里**，实测得到 `.../v1beta/models/:generateContent`。症状与 A113 同族：
        # 换回一条服务端 400，真看不见是配置。
        # 只判「在场值」的形状，**不**判必填：条目不写 `model` 时由 dataclass 的默认档
        # 兜住（`_model_entry`，A114 的单一权威），而把「必须有」判上去会凭空拒掉
        # baidu 那一档 —— `ERNIEBackend` 从不读 `config.model`（端点写死，新记 A121）。
        require_string(f"{MODEL_ENTRY_PLACEHOLDER}.model", self.model)
        _reject_null_fields(MODEL_ENTRY_PLACEHOLDER, self,
                            ("temperature", "top_p", "max_output_tokens"))
        lo, hi = TEMPERATURE_RANGE
        require_ratio(f"{MODEL_ENTRY_PLACEHOLDER}.temperature", self.temperature,
                      minimum=lo, maximum=hi)
        lo, hi = TOP_P_RANGE
        require_ratio(f"{MODEL_ENTRY_PLACEHOLDER}.top_p", self.top_p, minimum=lo, maximum=hi)
        require_count(f"{MODEL_ENTRY_PLACEHOLDER}.max_output_tokens",
                      self.max_output_tokens, minimum=MAX_OUTPUT_TOKENS_MIN)
        lo, hi = REQUEST_TIMEOUT_RANGE
        require_seconds(f"{MODEL_ENTRY_PLACEHOLDER}.request_timeout",
                        self.request_timeout, minimum=lo, maximum=hi)
        if self.reasoning_effort is not None:
            if (not isinstance(self.reasoning_effort, str)
                    or self.reasoning_effort not in REASONING_EFFORT_CHOICES):
                raise DataValidationError(
                    f"{MODEL_ENTRY_PLACEHOLDER}.reasoning_effort 不支持: "
                    f"{self.reasoning_effort!r}（支持: {', '.join(REASONING_EFFORT_CHOICES)}）"
                )


@dataclass
class AugmentationConfig:
    """增强配置"""
    variants_per_seed: int = 5
    num_threads: int = 40
    auto_save_interval: int = 10
    max_retries: int = 3
    retry_delay: float = 1.0
    # 服务端 `Retry-After` 那一支的等待上限（秒）。只能夹小不能放大：
    # retry.MAX_RETRY_AFTER（300 s）是对外承诺的天花板，判据两处一致。
    max_retry_wait: float = 300.0
    # 退避的随机抖动比例（0-1，闭区间）。默认 0 ⇒ 各档等待与接参前逐字相同；
    # 非 0 会把退避一支的最坏等待上界放大为 max_delay × (1 + 本值)。
    retry_jitter: float = 0.0
    # 单次请求超时（秒）的全局档（A74）。默认值与判据上界都引本模块常数，
    # 后端类级默认值引同一个（`DEFAULT_REQUEST_TIMEOUT` 的注释解释了为什么是 120
    # 而不是 60）。各模型可用 `models.<名字>.request_timeout` 单独覆盖；ernie 换
    # token 那一支**不吃这两档**，它有自己的类常数 10 s —— token 换取本就该短，
    # 与推理共用一个数会把它放大到 12 倍（A74 收口时明确拍下的独立参数）。
    request_timeout: float = DEFAULT_REQUEST_TIMEOUT

    def __post_init__(self):
        """运行时判据（L51 / A77 + A82）：区间与校验器规格逐个同源。

        改前这一节只有校验器那一半：实测 `AugmentationConfig(max_retries=10**6,
        retry_delay=10**6, retry_jitter=50.0)` 无判据构造成功，而校验器对同一批值
        报 6 条错 ⇒ 不经 `validate-config` 的写法拿到的是「报红的配置其实跑得
        起来」，按 §3.24 的等待公式那是 999,999 × 300 s ≈ 83,333 h 的最坏预算。
        `auto_save_interval` 是本轮新立的两侧同判（改前两侧**都**没有判据：实测
        0 与 −1 都和 1 逐字同答，20 条样本各触发 20 次增量存盘，默认档 10 只 2 次）。
        """
        _reject_null_fields("augmentation", self)
        lo, hi = VARIANTS_PER_SEED_RANGE
        require_count("augmentation.variants_per_seed", self.variants_per_seed,
                      minimum=lo, maximum=hi)
        lo, hi = NUM_THREADS_RANGE
        require_count("augmentation.num_threads", self.num_threads,
                      minimum=lo, maximum=hi)
        require_count("augmentation.auto_save_interval", self.auto_save_interval,
                      minimum=AUTO_SAVE_INTERVAL_MIN)
        lo, hi = MAX_RETRIES_RANGE
        require_count("augmentation.max_retries", self.max_retries,
                      minimum=lo, maximum=hi)
        lo, hi = RETRY_DELAY_RANGE
        require_seconds("augmentation.retry_delay", self.retry_delay,
                        minimum=lo, maximum=hi)
        require_seconds("augmentation.max_retry_wait", self.max_retry_wait,
                        minimum=0.0, maximum=MAX_RETRY_AFTER)
        require_ratio("augmentation.retry_jitter", self.retry_jitter)
        lo, hi = REQUEST_TIMEOUT_RANGE
        require_seconds("augmentation.request_timeout", self.request_timeout,
                        minimum=lo, maximum=hi)


@dataclass
class QualityConfig:
    """质量评分配置"""
    enabled: bool = True
    threshold: float = 0.6
    weights: list = field(default_factory=lambda: [0.3, 0.4, 0.3])

    def __post_init__(self):
        """运行时判据（A118 / L76）：开关与阈值两键两侧同判。

        改前这一节是 A118 名单里最要紧的一处「契约面有旋钮、加载面零判据」：实测
        （`Temp/l76q/before.json`，提交态 b63648018；**Python 字典面**读数 —— 值直接
        喂给 `_load_section`，YAML 的拼法差异见 `validation.require_bool` 文案）

        - `enabled: 'no'` 加载放行，字段值是字符串 `'no'` ⇒ 下游 `if config.quality.enabled:`
          按真值走，用户想关掉的闸门**关不掉**，而 `validate_config` 对同一条报
          「期望布尔类型, 实际 str」⇒ 校验红 / 加载绿。
        - `threshold: 5.0` 加载放行，实测三档各 0.5 的样本总分 0.5 判 `passed=False`
          ⇒ 闸门把所有数据判成不合格（与 A118 当初记的「放行全部低质数据」正好相反，
          那一支是 `threshold: -1.0`：`0.5 >= -1.0` 永真 ⇒ 闸门静默失效）。两个方向
          都是「配置写错一个数字，产物整体反掉」，且都不出声。
        - `threshold: 'x'` / `threshold:`（null）不在加载面出声，而是晚到 `score()`
          里抛 `TypeError: '>=' not supported between instances of 'float' and 'str'`
          ——报错点离笔误隔了一整个流水线。

        `weights` 只判 null：形状与「和为 1」那两条判据的权威住在 `quality.QualityScorer`
        权威改前在组件层两行手抄（`len != 3` / `abs(sum - 1) > 0.01`），在此再抄就是
        A77 禁止的第二份权威；其洞（`weights: 'abc'` / `[-1.0, 2.0, 0.0]`）记在 A124。
        A124 已由 L153 收口：判据搬进 validation 族（`require_ratio_list`），本层与组件层
        共引同一份。
        """
        _reject_null_fields("quality", self)
        require_bool("quality.enabled", self.enabled)
        lo, hi = QUALITY_THRESHOLD_RANGE
        require_ratio("quality.threshold", self.threshold, minimum=lo, maximum=hi)
        # A124 收口（L153，B223）：weights 形状判据与组件层共引同一份 require_ratio_list
        # （改前配置层只判 null：'abc' / [-1.0, 2.0, 0.0] / [True, True, False] 加载面全放行）
        require_ratio_list("quality.weights", self.weights)


@dataclass
class DedupConfig:
    """去重配置"""
    enabled: bool = True
    threshold: float = 0.9

    def __post_init__(self):
        """运行时判据（A118 / L76）：与 `Deduplicator` 的既有那道界同集合、出声更早。

        这一节改前**有**判据，但只在建对象时：`dedup.threshold=1.7` 得到
        `DedupError: 阈值必须在 0-1 之间`（消息可行动），而 `dedup.threshold='x'`
        绕过它 —— `if threshold < 0 or threshold > 1` 在字符串上直接
        `TypeError: '<' not supported between instances of 'str' and 'int'`，
        同样是「报错点离笔误一整条流水线」。`enabled` 的非布尔写法今天靠真值判断：
        `0` / `'0'` / `'false'` / `[]` 四种写法两种语义（假 / 真 / 真 / 假），其中
        两种与用户写的字面意思相反；`0` 那一档只是**碰巧**对上意图（真值表与 YAML
        拼法的差异由 `validation.require_bool` 的文案统一记录）。

        判据取 `DEDUP_THRESHOLD_RANGE` 的闭区间，与 `Deduplicator.__init__` 的
        `< 0 or > 1` 对**数值**恰好同集合（含两端），所以补这一步不会改变任何一份
        今天能加载的配置；两边判决的等判由测试逐值钉住，不是这里的一句断言。
        那一支判据对 `bool` 与 `NaN` 是漏的（`nan < 0` 与 `nan > 1` 都是 `False` ⇒
        NaN 一路走到 `dist >= threshold` 上恒假，去重整条静默失效；实测
        `Temp/l76q/parity.json`），本轮**只**在配置侧挡住，消费侧那一洞另立 A125。
        """
        _reject_null_fields("dedup", self)
        require_bool("dedup.enabled", self.enabled)
        lo, hi = DEDUP_THRESHOLD_RANGE
        require_ratio("dedup.threshold", self.threshold, minimum=lo, maximum=hi)


@dataclass
class ExportConfig:
    """导出配置"""
    default_format: str = "jsonl"
    formats: list = field(default_factory=lambda: ["jsonl", "llama_factory", "alpaca", "sharegpt", "chatml"])

    def __post_init__(self):
        """导出节的取值判据（A118 余四节 / L82）。

        改前三面向（SDK 直构 / `load_config` / `POST /api/config`）对两键**全盲**，
        实测 20 档里本节三档全部静默通过（`Temp/l82q/before.json`：
        `default_format='xls'`、`formats='jsonl'`（标量）、`formats=['jsonl', 5]`）。
        代价不对称的地方是 `default_format`：它有一个真实消费方
        （`pipeline.py:115`），而坏值的症状不是「配置被拒」而是
        `Exporter(default_format='xls')` 抛 `ValueError: 'xls' is not a valid
        ExportFormat` —— 那**不是**领域异常，走 API 时会被兜底 `except Exception`
        读成 500 而不是 400。`formats` 今天无人读（A138），判它是把它从「将来接上
        就炸」换成「写的时候就报」，两键同一条界同一个清单。

        清单引 `EXPORT_FORMATS`（由 `export_enhanced.ExportFormat` 推导），本方法
        不写任何格式名 —— 一处定义，两侧共引（A77）。
        """
        _reject_null_fields("export", self)
        require_choice("export.default_format", self.default_format, EXPORT_FORMATS)
        require_string_list("export.formats", self.formats)
        for index, fmt in enumerate(self.formats):
            # 带下标的名字与静态面 `export.formats[i]` 同一指法（A120 的「判对了还要
            # 指得出位置」）：一份五项清单里写坏一项时，报错要说的是那一项。
            require_choice(f"export.formats[{index}]", fmt, EXPORT_FORMATS)


@dataclass
class ContextConfig:
    """对话上下文配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    num_turns: int = 3

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：轮数取正。

        改前两键四面零反馈：`num_turns: 0` 构造放行，`pipeline.py` 直读它喂给
        `context.py` 的 `range(self.num_turns - 1)`，对 0 与负数都答「零轮」⇒ 对话上下文
        整件静默失效（假零家族，L144 同式）。判在构造期，加载面自动吃到。
        """
        _reject_null_fields('context', self)
        require_bool('context.enabled', self.enabled)
        require_count('context.num_turns', self.num_turns, minimum=1)


@dataclass
class VersioningConfig:
    """版本管理配置"""
    enabled: bool = True
    storage_dir: str = "data/versions"
    auto_snapshot: bool = True
    #: A409：**保留份数**（不是删除份数）——自动快照这一路每跑一次增强就落一份
    #: **全量副本**，而这一族此前没有任何一侧封顶 ⇒ N 次增强在盘上留 N 份全量
    #: （实测 5 次 × 200 条 ⇒ 5 份完整副本）。封顶语义与备份族的 `max_backups`
    #: 同款：超出时删最旧的（删旧不拒新——拒新会让自动打点静默失败）。
    max_versions: int = 10
    #: A399：**保留条数**——`history.jsonl` 只追加不封顶 ⇒ 行数线性放大磁盘与
    #: 读取耗时（`get_history` 全量读进内存），而 `limit` 只省返回体积、不省读取。
    #: 与 `max_versions` 同款口径：超出时删最旧的。
    history_limit: int = 1000

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：目录名非空、两个开关是布尔。

        改前 `storage_dir: ''` 构造放行，`VersionManager` 拿 `Path('')` 去 mkdir 落在当前目录；
        `auto_snapshot: 'no'`（加引号档）在 `pipeline.py` 的 `if` 上恒真（`require_bool`
        docstring 同档）。`max_versions` 是份数，0 与负数都不放行（`require_count`
        下界 1）：「保留 0 份」与「留 10 份」无从分辨，而后果是不可逆删档。
        """
        _reject_null_fields('versioning', self)
        require_bool('versioning.enabled', self.enabled)
        require_string('versioning.storage_dir', self.storage_dir)
        require_bool('versioning.auto_snapshot', self.auto_snapshot)
        require_count('versioning.max_versions', self.max_versions, minimum=1)
        require_count('versioning.history_limit', self.history_limit, minimum=1)


@dataclass
class SamplerConfig:
    """主动学习配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    dimensions: list = field(default_factory=lambda: ["topic", "question_type", "length", "complexity"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：维度是字符串列表。

        改前写成标量 `topic` 会逐字符拆成 4 个「维度」（`require_string_list` 的立身案例同形）。
        本键今天没有产品消费方（属性面普查，L154 记入 B224），判据买「写时就报」不买崩溃。
        """
        _reject_null_fields('sampler', self)
        require_bool('sampler.enabled', self.enabled)
        require_string_list('sampler.dimensions', self.dimensions)


@dataclass
class ExpanderConfig:
    """领域扩展配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    strategies: list = field(default_factory=lambda: ["similar", "related", "scenario"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：策略是字符串列表。

        改前本键四面零反馈且无产品消费方（属性面普查，L154 / B224），标量 / 空白 / 混型档全静默放行。
        """
        _reject_null_fields('expander', self)
        require_bool('expander.enabled', self.enabled)
        require_string_list('expander.strategies', self.strategies)


@dataclass
class TrackerConfig:
    """效果追踪配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    metrics: list = field(default_factory=lambda: ["train_loss", "eval_accuracy", "perplexity"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：指标是字符串列表。

        改前本键四面零反馈且无产品消费方（属性面普查，L154 / B224），形状各档全静默放行。
        """
        _reject_null_fields('tracker', self)
        require_bool('tracker.enabled', self.enabled)
        require_string_list('tracker.metrics', self.metrics)


@dataclass
class VisualizationConfig:
    """可视化配置"""
    enabled: bool = True
    types: list = field(default_factory=lambda: ["wordcloud", "length_distribution", "topic_cluster", "timeline", "quality_distribution"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：图表类型是字符串列表。

        L339/A267 起 `types` 由 pipeline.visualize_dataset 与 CLI visualize 显式传给生成器；
        `quality_distribution` 仍需 scores，今天两个产品点都不给 ⇒ 该类恒跳过。
        """
        _reject_null_fields('visualization', self)
        require_bool('visualization.enabled', self.enabled)
        require_string_list('visualization.types', self.types)


@dataclass
class MultilingualConfig:
    """多语言配置"""
    enabled: bool = False
    default_target_lang: str = "en"
    supported_langs: list = field(default_factory=lambda: ["zh", "en"])
    translate_batch_size: int = 10

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：批尺寸取正、语言码与清单是字符串形状。

        改前 `translate_batch_size: 0` 是假零档（L144 同式：读处 `or` 回落会当「未传」），
        `supported_langs` 写成标量会逐字符拆成语言码，`default_target_lang: ''` 静默放行。
        """
        _reject_null_fields('multilingual', self)
        require_bool('multilingual.enabled', self.enabled)
        require_string('multilingual.default_target_lang', self.default_target_lang)
        require_string_list('multilingual.supported_langs', self.supported_langs)
        require_count('multilingual.translate_batch_size', self.translate_batch_size, minimum=1)


@dataclass
class RAGConfig:
    """RAG 训练数据配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    default_format: str = "llamaindex"
    chunk_size: int = 512
    chunk_overlap: int = 64

    def __post_init__(self):
        """RAG 节的取值判据（A118 余四节 / L82）。

        `chunk_size` / `chunk_overlap` 是本轮**唯一一条两侧都已有一半**的界：
        `rag.RAGFormatter.__init__` 早就判了 `overlap >= size`，但它只判关系不判
        正负，实测 `-1` 配 `-5` 构造成功、`chunk_text()` 对 200 字符产出 1 块 199
        字符（分块整件静默失效，见 `Temp/l82q/before.json` 的 `consumers` 档）。
        现在那一判据搬进 `validation.require_chunk_window`（三刀：下界 1、下界 0、
        再比关系），本节与 `RAGFormatter` 调的是同一个函数，所以「配置绿、建对象时
        抛」的缝与「两处界各自漂」同时封掉。

        `default_format` 的清单引 `RAG_FORMATS`（= `rag.SUPPORTED_FORMATS`）。本节
        该键今天无消费方（A138），而 `RAGFormatter.format(..., fmt)` 对未知格式是
        抛领域异常的，所以这条界只买「写时就报」这一件事，不买崩溃。
        """
        _reject_null_fields("rag", self)
        require_bool("rag.enabled", self.enabled)
        require_choice("rag.default_format", self.default_format, RAG_FORMATS)
        require_chunk_window("rag.chunk_size", self.chunk_size,
                             "rag.chunk_overlap", self.chunk_overlap)


@dataclass
class EvaluationConfig:
    """模型评估配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    metrics: list = field(default_factory=lambda: ["bleu", "rouge_l", "similarity"])
    generated_field: str = "output"
    reference_field: str = "output"

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：参考字段名非空、指标是字符串列表。

        `reference_field` 写空串 ⇒ 评估器取错字段静默评分（改前四面零反馈，本键亦无
        产品消费方，属性面普查 L154 / B224）。L220 起本节的字段名两键都有产品读者
        （`/api/dataset/evaluate` 的省略支路），空串的后果从「静默」升级为「取错列」。

        `generated_field` 是 L220 与 `reference_field` 一起补的对称键：只接参考侧会让
        「生成侧跟硬编码、参考侧跟配置」两种默认并存，而它们在同一条请求模型上。
        """
        _reject_null_fields('evaluation', self)
        require_bool('evaluation.enabled', self.enabled)
        require_string_list('evaluation.metrics', self.metrics)
        require_string('evaluation.generated_field', self.generated_field)
        require_string('evaluation.reference_field', self.reference_field)


@dataclass
class VectorConfig:
    """向量数据库配置"""
    enabled: bool = False
    backend: str = "faiss"
    dimension: int = 384
    storage_dir: str = "data/vectors"
    collection: str = "default"

    def __post_init__(self):
        """向量节的取值判据（A118 余四节 / L82）。

        本节是四节里「界已经存在、只是站错了地方」最明显的一个：两个消费点都在
        **用到它的那一天**才判 ——
        - `create_vector_db('nonsense')` ⇒ `VectorError: 不支持的向量数据库后端`
        - `create_vector_db('faiss', dimension=0)` ⇒ `VectorError: 向量维度必须为正整数`

        而实测 `vector.backend: nonsense` / `dimension: 0` / `dimension: -384` /
        `dimension: '384'` 四档在三面上**全部静默通过**（`Temp/l82q/before.json`），
        端点照样回 200 ⇒ 症状从「配置写错」变成「流水线跑到建库那一步才炸」，
        中间隔着一次完整的数据增强。本轮把两条界搬到读配置时，清单与下界一律
        **引**既有权威（`VECTOR_BACKENDS` 推导自 `vector.SUPPORTED_BACKENDS`，
        `dimension` 的下界是本模块的 `VECTOR_DIMENSION_MIN`，静态规格也引它），
        不新造数值。

        `dimension` **不设上界**：与 `MAX_OUTPUT_TOKENS_MIN` 同一条理由 —— 真正的
        天花板由所选嵌入模型决定，本地造第二个权威只会拒掉合法的高维模型。
        """
        _reject_null_fields("vector", self)
        require_bool("vector.enabled", self.enabled)
        require_choice("vector.backend", self.backend, VECTOR_BACKENDS)
        require_count("vector.dimension", self.dimension,
                      minimum=VECTOR_DIMENSION_MIN)
        require_string("vector.storage_dir", self.storage_dir)
        require_string("vector.collection", self.collection)


@dataclass
class MultimodalConfig:
    """多模态数据配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    image_extensions: list = field(default_factory=lambda: [".jpg", ".jpeg", ".png", ".bmp", ".webp"])
    audio_extensions: list = field(default_factory=lambda: [".wav", ".mp3", ".flac", ".ogg", ".m4a"])

    def __post_init__(self):
        """多模态节的取值判据（A118 余四节 / L82）。

        本节只判**形状**，不判元素语义，这是与上面两节刻意不同的一档。改前实测
        `image_extensions='.jpg'`（写成标量）与 `audio_extensions=[None]` 两档
        三面全盲；前者会按字符拆成 `.` `j` `p` `g` 四个「扩展名」，与 `data_roots`
        拆成四个根目录同形（`require_string_list` 的立身案例），所以两键都套用
        列表形状判据。但「扩展名必须以 `.` 开头」这一刀**不在这里判**：它是
        消费方的匹配语义（`Path.suffix` 带的就是点），本仓今天还没有读这两键的
        产品消费者（A138），在没有判决的地方先造一条界，就是校验器当年那些
        「独有的天花板」（A77 的反面）—— 那一洞连着清单一起等接线时同批改。
        """
        _reject_null_fields("multimodal", self)
        require_bool("multimodal.enabled", self.enabled)
        require_string_list("multimodal.image_extensions", self.image_extensions)
        require_string_list("multimodal.audio_extensions", self.audio_extensions)


@dataclass
class BenchmarkConfig:
    """数据质量基准配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    baseline_file: str = "data/benchmark_baseline.json"
    metrics: list = field(default_factory=lambda: ["pass_rate", "avg_total_score", "diversity", "duplication_rate"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：三键是 `cli` 基准子命令直读的两半。

        `metrics` 的消费方（`benchmark.py`）期待字符串列表、逐项对 `SUPPORTED_METRICS`
        判成员；改前标量 / 空白 / null 档全静默进加载面，坏值要等 CLI 跑基准那天才出声。
        """
        _reject_null_fields('benchmark', self)
        require_bool('benchmark.enabled', self.enabled)
        require_string('benchmark.baseline_file', self.baseline_file)
        require_string_list('benchmark.metrics', self.metrics)


@dataclass
class ActiveLearningConfig:
    """主动学习循环配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    strategy: str = "uncertainty"
    batch_size: int = 50
    max_iterations: int = 10

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：批与轮数取正、策略名非空。

        本键今天没有产品消费方（属性面普查，L154 / B224），但 `batch_size: 0` 与
        `max_iterations: 0` 是假零家族的两档（L144 同式），按「要多少轮」读法一次判掉。
        """
        _reject_null_fields('active_learning', self)
        require_bool('active_learning.enabled', self.enabled)
        require_string('active_learning.strategy', self.strategy)
        require_count('active_learning.batch_size', self.batch_size, minimum=1)
        require_count('active_learning.max_iterations', self.max_iterations, minimum=1)


@dataclass
class FrameworkConfig:
    """LLM 框架集成配置"""
    enabled: bool = True  # L343/A271：与今天无条件在跑的行为对齐
    frameworks: list = field(default_factory=lambda: ["langchain", "llamaindex"])

    def __post_init__(self):
        """取值判据（A140 余 11 节 / L154）：框架清单是字符串列表。

        改前本键四面零反馈且无产品消费方（属性面普查，L154 / B224），形状各档全静默放行。
        """
        _reject_null_fields('frameworks', self)
        require_bool('frameworks.enabled', self.enabled)
        require_string_list('frameworks.frameworks', self.frameworks)


@dataclass
class WebConfig:
    """Web UI 配置"""
    port: int = 8000
    # t164：默认只绑回环。零配置可用（A347）只在本机成立；要让局域网/容器访问，
    # 显式写 0.0.0.0 并配 AUGMENTOR_API_KEY（否则写操作仍被传输闸限制在本机）。
    host: str = "127.0.0.1"
    static_dir: str = "web/dist"
    # 跨源默认**一个也不放行**：随包 UI 与后端同源（axios `baseURL: '/api'`、vite dev
    # 用 proxy），所以 CORS 头只对第三方浏览器客户端有意义。实测 starlette 1.6.0 在
    # `["*"] + credentials=True` 下会把请求方的 Origin **原样回显**并附
    # `access-control-allow-credentials: true`（预检一并放行）⇒ 任意网站都能带凭据读这个
    # API。需要跨源访问请显式列出白名单，见 config.yaml。
    cors_origins: list = field(default_factory=list)
    # 不带凭据：本仓 API 不用 cookie（`set_cookie` / `request.cookies` 全 0 命中），
    # 鉴权走 `X-API-Key` 头 ⇒ `allow_credentials` 对合法用法零收益、纯风险。
    cors_credentials: bool = False
    # REST API 允许访问的目录白名单。客户端传入的文件路径 resolve 后必须落在其中
    # 某个根目录内，否则返回 403。默认 `["data"]`，即只放行数据目录。
    # 相对路径的解析顺序：先在白名单各根目录内找已存在的文件（所以裸文件名可用），
    # 找不到才按**进程工作目录**解释（见 `api.deps.resolve_within_roots`）。
    # 写入必须显式给出白名单内的路径，例如 `data/xxx.json`。
    # 环境变量 AUGMENTOR_DATA_ROOTS（os.pathsep 分隔）优先级更高。
    data_roots: list = field(default_factory=lambda: ["data"])
    # 单次上传允许的最大字节数（`POST /api/data/upload` 的 multipart 文件部分）。
    # 默认 256 MiB 的定标依据（L87 现量）：仓内最大的数据集文件
    # `train_data_final.json` 是 3 596 159 B（≈3.4 MiB），默认档给它约 70 倍余量，
    # 因此**不会拦掉今天任何能成功的上传**。放大系数也实测过：8.4 MiB 的上传让
    # 进程峰值 RSS 比同尺寸的控制档高 34.8 MiB（约 4.1 倍），所以不设上限时
    # 一个客户端就能把服务端内存推到「它想给多少是多少」。上界只判下界不判：
    # 写一个天文数字是操作者自己的选择，与 `vector.dimension` 同形。
    max_upload_bytes: int = 256 * 1024 * 1024
    # 滑动窗口限流：窗口内单客户端最大请求数。0 表示关闭限流。
    rate_limit_max_requests: int = 300
    # 限流窗口长度（秒）
    rate_limit_window_seconds: float = 60.0
    # 免限流路径（前缀匹配）
    rate_limit_exempt_paths: list = field(
        default_factory=lambda: ["/api/health", "/docs", "/redoc", "/openapi.json"]
    )

    def __post_init__(self):
        """运行时判据（L51 / A80）：`web` 节管的是访问边界，不能只在显式校验时才判。

        L50 把这一节接上了校验器，但校验器只在跑 `validate-config` 时才动，于是
        两侧都还空着的那一半就是症状本身（全部改前实测）：

        - `data_roots: data`（写成标量）被逐字符拆成 `d/a/t/a` 四个根 ⇒ 数据端点
          一律 403，看起来像后端坏了；
        - `cors_origins: "https://api.corp.example"`（同样写成标量）交给 starlette
          后走的是**子串**匹配（1.6.0 与 1.2.1 同形）⇒ `https://api.corp`、
          `https://api` 这些**别的主机**被放行 —— 收紧意图拿到的是放宽结果；
        - `data_roots=[None]` 经 `Path(str(p))` 变成一个名叫 `None` 的白名单根；
        - `rate_limit_window_seconds=NaN` 让窗口永不滚动 ⇒ 超过阈值后**永久 429**，
          且 `retry_after()` 抛 `ValueError: cannot convert float NaN to integer`；
          写成负数则是限流静默关闭。

        区间常量与校验器那一侧同一批（见模块开头），所以「配了不生效」和「两边
        各判一套」这两件事同时被封住。
        """
        _reject_null_fields("web", self)
        lo, hi = PORT_RANGE
        require_count("web.port", self.port, minimum=lo, maximum=hi)
        require_string("web.host", self.host)
        require_string("web.static_dir", self.static_dir)
        require_string_list("web.cors_origins", self.cors_origins)
        # t164：CORS 白名单只收精确的 http(s) 源。`"*"` 让任意站点跨源读写本 API，
        # 非 http(s) 源（file://、扩展协议）交给 starlette 只会静默不匹配。
        for origin in self.cors_origins:
            if origin.strip() == "*":
                raise DataValidationError(
                    "web.cors_origins 不允许 \"*\"：任意站点都能跨源访问本 API；"
                    "请显式列出前端源的完整 origin（如 https://ui.example）"
                )
            if not origin.strip().lower().startswith(("http://", "https://")):
                raise DataValidationError(
                    f"web.cors_origins 的每一项必须是 http(s) 源，当前是 {origin!r}"
                )
        if not isinstance(self.cors_credentials, bool):
            raise DataValidationError(
                f"web.cors_credentials 必须是布尔值，当前是 "
                f"{self.cors_credentials!r}（{type(self.cors_credentials).__name__}）"
            )
        require_string_list("web.data_roots", self.data_roots)
        # `max_upload_bytes` 是本轮新键，判据不是补历史欠账而是防三种「配了等于没配」
        # 的现在式写法：`0`（两种读法里挑一种就会静默放开上限或静默拒绝一切）、
        # `-1`（负数比较恒成立 ⇒ 每个上传都被拒）、`true`（`bool` 是 `int` 的子类，
        # 不显式判就当 1 字节收下了）。`require_count` 三条都判，且与校验器共用
        # 同一个 `MAX_UPLOAD_BYTES_MIN`。
        require_count("web.max_upload_bytes", self.max_upload_bytes,
                      minimum=MAX_UPLOAD_BYTES_MIN)
        require_count("web.rate_limit_max_requests", self.rate_limit_max_requests,
                      minimum=RATE_LIMIT_MIN_REQUESTS)
        require_seconds("web.rate_limit_window_seconds",
                        self.rate_limit_window_seconds,
                        minimum=RATE_LIMIT_MIN_WINDOW_SECONDS)
        require_string_list("web.rate_limit_exempt_paths", self.rate_limit_exempt_paths)


@dataclass
class LoggingConfig:
    """日志配置（L57 / A97 起真的生效）

    三档默认值不是「想要的样子」而是**今天实际发生的样子**：CLI 进程里 root logger
    一个 handler 都没有，日志走 `logging.lastResort`，那是 WARNING 档 + `%(message)s`
    裸消息落 stderr。实测（Temp `l57/probe1.txt` P0/P1）按这三档装上 handler 之后同一条
    WARNING 的 stderr 逐字节不变 —— 所以「没写 `logging` 节」与「写了三档默认值」
    在两个面上同形。

    `file` 默认空串 = **不落文件**。相对路径按进程工作目录解释，父目录必须已存在。
    """
    level: str = "WARNING"
    file: str = ""
    format: str = "%(message)s"

    def __post_init__(self):
        """运行时判据：三键各有一个人话可执行的错法，且与校验器同一批判据

        - `level: INFORMATION`（看着像拼错的 INFO）⇒ 数值化失败，出声拒收。允许集
          只有 `logging_setup.LOGGING_LEVELS` 一份，`config_validator` 的 `choices`
          规格引的就是它。
        - `format: "%(nope)s"`（构造期合法、发一条才炸）⇒ 由
          `logging_setup.assert_format_renderable` 对着真 record 试渲染一次挡掉；
          同一个串在一个进程里只探一次（判据不省，省重复），理由见该函数 docstring。
        - `file: 1` / `file: null` ⇒ 类型判据。空串是**合法值**（= 不落文件），
          所以这里不能用拒空串的 `require_string`；`None` 由 `_reject_null_fields`
          挡（写了键没给值）。
        - `file: "   "` ⇒ 拒（A142 / L83）。这一档与上一条同处一个 `if` 链但方向相反：
          空串是「有意不落文件」，三个空格是「手滑」，而它落到 `RotatingFileHandler`
          上会**真创建一个名叫空格的文件**（L62 起那条边有轮转、有上限，但没有名字判据）。
          静态面共引同一个 `is_blank_string`，规格键是 `non_blank`。
        """
        _reject_null_fields("logging", self)
        require_string("logging.level", self.level)
        level_number(self.level)
        require_string("logging.format", self.format)
        assert_format_renderable(self.format)
        if isinstance(self.file, bool) or not isinstance(self.file, str):
            raise DataValidationError(
                f"logging.file 必须是字符串（空串 = 不落文件），当前是 "
                f"{self.file!r}（{type(self.file).__name__}）"
            )
        if is_blank_string(self.file):
            raise DataValidationError(
                f"logging.file 不能是纯空白字符串（空串 = 不落文件），当前是 "
                f"{self.file!r}"
            )


@dataclass
class AppConfig:
    """应用配置"""
    models: dict = field(default_factory=dict)
    default_model: str = "ernie"
    augmentation: AugmentationConfig = field(default_factory=AugmentationConfig)
    quality: QualityConfig = field(default_factory=QualityConfig)
    dedup: DedupConfig = field(default_factory=DedupConfig)
    export: ExportConfig = field(default_factory=ExportConfig)
    context: ContextConfig = field(default_factory=ContextConfig)
    versioning: VersioningConfig = field(default_factory=VersioningConfig)
    sampler: SamplerConfig = field(default_factory=SamplerConfig)
    expander: ExpanderConfig = field(default_factory=ExpanderConfig)
    tracker: TrackerConfig = field(default_factory=TrackerConfig)
    visualization: VisualizationConfig = field(default_factory=VisualizationConfig)
    multilingual: MultilingualConfig = field(default_factory=MultilingualConfig)
    rag: RAGConfig = field(default_factory=RAGConfig)
    evaluation: EvaluationConfig = field(default_factory=EvaluationConfig)
    vector: VectorConfig = field(default_factory=VectorConfig)
    multimodal: MultimodalConfig = field(default_factory=MultimodalConfig)
    benchmark: BenchmarkConfig = field(default_factory=BenchmarkConfig)
    active_learning: ActiveLearningConfig = field(default_factory=ActiveLearningConfig)
    frameworks: FrameworkConfig = field(default_factory=FrameworkConfig)
    web: WebConfig = field(default_factory=WebConfig)
    logging: LoggingConfig = field(default_factory=LoggingConfig)


def _resolve_env(value: Any) -> Any:
    """解析环境变量占位符（A95/A122，L185 把语义钉成契约）

    只对模型条目的三凭证键（api_key / secret_key / base_url，见 MODEL_CREDENTIAL_KEYS）
    应用。语义：

    - ``${VAR}`` 且 VAR 已设置 ⇒ 取该值；
    - ``${VAR}`` 且 VAR **未设置** ⇒ 静默回落 ``''``（与 None 等价，都是「这条没配凭据」
      的合法状态，由后端构造入口 ModelNotConfiguredError 在建后端时判）。**这是刻意的**：
      加载期「环境变量未设置」的条数随本机 shell 而变，接进加载声会让同一份配置在不同
      机器上行数不同（见 docs/projects/augmentor/03-API文档.md）；出声归 validate-config 的 warning 通道（A76/A84），
      不在加载面判负。
    - 非 ``${...}`` 完整形状（如裸 ``${VAR``、``VAR}``、或根本不是串）⇒ 原样返回，不当占位符。

    Args:
        value: 配置值，可能是 ${ENV_VAR} 格式的环境变量占位符

    Returns:
        解析后的值
    """
    if isinstance(value, str) and value.startswith('${') and value.endswith('}'):
        env_var = value[2:-1]
        return os.environ.get(env_var, '')
    return value


# 模型条目的键集，**从 dataclass 推导**（A114 / L75）。写死的清单正是本条缺陷的
# 形状：改前 `load_config` 手抄了九个回落值，实测其中四个与 `ModelConfig` 的字段
# 默认不一致（`Temp/l75q/before.json` 的 `a114_drift` 档）。同一套推导的先例是
# `config_validator._warn_unread_model_keys`（L78 起它直接引本常量，不再自己调
# `fields()`，所以「加载侧认为有人读」与「反馈侧认为有人读」不可能再分开漂）。
#
# `if f.init` 是 A126 / L78：`save_config` 用 `dataclasses.asdict()` 序列化，而 asdict
# **不看 `init`** ⇒ 一旦 `ModelConfig` 出现非 init 字段，它会被写进 YAML，下一趟加载
# 把它喂回构造器就当场 `TypeError`（沙箱注入实测：`Temp/l78q/inject_l78.json` 的 m7b 档
# 造出该形状并撤掉过滤器，真往返 `save_config` → `load_config` 抛
# `ModelConfig.__init__() got an unexpected keyword argument 'l78_probe'`；同一形状的
# m7 档留着本过滤器则 `PROBE_OK`，但 `asdict` 照样把那个键写进文件 ⇒ 走 A76/A84 的
# 「写了没人读」出声面。症状与 L77 在节面上撞到的那条逐字同形：产品自己写出的配置
# 文件把自己打崩）。
# 反过来「条目里出现一个 dataclass 没有的键」仍由 A76 那一路「写了没人读」负责出声，
# 本函数不重复判。过滤放在导入期，所以运行时取键**没有新增任何成本**；今天
# `ModelConfig` 的 9 个字段全是 init（`Temp/l78q/a126_census.json` 的
# `non_init_fields` 实测为空 ⇒ 本轮不是活故障，是结构收口）。
MODEL_ENTRY_KEYS = frozenset(f.name for f in fields(ModelConfig) if f.init)

# 需要解析 `${ENV}` 占位符的三个键。这份清单是 A95 记下的现状（全仓只有模型条目
# 这三处真的解析占位符），本轮只是把它从「三行调用」提成一个具名元组，好让
# `_model_entry` 的循环不再点名。
MODEL_CREDENTIAL_KEYS = ("api_key", "secret_key", "base_url")


def _model_entry(name: str, conf: Dict) -> ModelConfig:
    """把一条模型条目装配成 `ModelConfig`：回落值只有一个权威（A114），消息带条目名（A120）

    三条口径，每条都对应一处实测：

    1. **只传 YAML 里在场的键**，不在场的交给字段默认值 ⇒ 加载侧不再抄第二份默认。
       改前漂移的四个键分两支：`api_key` / `secret_key` / `base_url` 从 `''` 变 `None`
       —— 实测五个后端对两种假值**逐字同判**（`before.json` 的 `credential_shape`
       十例：同一句 `ModelNotConfiguredError`）⇒ 本改对凭证消费方零影响，且 `''`
       从来只是加载侧的私有伪装；`model` 从 `''` 变 `'default'` —— 那一支是真缺陷，
       空串模型名会被原样直发（实测 gemini 的 URL 变成 `.../models/:generateContent`）。
    2. **未知键丢弃**：出声归 `_warn_unread_keys`（A76 / A84），这里不重复判。
    3. **`type` 的存在性判在这里、合法性仍归 `__post_init__`**：`type` 是唯一没有
       默认值的字段，而 `__post_init__` 看不见「键不在场」（它手里只有已绑定的值）——
       这正是 A119 在静态面上的同一个结构洞，两侧各补自己那一层，措辞与静态面的
       `_check_required_fields` 两条判决对齐。

    Args:
        name: 条目名（用户起了什么就是什么），只用于报错文案
        conf: 该条目的原始映射（已由 `_as_mapping` 护过形状）

    Returns:
        构造完成的 `ModelConfig`

    Raises:
        DataValidationError: 条目没写 `type`、`type` 是 null，或某个在场值越界
            （消息里带真实条目名）
    """
    kwargs = {}
    for key, value in conf.items():
        if key not in MODEL_ENTRY_KEYS:
            continue
        if key in MODEL_CREDENTIAL_KEYS:
            value = _resolve_env(value)
        kwargs[key] = value

    where = f"models.{name}"
    if "type" not in kwargs:
        raise DataValidationError(
            f"{where}.type 缺少必填字段（支持的类型: {', '.join(MODEL_TYPES)}）"
        )
    if kwargs["type"] is None:
        raise DataValidationError(
            f"{where}.type 不能是 null（配置里写了这个键却没有给值）"
        )

    try:
        return ModelConfig(**kwargs)
    except DataValidationError as exc:
        # 判据不动，只换文案：把 dataclass 那一层的占位符换成真实条目名。
        # `from None` 而不是 `from exc`：两条消息除条目名外逐字相同，链两层等于让
        # 用户在栈里读两遍同一句话，反而更难定位。
        raise DataValidationError(
            str(exc).replace(MODEL_ENTRY_PLACEHOLDER, where)
        ) from None


def _load_section(raw_config: Dict, key: str, config_class: type) -> Any:
    """加载配置节：**缺哪个键由那个字段的默认值答**（A123）

    改前这里有第四个参数 `defaults`：`load_config` 里那张 20 行映射表把每一节的
    默认值又抄了一遍（68 个键），于是同一个回落值有两个权威 —— 与 L75 刚收掉的
    `conf.get(key, 默认)` 九行是**同族第二格**（A114）。本函数按 `_model_entry`
    已经定下的口径改：只把 YAML 里**在场、且那个字段可传入**（`init`）的键交给构造器，
    其余一律不传。

    为什么这一步现在是安全的（`Temp/l77q/a123_census.json`，**Python 字典面**；
    这份取证在改前跑过一遍（提交态 edb26ddbe），改后又跑一遍 —— 改前那一侧不再是
    内存里的真身，而是从 `git show HEAD` 逐字复刻的旧函数，复刻与 HEAD 源码由 AST
    同式判据守着，不一致脚本当场自杀）：

    - **键集双向差 = 0**：表里的 68 个键与 20 节 dataclass 的 init 字段**恰好相等**
      （`only_in_table` 与 `only_in_fields` 两侧都空，`AppConfig` 的 20 个节字段
      也全部被表覆盖）⇒ 没有「表里有而字段没有」的假键，也没有「字段有而表漏了」
      的静默回落。
    - **值 / 类型漂移 = 0**：68 个共有键逐键比 `==` 与 `type()`，两档都无差异；
      另有 15 个键的表默认是 list/dict 字面量、字段侧用 `default_factory` —— 值相等
      （所以不算漂移），但改后由工厂答 ⇒ 少一份「每次调用新建字面量」的隐式约定
      （`test_config.py:510` 钉过的那一维：把字面量提到模块级就会变成跨实例共享对象，
      删掉表之后这个风险面直接不存在）。
    - **行为等价 120/120**：20 节 × 六档输入（整节不在 / 节写成 `null` / 空映射 /
      一个键在场 / 一个键在场且给 `null` / 带一个不认识的键），改前的复刻函数与本函数
      各跑一遍 ⇒ 落值全等；「键在场且给 `null`」那一档里有 5 节走到运行时判据，两侧
      抛出**逐字相同**的 `DataValidationError: <节>.<键> 不能是 null（配置里写了这个
      键却没有给值）`（比较的是「异常类型 + 消息」拼成的字符串，不是只比类型）。

    Args:
        raw_config: 原始配置字典
        key: 配置节名称
        config_class: 该节对应的 dataclass 类型（默认值的唯一权威）

    Returns:
        配置实例

    Raises:
        ConfigError: 该节写成了标量 / 列表等「键: 值」以外的形状
    """
    if key not in raw_config:
        return config_class()

    conf = raw_config[key]
    # 只写一个节名、下面什么都没有（`logging:`）时 YAML 给的是 `None`，与 A94 里
    # 0 字节文件同形；`logging: app.log` 这种「把节当值写」给的是标量。两种过去都
    # 在 `conf.get` 上抛 `AttributeError: 'NoneType' object has no attribute 'get'`
    # / `'str' object has no attribute 'get'`（实测 Temp `l57/probe1.txt` P4/P5：
    # **每一节**都同形，不止 logging），用户拿到的是无法行动的栈。语义与 A94 一致：
    # 写了节名而什么都没写 = 该节全默认；写成标量则是摆错了形状，明说。
    if conf is None:
        return config_class()
    _require_mapping(conf, key)

    # 取键用 `__dataclass_fields__` 而不是 `fields(cls)` 再套一层 frozenset：这不是
    # 风格偏好，是同进程 A/B 量出来的差额（`Temp/l77q/perf_ab_l77.py` → `perf_ab.json`
    # 的 `runs` 键存着**连续两跑的逐字读数**；20 节 × 三档输入 × 7 轮交替 × 400 次，
    # 三侧产物逐字相同才计入，否则脚本自杀）—— 「空映射」那一档表版 18.81 / 18.39 µs、
    # `fields`+frozenset 版 29.05 / 28.29 µs（**比改前慢 +54.45 % / +53.84 %**，因为每次
    # 调用都新建一个集合）、本写法 12.69 / 12.22 µs（比改前 **−32.53 % / −33.56 %**，
    # 两跑的 20/20 节都是「每轮更快」）。只在「节不在场」那一档两种新写法打平
    # （7.83 对 7.86、8.01 对 8.00 µs，两者都比表版快三成），因为那一支根本不取键；
    # 「只带一个拼错的键」那一档与本写法同形状（表版 18.97 / 18.58 µs，中间版
    # +56.57 % / +55.86 %，本写法 −29.27 % / −30.25 %）。
    # 本模块的既有口径也一致：热点上的 `_reject_null_fields` 读的就是这个属性，而只在
    # 导入期跑一次的 `MODEL_ENTRY_KEYS` 用 `fields()`。（这两处只写名字不写行号：本轮
    # 在本常量上方加了八行注释，行号锚点当场就漂了 —— 实测过的 A127 形状。）
    #
    # `and names[k].init` 不是防御性冗余，是**「保存 → 重新加载」这一趟的行为面**：
    # `save_config` 用 `dataclasses.asdict()`（见它内部的 `_to_dict`），而 asdict
    # **不看 `init`**，
    # 于是任何一节的 `init=False` 字段都会写进 YAML；加载侧若把它喂回构造器，实测
    # （`Temp/l77q/inject_l77.json` 的 m7 档，改前实现）当场
    # `TypeError: AugmentationConfig.__init__() got an unexpected keyword argument
    # 'l77_probe'` —— 即「产品自己写出的配置文件把自己打崩」。HEAD 那张表只含 init
    # 键，所以旧实现是把该键无声丢掉（另一笔账，见 `test_no_section_has_a_non_init_field`
    # 的棘轮理由）。判据一侧同步：`consumed_section_keys()` 也只认 init 字段，
    # 否则那个键会既没人读、又不在「写了没人读」名单里。
    names = config_class.__dataclass_fields__
    # 未知键在这里丢弃但**不出声**：出声归 `_warn_unread_keys`（A76 / A84），
    # 与 `_model_entry` 的第 2 条口径同式。
    return config_class(**{k: v for k, v in conf.items()
                           if k in names and names[k].init})


def _log_unread_keys(raw_config: Dict) -> None:
    """把「写了没人读」的键在**加载**这一步就说出来（A84）

    诊断面（`validate_config`）早就报这条，产品面却一声不吭：拼错一个键名的
    人拿到的是「配置生效了、值却没变」，只能靠读源码找回拼写。走
    `logging.warning` 而不是 stdout —— 不碰任何命令的输出契约；不进退出码 ——
    与 L53 定下的「WARNING 不判负」同一口径。出厂 `config.yaml` 零命中，
    所以正常一次运行不多一行输出，拼错才出声。

    Args:
        raw_config: 已从 YAML 读出的原始配置字典
    """
    # 反向 import：`config_validator` 顶部要用本模块的区间常量，只有函数内取才不成环。
    from .config_validator import unread_key_messages

    for message in unread_key_messages(raw_config):
        logger.warning("%s", message)


def load_config(config_path: Optional[str] = None) -> AppConfig:
    """加载配置文件
    
    Args:
        config_path: 配置文件路径，为 None 时使用默认配置
    
    Returns:
        AppConfig 实例
    """
    config = AppConfig()
    
    if config_path and os.path.exists(config_path):
        with open(config_path, 'r', encoding='utf-8') as f:
            # 空文件或只含注释时 YAML 返回 `None`，而下面所有 `'x' in raw_config`
            # 都会抛 `TypeError: argument of type 'NoneType' is not iterable`
            # ——实测 CLI 拿到的是这行无法行动的栈信息（A94）。一份「什么都没写」的
            # 配置语义上就是全默认，和本函数不传路径同解；`or {}` 的先例在本模块
            # `save_config` 里已经有了。
            raw_config = yaml.safe_load(f) or {}
            # 顶层写成列表/标量/字符串时，下面第一句 `'models' in raw_config`（对
            # int 抛 TypeError）或 `raw_config.get`（对 list/str 抛 AttributeError）
            # 裸崩 —— 同一形状在节内早由 `_require_mapping` 判成可行动的
            # ConfigError（A77），顶层那份是这族守卫漏下的一格。
            _require_mapping(raw_config, "配置")
        
        # 加载模型配置
        # `models` 走这条特判路径、绕开了 `_load_section` 的形状守卫（A101 当年只
        # 护住走 `_load_section` 的那 20 节）。于是 `models:` 写成标量、或某个模型条目写成标量 /
        # 空 / 列表时，过去会当场崩在 `model_conf.get` 的 `AttributeError`，而校验
        # 面却报 `is_valid=False` —— 同族缺陷两侧不同判（A85，A101 的漏网）。这里补
        # 回与 `_load_section` 逐字同口径的判据：写成非映射抛可行动的 ConfigError；
        # 只写名字没给内容（None）先折成空条目 —— 而空条目（`models.qwen:` 光一个名字）
        # 自 A119 起在 `_model_entry` 的**存在性**判据上当场拒。改前它是折成空 dict、
        # 再靠 `conf.get('type', '')` 回落成 `''`、最后被 `type` 的封闭清单拒掉：
        # 两版都拒，但消息从「不支持: ''」变成「缺少必填字段」，指得更准 ——
        # 一条没有 `type` 的条目永远建不出后端，留着只会让 `pipeline` 把它读成
        # 「后端不可用」（来龙去脉见 `tests/unit/test_model_section_shape_l63.py`）。
        def _as_mapping(value, where):
            if value is None:
                return {}
            _require_mapping(value, where)
            return value

        if 'models' in raw_config:
            models_raw = _as_mapping(raw_config['models'], 'models')
            # 同一族的第三格（A123）：改前这里写的是 `models_raw.get('default', 'ernie')`，
            # 把 `AppConfig.default_model` 的默认值又抄了一遍。实测两侧同值
            # （`AppConfig().default_model` 与字面量 `'ernie'` 逐字相同，
            # `Temp/l77q/default_model.json`）⇒ 改成「键在场才覆盖」与改前等价，
            # 但回落值从此只有字段默认一个权威。
            if 'default' in models_raw:
                config.default_model = models_raw['default']
            for name, model_conf in models_raw.items():
                if name == 'default':
                    continue
                conf = _as_mapping(model_conf, f"models.{name}")
                # 回落值不再抄在这里（A114）：`_model_entry` 只把 YAML 里在场的键
                # 交给 `ModelConfig`，缺哪个键就由该字段的默认值答哪个 —— 改前这
                # 九行手抄默认里有四行与 dataclass 不一致。`${ENV}` 占位符也在那里
                # 解析（只那三条凭证键，A95 记的现状）。
                config.models[name] = _model_entry(name, conf)
        
        # 节 → 类的清单。这里**只列名字与类型，不再抄默认值**（A123）：回落值由每节
        # dataclass 的字段默认唯一决定，与 `_model_entry` 同式（A114 定的口径）。
        # 「有哪些节」仍需要这份显式清单，因为 `models` / `default_model` 走上面那条
        # 特判路径、不吃 `_load_section`；清单与 `AppConfig` 的字段是否两集相等由
        # `tests/unit/test_config.py::TestSectionRegistryMatchesAppConfigFields` 对账。
        config_sections = [
            ('augmentation', AugmentationConfig),
            ('quality', QualityConfig),
            ('dedup', DedupConfig),
            ('export', ExportConfig),
            ('context', ContextConfig),
            ('versioning', VersioningConfig),
            ('sampler', SamplerConfig),
            ('expander', ExpanderConfig),
            ('tracker', TrackerConfig),
            ('visualization', VisualizationConfig),
            ('multilingual', MultilingualConfig),
            ('rag', RAGConfig),
            ('evaluation', EvaluationConfig),
            ('vector', VectorConfig),
            ('multimodal', MultimodalConfig),
            ('benchmark', BenchmarkConfig),
            ('active_learning', ActiveLearningConfig),
            ('frameworks', FrameworkConfig),
            ('web', WebConfig),
            ('logging', LoggingConfig),
        ]
        
        for key, config_class in config_sections:
            setattr(config, key, _load_section(raw_config, key, config_class))
        
        # 装配日志排在「写了没人读」出声**之前**：`logging.level: ERROR` 从此真的
        # 能静音那条 WARNING 通道（A97 与 A84 必须同屏读 —— 有反馈通道还得有旋钮）。
        # 刻意只对「文件里真的出现的 `logging` 节」动手，且只对它写出的键动手，
        # 理由见 `logging_setup` 模块 docstring；SDK 直构 `AppConfig()` 到这里一步
        # 都不发生，所以不传路径 / 不写节 = 两个面一字不变。
        raw_logging = raw_config.get('logging')
        if isinstance(raw_logging, dict):
            apply_logging_config(config.logging, written=set(raw_logging))
        
        _log_unread_keys(raw_config)
    
    return config


def get_model_config(config: AppConfig, model_name: Optional[str] = None) -> ModelConfig:
    """获取模型配置
    
    Args:
        config: 应用配置
        model_name: 模型名称，为 None 时使用默认模型
    
    Returns:
        ModelConfig 实例
    """
    name = model_name or config.default_model
    if name not in config.models:
        raise ConfigError(_missing_model_message(name, config.models.keys()))
    return config.models[name]


def save_config(config: AppConfig, config_path: str = "config.yaml") -> None:
    """将配置保存回 YAML 文件（仅持久化非敏感运行时字段；密钥保留占位符）

    有两件事必须保证，否则「保存 → 重新加载」会静默丢配置：

    1. **默认模型要写成 `models.default`**。`load_config` 只从这个键读默认模型
       （`config.default_model = raw_config['models'].get('default', 'ernie')`），
       写成顶层 `default_model` 下次加载时会被忽略并回落到 `ernie`。
    2. **文件里已经存在、而 `AppConfig` 不建模的顶层段落必须原样保留**。
       `ConfigValidator` 会把它们当作配置的一部分，直接整体覆盖等于删掉用户
       手写的段落。

    Args:
        config: 应用配置
        config_path: 配置文件路径
    """
    import dataclasses
    from .atomic_write import atomic_write_text

    def _to_dict(obj):
        if dataclasses.is_dataclass(obj):
            return {k: _to_dict(v) for k, v in dataclasses.asdict(obj).items()}
        return obj

    data = _to_dict(config)

    # `logging` 节由用户手写，工具不代笔（A97）。装配的生效条件是「文件里真的写了
    # 这节」，而 `save_config` 一旦把三档默认值 dump 出去，下次加载就从「没写」变成
    # 「写了」—— 一条用户没要求的隐藏激活路径：API 侧会把 `basicConfig` 的
    # `%(name)s` 格式覆盖掉。下面保留既有段落的循环会原样带回文件里真有的这节，
    # 所以这个 pop 只挡「无中生有」，不丢用户手写的配置。`POST /api/config` 也不能
    # 改这节（它只认 augmentation/quality/dedup/export/vector/rag/multimodal 七节），
    # 于是这里没有任何会丢的写入路径。
    data.pop("logging", None)

    # 默认模型并入 models.default：这是 load_config 唯一认的键
    models = data.get("models") or {}
    models["default"] = data.pop("default_model", config.default_model)
    data["models"] = models

    # 保留既有文件中 AppConfig 不建模的顶层键
    existing = {}
    if os.path.exists(config_path):
        try:
            with open(config_path, "r", encoding="utf-8") as f:
                existing = yaml.safe_load(f) or {}
        except (OSError, yaml.YAMLError):
            existing = {}
        if not isinstance(existing, dict):
            existing = {}
        for key, value in existing.items():
            if key not in data:
                data[key] = value

    # 密钥不落盘：沿用文件里原有的 `${ENV_VAR}` 占位符。
    # 早前直接 pop 掉整个键，等于把 `api_key: ${BAIDU_API_KEY}` 这行删了——
    # 重新加载时该模型拿不到密钥，增强能力静默失效。而如果文件里写的是明文
    # 密钥，则一律丢弃（只保留环境变量引用，避免把明文写回磁盘）。
    # 键名单取 `MODEL_CREDENTIAL_KEYS`（加载侧解析占位符的就是那三条）：改前
    # `base_url: ${X}` 不在回写名单里，于是占位符被解析后的**真实值**顶替落盘
    # （实测 `base_url: ${FAKE_BASE_URL}` 存盘变成 `base_url: https://internal.example/v1`）。
    # `base_url` 不参与「明文即丢」：它不是凭证，pop 掉只会把一个可用 URL 变成 None。
    existing_models = existing.get("models") if isinstance(existing.get("models"), dict) else {}
    for name, model_conf in data.get("models", {}).items():
        if name == "default" or not isinstance(model_conf, dict):
            continue
        previous = existing_models.get(name) if isinstance(existing_models.get(name), dict) else {}
        for secret in MODEL_CREDENTIAL_KEYS:
            placeholder = previous.get(secret, "")
            if isinstance(placeholder, str) and placeholder.startswith("${") and placeholder.endswith("}"):
                model_conf[secret] = placeholder
            elif secret != "base_url":
                model_conf.pop(secret, None)

    # 原子替换（L269）：旧写法是 `open(path, 'w')` 整份截断直写，写窗口里盘上那份
    # `config.yaml` 是半份，而读侧把坏内容读成**一个错误答案** —— `api/deps.py` 加载时对
    # `OSError / YAMLError` 的那一档直接回落成「文件里什么都没有」，于是下次装配拿到的是
    # 出厂默认而不是用户配置。按 `atomic_write` 的判据口径（只看读侧拿到截断内容时的行为，
    # 「变成错误答案」那档必收，见该模块 docstring 与账本 A182），这一边必收。
    # A182 的逐面收之所以漏掉它，是因为那把普查尺数的是「`open(...,'w')` 紧跟 `json.dump`」，
    # 而配置写的是 YAML —— 同一条边在 `json` 面之外，本轮把它接进同一把工具。
    # 行尾形状逐字节照旧：旧写法走 text 模式，每个 `\n` 由平台翻成行尾（Windows 是 `\r\n`），
    # 而 `atomic_write_text` 用 `newline=""` 不翻译，所以这里显式按 `os.linesep` 展开。
    text = _dump_roundtrip_document(data, config_path)
    if text is None:
        text = yaml.safe_dump(data, allow_unicode=True, sort_keys=False)
    atomic_write_text(Path(config_path), text.replace("\n", os.linesep))


def _dump_roundtrip_document(data: Dict[str, Any], config_path: str) -> Optional[str]:
    """round-trip 序列化配置：保留原文件里的注释与排版（A152②）

    为什么需要它：整份 `safe_dump` 只认 data 里的键值，原文件的注释、空行排版
    一律丢失，而本仓把判据写在配置注释里（默认值的定标理由、迁移写法），
    「保存一次 = 删掉说明书」是不可接受的静默丢失。

    做法：用 ruamel.yaml 的 round-trip 模式重新加载原文件，把 data 就地合并进去
    （只更新值、不重建文档），再序列化回文本。任何一步不成立都返回 None，由调用方
    回落改前的 safe_dump：

    - ruamel.yaml 没装（ImportError）—— 记一条 warning，不阻断保存；
    - 原文件不存在、读不动（OSError / UnicodeDecodeError / YAMLError）；
    - 原文件不是一个映射（标量或列表）—— 没有可更新的键位。

    读两次文件是刻意的：safe_load 那份喂合并语义（既有顶层键、占位符），
    round-trip 那份喂注释，两侧同源同内容，代价只是一次很少发生的配置写。

    Args:
        data: 即将落盘的配置字典（已含 models.default 与占位符处理的结果）
        config_path: 现有配置文件路径

    Returns:
        保留注释的 YAML 文本；无法 round-trip 时为 None
    """
    try:
        import io
        from ruamel.yaml import YAML
        from ruamel.yaml.error import YAMLError as _RuamelYAMLError
    except ImportError:
        logger.warning("ruamel.yaml 不可用，本次配置保存将丢失注释（A152②）")
        return None
    try:
        with open(config_path, "r", encoding="utf-8") as f:
            doc = YAML().load(f)
    except (OSError, UnicodeDecodeError, _RuamelYAMLError):
        return None
    if not isinstance(doc, dict):
        return None
    _merge_roundtrip_document(doc, data)
    stream = io.StringIO()
    serializer = YAML()
    serializer.allow_unicode = True
    # 缩进与改前 pyyaml 的写盘形状对齐（映射 2、序列 2、短横线不额外缩进），
    # 让「新写进去的键」与旧 writer 的排版一致；原文件里已有的节不受影响。
    serializer.indent(mapping=2, sequence=2, offset=0)
    serializer.dump(doc, stream)
    return stream.getvalue()


def _merge_roundtrip_document(doc: Dict[str, Any], data: Dict[str, Any]) -> None:
    """把 data 就地并进 round-trip 文档：只改值，注释与排版不动

    三条规则：

    1. **键值已经相等的整格跳过**。AppConfig 不建模的顶层段在调用方已并进 data，
       跳过它们才能保住那些段里的注释（被普通 dict 顶掉等于注释白保留）。
       模型条目里没改动的字段同理原样留驻。
    2. **两边都是映射才递归**，其余（标量、列表）整格顶替 —— 与改前
       「整节重写」对可建模节的语义一致。
    3. **doc 里有、data 里没有的键要删掉**。写侧是「丢密」的权威：明文密钥在
       调用方已被 pop 出 data（只保留 ENV_VAR 占位符），整份 safe_dump 时代
       这些键自然不落盘；round-trip 若只合并不删除，明文密钥就会从原文件里
       存活下来 —— 那是比丢注释更坏的一格。未建模顶层段走规则 1 整格跳过，
       进不到这一条。

    Args:
        doc: round-trip 加载出来的文档（就地修改）
        data: 要写入的配置字典
    """
    for key, value in data.items():
        if key in doc and doc[key] == value:
            continue
        if isinstance(value, dict) and isinstance(doc.get(key), dict):
            _merge_roundtrip_document(doc[key], value)
        else:
            doc[key] = value
    for key in [k for k in doc if k not in data]:
        del doc[key]


def apply_section_update(section: Any, updates: Dict[str, Any]) -> list:
    """把一批子键写进某个配置节，并让该节**自己的**运行时判据立刻复查（L73 / A117）。

    为什么必须有这个函数：L45–L72 七轮接上的判据一律住在各 dataclass 的
    `__post_init__` 里，而 `setattr` **不会再次触发它** —— 于是「先构造、后改字段」
    的写法整片绕过判据。全仓这样的写入点只有一处（`api/routes/config.py` 的
    `POST /api/config`，`load_config` 那一处走 `_load_section` 构造、判据照跑），
    它的链条实测三段都在（账本 L72 那条有完整复现口径）：
    `max_retry_wait` 默认 300.0 → `setattr(..., 9999)` 接受 → `save_config` 把
    `augmentation.max_retry_wait: 9999` 原样写进 YAML → 下次 `load_config` 抛
    `DataValidationError`。症状是这一族里最难诊断的一种：**当次请求返回成功、
    进程跑得好好的，服务重启后起不来**，而且那时已经没有一份「能改回来」的配置了。

    四个设计选择：

    1. **复查而不是另立判据**：跑的是该节 `__post_init__` 里那批 `require_*`，
       界仍然只住 `config.py` 一处（A77）。这里不新增第二条口径，也不抄第二份区间。
    2. **判据跑在整批写完之后**，不是每写一条跑一次（L82 的同批实测改的）。见下面
       循环体里那段注释：对单键界两种排法等价，对**跨键界**只有这一种是对的。
    3. **没有 `__post_init__` 的节照旧写入**：`export` / `vector` / `rag` /
       `multimodal` 四节的判据本轮（L82 / A118 余四节）才接上，此前那四个名字
       在名单里只是「不假装判了」的说明。全 20 节的现量由
       `tests/integration/test_config_write_path_l73.py` 的精确集合棘轮钉住，
       一节接上一节就会红一次，所以这里不靠记忆维护。（`quality` 与 `dedup`
       两节是 L76 接上的；`POST /api/config` 可写的七节现已全部有判据。）
    4. **要么全落、要么全不落**：批次里任何一条被判负 ⇒ 已写的键逐个回滚到旧值再抛。
       不做回滚就会留下「内存里前几条已生效、磁盘一条都没写」的分叉，而端点的
       契约是 `success` 才代表保存过 —— 分叉正是本轮要修的那一类缺陷。

    Args:
        section: 配置节对象（`AugmentationConfig` / `QualityConfig` 这类 dataclass）
        updates: 要写入的子键映射

    Returns:
        被丢弃的未知键清单（`hasattr` 判不出来的那些），顺序与 `updates` 一致；
        出声与「是否想写 X」的建议仍归调用方，这里是纯判据 + 纯写入

    Raises:
        DataValidationError: 某个新值越界（来自该节的 `require_*`）；抛出时本节
            已回滚到调用前的状态
    """
    post_init = getattr(type(section), "__post_init__", None)
    applied = []
    ignored = []
    try:
        for key, value in updates.items():
            if not hasattr(section, key):
                ignored.append(key)
                continue
            applied.append((key, getattr(section, key)))
            setattr(section, key, value)
        # 整批写完再判一次。从前是循环体内每写一条判一次，对单键界两种排法等价，
        # 对**跨键界**却不等价：`rag` 那一对（`chunk_overlap < chunk_size`）看的是
        # 「这一批落完之后」的那一对值。实测（L82，本轮写测试时当场撞到）—— 从出厂
        # (512, 64) 一次请求改到 (1, 0)：两端都合法，中间态 (1, 64) 非法 ⇒ 端点回
        # 400，用户拿到的是「一份合法配置写不进去」，而错误文案指向的还是那对值。
        # 判负时整批回滚（设计选择 4），所以这里合并成一次判断不放宽任何东西。
        if post_init is not None:
            post_init(section)
    except Exception:
        for key, old in reversed(applied):
            setattr(section, key, old)
        raise
    return ignored


def _require_mapping(value: Any, where: str) -> None:
    """「必须是映射」判据的唯一产地（A77；L158 提升自两份逐字相同的 raise）。

    `_load_section`（20 节加载面）与 `load_config` 的 `_as_mapping`（models
    条目）原先各持一份同文案的 raise；校验面对 `models.<名字>` 条目写成
    标量 / 列表 / 数的档**完全静默**（运行时抛 ConfigError、校验工具报
    is_valid=True —— A85 族第三侧漏网，L158 实测）。三处共引本函数，文案
    改一处三侧同步。
    """
    if not isinstance(value, dict):
        raise ConfigError(
            f"{where} 必须是「键: 值」的映射，当前是 {value!r}"
            f"（{type(value).__name__}）"
        )


def _missing_model_message(name: str, available) -> str:
    """「模型未配置」文案的唯一产地（A77；L159 提升自 get_model_config）。

    悬空 `models.default` 在消费点（get_model_config，pipeline 构造必经）
    是可行动的 ConfigError，但校验面对这一档零反馈（A85 族第四侧：校验
    工具说好、运行才炸）。校验面同源投影本函数，文案改一处两侧同步。
    """
    return f"模型 '{name}' 未配置。可用模型: {list(available)}"
