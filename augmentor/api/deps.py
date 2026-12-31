# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""API 共享依赖

集中管理管道单例、文件读写、路径校验与异步执行辅助。
"""

from collections import OrderedDict

import asyncio
import errno
import json
import logging
import os
import secrets
import threading
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Tuple

from fastapi import Header, HTTPException

from augmentor import AugmentorPipeline, DataValidationError, DatasetTextError, load_config
from augmentor.atomic_write import atomic_write_json, path_lock
from augmentor.config import WebConfig

logger = logging.getLogger(__name__)

# 全局管道实例
_pipeline: Optional[AugmentorPipeline] = None

# 写操作鉴权使用的环境变量名
API_KEY_ENV = "AUGMENTOR_API_KEY"


def api_key_required() -> bool:
    """是否启用了写操作鉴权

    Returns:
        设置了 AUGMENTOR_API_KEY 时为 True
    """
    return bool(os.environ.get(API_KEY_ENV, "").strip())


def verify_api_key(x_api_key: Optional[str] = Header(None, alias="X-API-Key")) -> None:
    """校验写操作的 API Key

    未设置 ``AUGMENTOR_API_KEY`` 时不做校验——保持零配置即可用的既有行为，
    由启动日志给出告警；一旦设置，所有写操作必须携带匹配的 ``X-API-Key``。

    Args:
        x_api_key: 请求头 X-API-Key

    Raises:
        HTTPException: 401 未提供或密钥不匹配；比较走 UTF-8 字节档，因为 str 档只认纯 ASCII
    """
    expected = os.environ.get(API_KEY_ENV, "").strip()
    if not expected:
        return

    if not api_key_matches(x_api_key):
        raise HTTPException(status_code=401, detail="缺少或无效的 X-API-Key")


def config_file_path() -> Path:
    """服务自身的配置文件路径 —— **不是**数据集，因此不过数据白名单

    优先级：环境变量 ``AUGMENTOR_CONFIG_PATH`` > 工作目录下的 ``config.yaml``。
    数据白名单管的是「客户端传进来的路径能读到哪些数据文件」；配置文件由服务端
    自己读写，把它塞进数据闸会导致「不传参的默认调用被自己的闸拦下」（F-11：
    ``POST /api/system/validate-config`` 的默认值就是这样 403 的）。
    客户端**显式**指定的配置路径仍然要走白名单校验，见该端点的实现。

    结果按 ``(环境变量值, 工作目录)`` 缓存：``Path.resolve()`` 在 Windows 上要
    查一次 ``\\\\?\\`` 句柄与大小写规范化，实测 **0.94 ms/次**，而它是白名单
    缓存命中路径上唯一的开销（``allowed_data_roots()`` 200 次 218 ms，其中
    200 次 resolve 就占 187 ms）。``os.getcwd()`` 只要 0.004 ms，所以缓存键
    用它是免费的，且换目录后必然重新解析——相对路径的语义不会被冻住。

    Returns:
        已 resolve 的绝对路径（可能尚不存在，`load_config` 对此返回出厂默认）
    """
    raw = os.environ.get("AUGMENTOR_CONFIG_PATH")
    key = (raw.strip() if raw and raw.strip() else None, os.getcwd())
    cached = _config_path_cache.get(key)
    if cached is not None:
        return cached

    path = Path(key[0]) if key[0] else Path(key[1]) / "config.yaml"
    resolved = path.resolve()
    # 只留最新一份：缓存的是「当前进程在用哪份配置」，留多份会让换过目录的
    # 旧键一直占着，而命中率与体积完全无关紧要
    _config_path_cache.clear()
    _config_path_cache[key] = resolved
    return resolved


#: 惰性装配的单例锁（A392 / L289）：改前 `if _pipeline is None: ... = AugmentorPipeline(...)`
#: 是 check-then-act，两支并发首用各建一只管道、各持一份 `AppConfig` ⇒ 进程里同时站着好几个
#: 「当前生效配置」。实测（20 支并发 `POST /api/config`，每支一把自己的事件循环）：路由实际
#: 拿到 **16 只不同的 pipeline 对象**，20 支请求全回 200，而盘上只剩最后一次写入那份快照。
_PIPELINE_LOCK = threading.Lock()


def get_pipeline() -> AugmentorPipeline:
    """获取管道实例（惰性初始化，双检锁）

    锁只罩「建」那一次而不是每次取：`_pipeline` 的读取本身是一次原子装载，装好之后取用无需
    互斥；必须只发生一次的是装配（`load_config` + `AugmentorPipeline`）。

    Returns:
        AugmentorPipeline 实例（本进程唯一）
    """
    global _pipeline
    if _pipeline is None:
        with _PIPELINE_LOCK:
            if _pipeline is None:
                _pipeline = AugmentorPipeline(load_config(str(config_file_path()))); _pipeline.stage_gates = stage_gates(_pipeline.config)  # L343/A271 启动快照；L345 关闸以实时 config 为准
    return _pipeline


def reset_pipeline():
    """重置管道实例（主要供测试使用）

    与 `get_pipeline` 共用同一把装配锁：裸写 `_pipeline = None` 会撞上「另一支正持锁装配、
    出来时把 None 覆盖回一只旧管道」那一格 ⇒ 复位动作凭空丢失。
    """
    global _pipeline
    with _PIPELINE_LOCK:
        _pipeline = None


_config_path_cache: Dict[Tuple[Optional[str], str], Path] = {}
_config_roots_cache: Dict[Tuple[str, Optional[int]], List[Path]] = {}
_config_upload_limit_cache: Dict[Tuple[str, Optional[int]], int] = {}
_env_roots_cache: Dict[Tuple[str, str], List[Path]] = {}


def invalidate_config_caches() -> None:
    """丢弃**内容类**配置缓存，让下一次读取必然重新解析磁盘上的那份配置

    为什么 mtime 进键还不够：`_config_roots_cache` 与 `_config_upload_limit_cache`
    的键是 `(路径, st_mtime_ns)`，而这块磁盘的 mtime tick 实测只有 0.5 ms
    （跳距 0.4999 / 0.5029 / 1.0022 ms）⇒ 「改过配置文件立刻生效」这句话在一个
    tick 的窗口里是由操作系统时钟决定，不由代码决定；而**保住 mtime 的写方**
    （`cp -p` / `rsync -t` / 配置管理工具）会让这个窗口不是「不到一毫秒」而是
    **无界**（A158）。缓存的写入方就在本进程（`POST /api/config` 末尾的
    `save_config`），它知道自己重写过这份文件，于是可以让缓存一起作废 —— 这是
    唯一把「本进程刚写过」那一格与操作系统时钟脱钩的做法。

    代价实测（两解释器各 200 轮中位数）：本函数 **0.0001 ms**（两次 `dict.clear()`），
    它换来的那次重解析 7.34–8.13 ms，而缓存命中只要 0.005 ms。**在这条写面上
    这次重解析本来也要付**：`save_config` 单次 12.0–22.5 ms，是本机 tick 的 24–45 倍，
    连续两次 `save_config` 的 mtime 落同一 tick 的概率 0/300 —— 也就是说作废动作
    不额外多付一次解析，只是把「下一次读必然重解析」从交给时钟改成由代码定。
    （上一轮 A156 里那句「连续两次写入落同一 tick 的概率 61–65%」量的是测试里
    连续的 `write_text`，不是这条产品路径，本轮已按实测更正那条口径。）

    只清内容这两张：`_config_path_cache` 与 `_env_roots_cache` 的键是环境变量与
    工作目录，配置文件的**内容**变了不影响它们的解释，清它们是白清 ——
    而 `_config_path_cache` 命中路径上那次 `Path.resolve()` 实测 0.94 ms，
    把它连带作废会让每次写配置都退化成「白名单缓存等于没有」。
    """
    _config_roots_cache.clear()
    _config_upload_limit_cache.clear()


def _env_data_roots(raw: str) -> List[Path]:
    """解析 ``AUGMENTOR_DATA_ROOTS``，按 ``(原值, 工作目录)`` 缓存

    ``Path.resolve()`` 是系统调用，实测两个根目录时白名单解析 **0.29 ms/次**，
    而环境变量在一个进程里基本不变，所以每个请求都重新解析纯属浪费。
    缓存键带上工作目录，是因为白名单允许写相对路径：换目录后同一个原值
    必须重新解析，否则会把上一个目录的解释带过来——那是放宽边界。
    """
    key = (raw, os.getcwd())
    cached = _env_roots_cache.get(key)
    if cached is not None:
        return cached

    candidates = [p.strip() for p in raw.split(os.pathsep) if p.strip()]
    roots = [Path(c).resolve() for c in candidates]
    _env_roots_cache.clear()
    _env_roots_cache[key] = roots
    return roots


def _config_data_roots(config_path: Path) -> List[Path]:
    """从配置文件读 ``web.data_roots``，按 ``(路径, mtime_ns)`` 缓存

    每个带路径参数的请求都要过一次白名单，而未设置
    ``AUGMENTOR_DATA_ROOTS`` 时白名单来自 ``config.yaml`` —— 不缓存就是
    **每个请求重解析一遍 YAML、再重新 resolve 一遍根目录**（实测 7.06 ms/次）。
    缓存值直接存已 resolve 的 ``Path``；mtime 进缓存键，所以改过配置文件最迟在
    下一次 mtime 跳变后就生效（同 tick 内的两次写分不出来，见
    `invalidate_config_caches` 那一段）；本进程写配置时会显式作废这张缓存，
    因为它是 ``web.data_roots`` **安全白名单**，「收紧边界」那一次改写被延迟
    放行才是危险方向。文件不存在（stat 不了）时不缓存，免得把降级路径一起冻住。

    Args:
        config_path: 服务自身的配置文件路径

    Returns:
        配置里声明的已 resolve 根目录列表（可能为空）
    """
    try:
        key: Tuple[str, Optional[int]] = (str(config_path), config_path.stat().st_mtime_ns)
    except OSError:
        key = (str(config_path), None)

    cached = _config_roots_cache.get(key)
    if cached is not None:
        return cached

    roots = [Path(str(p)).resolve() for p in load_config(str(config_path)).web.data_roots]
    if key[1] is not None:
        _config_roots_cache.clear()
        _config_roots_cache[key] = roots
    return roots


def allowed_data_roots() -> List[Path]:
    """解析允许访问的数据目录白名单

    来源优先级（两条来源都带缓存，见 `_env_data_roots` / `_config_data_roots`）：
      1. 环境变量 ``AUGMENTOR_DATA_ROOTS``（``os.pathsep`` 分隔）——便于容器与测试覆盖
      2. ``config.yaml`` 的 ``web.data_roots``
      3. 出厂默认 ``WebConfig.data_roots``（当前为 ``["data"]``）

    Returns:
        已 resolve 的根目录列表（每次新列表，调用方可放心增删）
    """
    raw = os.environ.get("AUGMENTOR_DATA_ROOTS")
    candidates: List[Path] = []
    if raw:
        candidates = _env_data_roots(raw)
    else:
        try:
            candidates = _config_data_roots(config_file_path())
        except Exception:  # 配置损坏不应让所有请求 500
            logger.warning("读取 web.data_roots 失败，回退到出厂默认", exc_info=True)

    if not candidates:
        # 空白名单等于「所有请求都 403」，比放宽更危险，因此两级降级都落到出厂默认：
        # 绝不落到工作目录——那会把出厂默认刚刚收紧掉的范围又悄悄放开。
        candidates = [Path(str(p)).resolve() for p in WebConfig().data_roots]

    return list(candidates)


def _config_upload_limit(config_path: Path) -> int:
    """从配置文件读 ``web.max_upload_bytes``，按 ``(路径, mtime_ns)`` 缓存

    与 ``_config_data_roots`` 同一套读法、同一个降级方向：配置损坏时记 warning 并回
    **出厂默认**（256 MiB），而不是回「无上限」——读不到配置就放开边界，等于把
    判据装在故障路径上。缓存只记成功的那次，降级结果不冻进缓存里。
    """
    try:
        key: Tuple[str, Optional[int]] = (str(config_path), config_path.stat().st_mtime_ns)
    except OSError:
        key = (str(config_path), None)

    cached = _config_upload_limit_cache.get(key)
    if cached is not None:
        return cached

    try:
        limit = load_config(str(config_path)).web.max_upload_bytes
    except Exception:  # 配置损坏不该让上传请求 500
        logger.warning("读取 web.max_upload_bytes 失败，回退到出厂默认", exc_info=True)
        return WebConfig().max_upload_bytes

    if key[1] is not None:
        _config_upload_limit_cache.clear()
        _config_upload_limit_cache[key] = limit
    return limit


def max_upload_bytes() -> int:
    """单次上传允许的最大字节数（``POST /api/data/upload`` 的读体上限）

    来源两级：``config.yaml`` 的 ``web.max_upload_bytes`` → 出厂默认
    ``WebConfig.max_upload_bytes``。这条键没有环境变量覆盖口（与白名单不同）：
    它管的是本机资源，不是「同一镜像要服务多个挂载点」那种部署期差异。

    Returns:
        正整数字节数（``>= config.MAX_UPLOAD_BYTES_MIN``）
    """
    return _config_upload_limit(config_file_path())


def _is_within_roots(path: Path, roots: List[Path]) -> bool:
    """路径是否落在任一根目录内（``_assert_within_roots`` 的无异常那一半）

    Args:
        path: 已 resolve 的绝对路径
        roots: 已 resolve 的根目录列表

    Returns:
        落在任一根目录内为 True
    """
    for root in roots:
        try:
            path.relative_to(root)
            return True
        except ValueError:
            continue
    return False


def _assert_within_roots(path: Path, roots: List[Path]) -> Path:
    """校验路径落在白名单根目录内

    Args:
        path: 已 resolve 的绝对路径
        roots: 已 resolve 的根目录列表（与候选生成共用同一份快照）

    Returns:
        原路径

    Raises:
        HTTPException: 403 路径越界
    """
    if not _is_within_roots(path, roots):
        raise HTTPException(status_code=403, detail="路径超出允许的数据目录范围")
    return path


def _relative_candidates(raw: Path, roots: List[Path]) -> List[Path]:
    """为相对路径生成候选绝对路径，**顺序即优先级**

    白名单根目录在前，进程工作目录在最后兜底。这么排是为收紧出厂默认
    ``["data"]`` 补的必要一环：``/api/data/list`` 返回的 ``name`` 只是文件名，
    前端 8 处都把它原样拼回 ``/api/data/load/{filename}``，而 ``{filename}``
    只匹配单个路径段——若只认 ``data/xxx.json`` 这种写法，整个文件选择器会
    集体 403。候选路径要么在白名单内、要么仍要过 ``_assert_within_roots``，
    因此不放宽可达范围。

    Args:
        raw: 客户端传入的相对路径（已确认不含 ``..``）
        roots: 已 resolve 的白名单根目录

    Returns:
        去重后的候选列表；最后一项恒为工作目录解释
    """
    candidates = []
    for root in roots:
        candidate = (root / raw).resolve()
        if candidate not in candidates:
            candidates.append(candidate)

    fallback = (Path.cwd() / raw).resolve()
    if fallback not in candidates:
        candidates.append(fallback)
    return candidates


def _default_root_subdir(name: str) -> Path:
    """白名单首个根目录下的「服务端自己的产物目录」

    注册表、备份这类目录由服务端创建，不是客户端传进来的路径，因此不参与
    「根目录优先、工作目录兜底」的候选解析——跟着白名单首个根走，才能保证
    **不传参的默认调用也落在自己的闸内**。
    """
    return allowed_data_roots()[0] / name


def default_registry_dir() -> Path:
    """依赖注册表的默认目录：白名单**首个根目录**下的 `.dependency_registry`

    这里刻意跟白名单走而不是跟工作目录走：`web.data_roots` 收紧到 `["data"]` 后，
    历史上写死的 `.dependency_registry`（相对工作目录）落在了闸外面，
    三个依赖端点连自己的默认值都会 403。目录名沿用历史值，因此
    `--registry-path data/.dependency_registry` 可以让 CLI 与 API 共用同一份登记。

    SDK 侧 `DependencyManager` 的默认参数仍是相对工作目录——那层没有白名单概念，
    改它会影响所有直接调用方。

    Returns:
        已 resolve 的绝对目录路径（可能尚不存在，由 `DependencyManager` 创建）
    """
    return _default_root_subdir(".dependency_registry")


def default_backup_dir() -> Path:
    """备份目录的默认值：白名单首个根目录下的 `.backups`

    与 `default_registry_dir` 同构。历史上四条 `/api/system/backups*` 端点把默认值
    写成相对工作目录的 `.backups`，白名单收到 `["data"]` 之后不传参的默认调用一律
    403；显式传旧路径（``backup_dir=.backups``）的行为不变——仍然按候选顺序解析，
    工作目录不在白名单内就是 403。
    """
    return _default_root_subdir(".backups")


def default_visualization_dir() -> Path:
    """可视化产物的默认目录：白名单**首个根目录**下的 `visualizations`

    与 `default_registry_dir` / `default_backup_dir` 同构。历史上
    `GET /api/visualize/{filename}` 走 `AugmentorPipeline.visualize_dataset`
    的默认参数 `"visualizations"`，于是每次 GET 都在**进程当前工作目录**建目录
    并写 PNG（A407）——只读端点留下了写盘痕迹，而且落点随启动目录漂移。
    改成跟白名单首根走之后，产物落在自己的闸内，与数据路径共用同一份边界。
    """
    return _default_root_subdir("visualizations")


def resolve_within_roots(name: str, label: str) -> Path:
    """把客户端传入的路径规范化为白名单内的绝对路径

    相对路径按 ``_relative_candidates`` 的顺序取**第一个存在**的解释，白名单
    根目录优先于工作目录。**一个候选都不存在时**（典型是写入新文件）改前落的是
    **末项 = 工作目录解释**，而出厂默认下工作目录恰恰不在闸内（根是 ``data``，
    进程跑在它的父目录）⇒ 「不替调用方凭空挑写入目录」这条口径在纯写侧变成
    「新文件一个也写不进去」：实测出厂布局下 ``resolve_data_path(
    "augmented_output.json", for_write=True)`` 403，而 UI 的默认输出名就是它
    （A163；读侧同一条字符串因为是「第一个存在」所以一直是对的，于是
    「选得到、写不进」）。现在的兜底：**工作目录解释若在闸内就照旧用它**
    （这一格锁着 L87 的「客户端说的落点要真落在那儿」，不能动），否则用
    **首个根解释**——后者不放宽可达范围（恒在白名单内），而 ``_assert_within_roots``
    照旧过一遍，符号链接逃逸仍然 403。要显式指定落点仍然传 ``data/xxx.json``。

    ``..`` 组件直接拒绝。``Path.resolve()`` 会展开符号链接，因此指向根目录
    之外的软链接同样被拦下。

    Args:
        name: 客户端传入的路径
        label: 出错信息中使用的字段名

    Returns:
        已 resolve 的绝对路径

    Raises:
        HTTPException: 400 参数非法；403 路径越界
    """
    if not isinstance(name, str) or not name.strip() or any(ord(c) < 32 for c in name) or len(name) > 255:
        raise HTTPException(status_code=400, detail=INVALID_PATH_NAME_DETAIL if isinstance(name, str) and name.strip() else f"{label} 不能为空")  # L333/A351

    raw = Path(name.strip())
    if ".." in raw.parts:
        raise HTTPException(status_code=400, detail="路径包含非法组件")

    # 一次解析、两处共用：候选顺序与越界判定必须基于同一份白名单快照
    roots = allowed_data_roots()
    if raw.is_absolute():
        return _assert_within_roots(raw.resolve(), roots)

    candidates = _relative_candidates(raw, roots)
    chosen = next((c for c in candidates if c.exists()), None)
    if chosen is None:
        fallback = candidates[-1]
        chosen = fallback if _is_within_roots(fallback, roots) else candidates[0]
    return _assert_within_roots(chosen, roots)


def resolve_data_path(name: str, *, for_write: bool = False) -> Path:
    """解析并校验数据文件路径

    Args:
        name: 客户端传入的文件路径
        for_write: True 表示用于写入，不要求文件已存在

    Returns:
        已 resolve 的绝对路径

    Raises:
        HTTPException: 400 参数非法；403 路径越界；404 读操作时文件不存在
    """
    candidate = resolve_within_roots(name, "文件路径")

    if not for_write and not candidate.is_file():
        raise HTTPException(status_code=404, detail="文件不存在")

    return candidate


def resolve_data_dir(name: str) -> Path:
    """解析并校验目录路径（读写通用）

    Args:
        name: 客户端传入的目录路径

    Returns:
        已 resolve 的绝对路径

    Raises:
        HTTPException: 400 参数非法；403 路径越界
    """
    return resolve_within_roots(name, "目录路径")


#: 500 档固定响应文案（A155①，L179）：未分类异常不再把 ``str(exc)`` 原样塞进响应体——
#: 那里可能带部署根目录的绝对路径与文件系统状态（磁盘满 / 权限缺失）等可被利用的探测信号。
#: 原文只落服务端日志（``logger.exception``），客户端拿到的是这一份不含实现细节的固定话术。
INTERNAL_ERROR_DETAIL = "服务器内部错误，详情见服务端日志"

#: 400 档固定响应文案（L271 / A351）：客户端传入的路径名被操作系统判死时用的话术。
#: 与 A155① 同一口径——**不转发** ``str(exc)``，因为 ``OSError`` 的原文带着部署根绝对路径
#: （实测 ``[Errno 22] Invalid argument: 'D:\\deploy\\root\\a\nb.json'``）。
INVALID_PATH_NAME_DETAIL = "文件路径含当前系统不接受的字符或超出长度上限"

#: 可视化缺依赖返回给客户端的固定文案（不回异常原文，不写服务端路径）。
VISUALIZATION_DEPS_MISSING_DETAIL = (
    "缺少可视化依赖（wordcloud / matplotlib / scikit-learn），无法生成图表；"
    "请安装 requirements.txt 中的可视化依赖后重启服务"
)

#: 这两个 errno 的含义是「这个名字在任何账户下都不可能成立」，与磁盘满 / 权限缺失一类
#: 服务端状态不同： EINVAL 是名字里有系统禁止的字符，ENAMETOOLONG 是名字过长。
#: 实测 Windows 把「名字里有控制符」与「名字 5000 字符」都折成 errno 22，Linux 的
#: 对应物是 22 与 36，所以两支并收（``errno`` 常量按平台取值，不在本机重钉数字）。
_OS_REJECTED_NAME_ERRNOS = frozenset({errno.EINVAL, errno.ENAMETOOLONG})


def is_rejected_path_name(exc: BaseException) -> bool:
    """异常是不是「操作系统拒绝这个名字」那一档（400 而不是 500）

    ``FileNotFoundError`` / ``PermissionError`` 等虽然也是 ``OSError`` 子类，但它们的
    errno 不在这一格里，仍由各分支或 500 兜底处理；errno 为 ``None`` 的注入型
    ``OSError("磁盘读失败")`` 同样不进这一档——判据只认操作系统自己填的 errno。

    Args:
        exc: 下游抛出的异常

    Returns:
        True 表示这是客户端名字形状的错，应当回 400 固定文案
    """
    return isinstance(exc, OSError) and exc.errno in _OS_REJECTED_NAME_ERRNOS


def to_http_error(
    exc: Exception,
    *,
    not_found: str = "文件不存在",
    not_found_types: Tuple[type, ...] = (),
    boundary_types: Optional[Tuple[type, ...]] = None,
) -> HTTPException:
    """把下游抛出的异常映射成 HTTP 错误

    统一三件事，避免每个 handler 各写一套 ``except`` 分支：

    1. ``FileNotFoundError`` → 404（``not_found`` 可定制文案，如「备份不存在」）；
    2. ``JSONDecodeError`` → 400，且**不转发 json 模块的英文原文**；
    3. **具名域判决** → 400（参数或数据不合法，原文可行动、照回）：放行的是
       ``CLIENT_FAULT_TYPES`` 那几只**具名**类型（**按类型放行，不按父类
       ``ValueError`` 放行**，A386 / L316），或本调用点自己点名的 ``boundary_types``；
    4. 其余一切 → 500 且**只回固定文案** ``INTERNAL_ERROR_DETAIL``、原文落
       ``logger.exception``（不转发部署路径 / 文件系统状态，A155①）；
    5. ``is_rejected_path_name``（L271）→ 400 且用固定文案 ``INVALID_PATH_NAME_DETAIL``：
       errno 22 / 36 是操作系统对**名字形状**的判词（控制符、超长），与 NUL 那一形
       （操作系统抛 ``ValueError``）同属「参数非法」，不收进这一档就会出现
       「同一类输入两种码」。

    **第 3 档为什么按具名类型放行**（A386）：原先这一档是 ``isinstance(exc, ValueError)``
    的**泛档** ⇒ 框架 / 编码层 / 第三方库的**内部异常**（不是客户端的错）也会被回成
    400 判决，并把**内部原文**发给客户端（实测：孤立代理打到语义检索 ⇒ 400 +
    ``'utf-8' codec can't encode character '\\ud800' ...``）。泛档同时罩住两类东西，
    门口无从分辨 ⇒ 改成「只放行 SDK 判出来的具名域判决」。

    顺序有讲究：``JSONDecodeError`` 是 ``ValueError`` 的子类，必须先判。
    ``HTTPException`` **不**在这里处理 —— 它应当由调用方原样抛出，否则会被
    降级成 500。

    之所以把 400/500 的判据收在一处：此前两条路径是分散的，同一个
    「文件不是合法 JSON」在有的端点是 400、有的端点是 500，且都把
    ``"Expecting property name enclosed in double quotes: line 1 column 3"``
    这种解析器内部措辞原样回给了客户端。

    Args:
        exc: 下游抛出的异常
        not_found: 判定为「资源不存在」时使用的文案
        not_found_types: 额外视为「资源不存在」的异常类型。用于语义明确、
            但不是 ``FileNotFoundError`` 的情况（如 ``BackupError`` 唯一
            的抛出点就是「备份不存在」）。这些类型同样可能是 ``ValueError``
            子类，因此必须排在 400 档之前判定。
        boundary_types: 这一处**额外**放行的具名类型。``None`` 表示吃全仓默认
            那份 ``CLIENT_FAULT_TYPES``；给成空元组表示**这一处不放行任何
            ``ValueError``**（具名判决也落 500）。逐处证明的结果写在调用点旁。

    Returns:
        对应的 HTTPException
    """
    if isinstance(exc, FileNotFoundError) or (
        not_found_types and isinstance(exc, not_found_types)
    ):
        return HTTPException(status_code=404, detail=not_found)
    if isinstance(exc, json.JSONDecodeError):
        # 只回传行列号：足够定位，又不泄漏实现细节。
        return HTTPException(
            status_code=400,
            detail=_json_decode_detail(exc),
        )
    client_faults = CLIENT_FAULT_TYPES if boundary_types is None else boundary_types
    if client_faults and isinstance(exc, client_faults):
        return HTTPException(status_code=400, detail=str(exc))
    if is_rejected_path_name(exc):
        # L271：操作系统对「这个名字不可能成立」的判词（errno 22 / 36）不是服务端故障。
        # 同族的 NUL 输入在这一档之前已经由 ValueError 支拿到 400，收齐这一形才不再
        # 「同一类输入两种码」。文案固定：原文带部署根绝对路径（A155①）。
        return HTTPException(status_code=400, detail=INVALID_PATH_NAME_DETAIL)
    if isinstance(exc, UnicodeDecodeError):
        # t565：非 UTF-8 文件是客户端编码问题 ⇒ 400 固定文案，不回解码器英文原文。
        return HTTPException(status_code=400, detail=_unicode_decode_detail(exc))
    # 500 档（A155①）：原文只落服务端日志、不进响应体，防部署路径与文件系统状态外泄。
    logger.exception("未分类异常收敛为 500，原文仅留服务端日志、不转发客户端")
    return HTTPException(status_code=500, detail=INTERNAL_ERROR_DETAIL)


# ---------------------------------------------------------------------------
# 400 档放行的**具名**域判决名单（A386 / L316）
#
# **这一段刻意放在 `to_http_error` 之下**：`api/deps.py` 有一批**在册定位引用**
# （卷一 / 卷二账本、`docs/projects/augmentor/12-常见问题.md`、既有守卫）钉在 `def to_http_error(`
# 的现量行与它之前的若干行上 ⇒ 落在它之下，这一格与其余各格都**零位移**
# （L314 那只 `_json_decode_detail` helper 是同一个理由，见它上面的注释）。
#
# **名单是量出来的，不是推出来的**：① 对 `augmentor/` 全包做 AST 普查 ⇒ 生产代码里
# **没有一处**裸 `raise ValueError`（`augmentor/` 那一侧由 `test_exceptions.py` 的护栏
# 常年钉着；`api/routes/` 下唯一一处裸 `raise ValueError` 在 `system_ops.py`，本轮
# 改成具名域判决）⇒ SDK 抛的域判决共 21 个具名类型。
# ③ **名单的每一只都有既有契约背书**（这一格是本轮最贵的一处学费：先按「谁的错」
# 推的名单把三支既有守卫顶红了 —— 缺依赖与缺后端那两族在**本仓既有契约**里就是
# 400 + 可行动的判决，`tests/integration/test_excel_convert_cli_api_l80.py` /
# `test_excel_write_cli_api_l84.py` / `test_multilingual_consumption_l217.py`
# 三支逐字钉着 ⇒ 以**实测出来的既有契约**为准，不是以「谁的问题」为准）。
# ② 对全包 `int()` / `float()` 等可能抛 `ValueError` 的转换点普查 **97 处** ⇒
# 逐处看过：要么作用于**自己算出来的**数值，要么已被 `except (TypeError, ValueError)`
# 兜住（`outlier.py`）⇒ **没有一处**把客户端语料里的字段裸转成数字 ⇒ 泛档那一格
# 在产品面上只可能罩住「内部异常」这一类。
# ---------------------------------------------------------------------------
from augmentor.exceptions import (  # noqa: E402  （刻意放在函数之下，见上面的理由）
    DataFormatError,
    DataLoadError,
    DedupError,
    ModelNotConfiguredError,
    PipelineError,
    QualityError,
    UnsupportedFormatError,
    VectorError,
    VisualizationError,
)

#: 400 档放行的**具名**域判决类型（**按类型放行，不按父类 `ValueError` 放行**）。
#:
#: 收窄的理由与逐处证明见 `to_http_error` 的 docstring 与账本 L316 块；
#: 「`ValueError` 泛档」那一格在 A386 那一行有案（内部异常被回成 400 判决、
#: 内部原文发给客户端）⇒ 本名单是它的收口。
#:
#: **每一只都在本仓有既有契约背书**：`DataLoadError`（缺 pandas / openpyxl 时那句
#: 「pip install pandas openpyxl」的可行动判决，CLI 侧同形状）与
#: `ModelNotConfiguredError`（「翻译需要配置模型后端」）两族都是 400，不是 500。
CLIENT_FAULT_TYPES = (
    DataValidationError,
    DataFormatError,
    UnsupportedFormatError,
    QualityError,
    DedupError,
    PipelineError,
    VectorError,
    DataLoadError,
    ModelNotConfiguredError,
)


def raise_internal_error(exc: Exception) -> None:
    """未分类异常收敛为 500：原文只落服务端日志、客户端拿固定文案（A155②，L180）

    各路由收尾分支的裸 ``detail=str(e)`` 500 统一走这一处：``str(exc)`` 可能带部署根
    绝对路径与文件系统状态（磁盘满 / 权限缺失等可被利用的探测信号），一律降级为服务端
    日志，客户端只拿 ``INTERNAL_ERROR_DETAIL``。与 to_http_error 的 500 支同一口径
    （A77 一条 500 泄漏判据住一处），区别只是这里直接 raise、供路由 except 分支调用。

    L271 的例外：``is_rejected_path_name`` 为真时 raise 的是 400 而不是 500——
    操作系统对名字形状的判词（errno 22 / 36）不是服务端故障，与 to_http_error 同一判据、
    住同一处。

    A280 的第 404 档：``FileNotFoundError``（资源不存在）raise 404 +「文件不存在」，
    与 to_http_error 的第一支同文案同判据。其余 ``OSError``（权限、磁盘满、被占用）
    仍走 500：本仓没有 Retry-After 重试通道，改成 503 / 429 只会换一个码而不带来可重试
    语义，状态码是对外契约，故维持现状。

    L274 的第二条例外：``DatasetTextError``（数据集里「被当作文本用的字段」装了非字符串
    值）也 raise 400，文案取 `str(exc)`——那句判决点名**第几条、哪个字段、实际是什么类型**，
    是调用方修自己那份文件唯一需要的信息，而 `to_http_error` 的 ``ValueError`` 支本来就
    原文照回同一句话（A77 一条判据住一处）。放行**按这个具名子类**而不是按父类
    ``DataValidationError``：后者在 ``raise_internal_error`` 里的归宿由 L272 按 **A280**
    （待拍，状态码是对外契约）逐格钉死，按父类放行会把那些格子一起改掉。
    """
    if isinstance(exc, DatasetTextError):
        raise HTTPException(status_code=400, detail=str(exc))
    if isinstance(exc, FileNotFoundError):
        # A280 ①：「资源不存在」是客户端错误，不该收敛成 500。与 to_http_error
        # 的 404 支同一文案、同一判据（这里只是 raise 而不是返回）。
        raise HTTPException(status_code=404, detail="文件不存在")
    if is_rejected_path_name(exc):
        raise HTTPException(status_code=400, detail=INVALID_PATH_NAME_DETAIL)
    logger.exception("未分类异常收敛为 500，原文仅留服务端日志、不转发客户端")
    raise HTTPException(status_code=500, detail=INTERNAL_ERROR_DETAIL)


_JSON_KIND_NAMES = {
    dict: "对象", list: "数组", str: "字符串", int: "数字", float: "数字",
    bool: "布尔值", type(None): "空值",
}


def _json_kind(value) -> str:
    """JSON 值的类型中文名，用于「顶层形态不对」的 400 文案"""
    return _JSON_KIND_NAMES.get(type(value), type(value).__name__)


def assert_dataset_shape(data: Any, subject: str = "数据文件") -> list:
    """数据集形态判据：顶层必须是数组、元素必须是对象，返回原值

    抽成函数是因为**两条进料路径都要判而此前只有读侧判**。`read_items` 的
    docstring 写明了为什么必须判（下游一律按 `item.get(...)` 取字段，形态不对会
    深入到 `augmentor/` 内部才炸成 500），而上传侧改前根本不判：实测
    `json.dumps("hello")` 上传 **200**、落盘 7 字节的 `"hello"`、响应还报
    `count: 5`（把字符数当条数）——上传端点写出一份读端点自己会拒绝的文件。

    Args:
        data: 已解析好的 JSON 值
        subject: 文案里的主体名。读侧用默认的「数据文件」（逐字保持既有文案），
            上传侧传「上传内容」

    Returns:
        原值（已确认是 `list`）

    Raises:
        HTTPException: 400 顶层不是数组，或某个元素不是对象
    """
    if not isinstance(data, list):
        raise HTTPException(
            status_code=400,
            detail=f"{subject}的顶层必须是 JSON 数组，当前是{_json_kind(data)}",
        )
    for index, item in enumerate(data):
        assert_dataset_item(item, index, subject)
    return data


def assert_dataset_item(item: Any, index: int, subject: str = "数据文件") -> None:
    """单条数据项的形态判据：必须是 JSON 对象

    流式上传边逐条解析、写完就丢，拿不到整份列表，所以把「第 N 个数据项」这一判
    收成一条可单独调用的判据；文案仍只住一处，两条路给用户的措辞不会漂移。

    Args:
        item: 已解析的一条记录
        index: 它在数据集里的 0 基下标（文案里显示为 1 基）
        subject: 文案里的主体名

    Raises:
        HTTPException: 400 该条不是 JSON 对象
    """
    if not isinstance(item, dict):
        raise HTTPException(
            status_code=400,
            detail=(
                f"{subject}的第 {index + 1} 个数据项必须是 JSON 对象，"
                f"当前是{_json_kind(item)}"
            ),
        )


def read_items(file_path: Path) -> list:
    """同步读取**已 resolve** 的 JSON 数据集文件

    与 ``load_items`` 的分工：``load_items`` 收客户端传入的**名字**（负责解析与
    白名单校验），本函数收**已经 resolve 过的路径**——供「一次校验、多次读取」
    的路由复用（数据集对比要读两个文件，聚合要读任意多个）。

    Args:
        file_path: 已 resolve 的绝对路径

    Returns:
        数据列表

    Raises:
        HTTPException: 400 文件不是合法 JSON（含 NaN/Infinity，L333/A353）；或顶层不是数组 / 数组元素不是对象

    形态校验在 `assert_dataset_shape`（本函数与 `POST /api/data/upload` 共用同一份）
    而不是各调用点，是因为下游一律按 `item.get(...)` 取字段：
    顶层是对象时拿到的是键（字符串），元素是标量时拿到标量，都会深入到
    `augmentor/` 内部才炸出 `'str' object has no attribute 'keys'` 这类
    AttributeError，变成 500 并把 Python 内部措辞回给客户端。
    唯一例外是 `/api/dataset/validate`——它的职责就是报告畸形数据项，
    因此它不经本函数，自己走 `DatasetValidator.validate_file`。
    """
    try:
        data = _read_json_with_retry(file_path)  # L337/A356：整段读含有限重试
        # L333/A353：严格 JSON 由 helper 内的 parse_constant 保证，非有限值在这里出声
    except json.JSONDecodeError as e:
        raise to_http_error(e) from e

    return assert_dataset_shape(data)


# 第 53 轮：数据集读取的有界 LRU 缓存。
# `/api/data/load` 每次翻页/搜索都整份重读重解析（3.6MB/6902 条实测 ~15ms），
# 而文件在写操作之间不变。缓存键含 mtime_ns + size：写路径（mutate/write）
# 会让 stat 变化 → 旧键自动失效，**无需显式失效**。失败不缓存（下次重试）。
_DATA_READ_CACHE: "OrderedDict[tuple, list]" = OrderedDict()
_DATA_READ_CACHE_MAX = 2
_DATA_READ_CACHE_LOCK = threading.Lock()


def invalidate_data_read_cache(file_path: Optional[Path] = None) -> None:
    """写侧显式作废读缓存：同 mtime tick 且等长的覆写也会命中旧键（t500）"""
    with _DATA_READ_CACHE_LOCK:
        if file_path is None:
            _DATA_READ_CACHE.clear()
            return
        target = str(file_path)
        for key in [k for k in _DATA_READ_CACHE if k[0] == target]:
            _DATA_READ_CACHE.pop(key, None)


def _read_items_cached(file_path: Path) -> list:
    """`read_items` 的带缓存版本（键 = path + mtime_ns + ctime_ns + ino + size）。"""
    st = file_path.stat()
    key = (str(file_path), st.st_mtime_ns, st.st_ctime_ns, st.st_ino, st.st_size)
    with _DATA_READ_CACHE_LOCK:
        cached = _DATA_READ_CACHE.get(key)
        if cached is not None:
            _DATA_READ_CACHE.move_to_end(key)
            return cached
    data = read_items(file_path)
    with _DATA_READ_CACHE_LOCK:
        _DATA_READ_CACHE[key] = data
        _DATA_READ_CACHE.move_to_end(key)
        while len(_DATA_READ_CACHE) > _DATA_READ_CACHE_MAX:
            _DATA_READ_CACHE.popitem(last=False)
    return data


async def read_json_file(file_path: Path) -> list:
    """异步读取 JSON 文件（第 53 轮起走有界 LRU 缓存）

    Args:
        file_path: 文件路径

    Returns:
        数据列表

    Raises:
        HTTPException: 400 文件不是合法 JSON
    """
    return await asyncio.to_thread(_read_items_cached, file_path)


def _sync_write_json(file_path: Path, data: list):
    """同步写入 JSON 文件 —— 整份数据集落盘的**唯一咽喉**，原子替换在 `atomic_write_json`

    为什么这一层必须有名字：API 面写数据集的三处整份写回（`api/routes/data.py` 上传
    落点的 `write_json_file_locked`，以及 `mutate_json_file` 里更新、删除单条的锁内
    写回）全部落在 `atomic_write_json` 上，所以「读者看不见半份」这一条只需在一处成立。
    把它接进 `augmentor/atomic_write.py` 而不是在此复刻八行，
    是因为断点写边（`augmentor/checkpoint.py` 的 `_save_checkpoint`）撞的是同一族缺陷，
    而它的读侧后果更重 —— 那里截断不报错，而是把已有进度读成「没有断点」。两兄弟模块共用
    一把尺子，漂移就有守卫可抓（`tests/unit/test_atomic_json_write_l99.py`）。

    取证的数字（写窗口 0.7 s / 45 MB、两次 `JSONDecodeError` 的字节读数）记在
    `atomic_write_json` 自己的文档串里，这里是调用点，不复述。

    Args:
        file_path: 目标路径（父目录不存在时创建）
        data: 要序列化的记录列表；失败时目标文件保持原样，不留临时件
    """
    atomic_write_json(file_path, data)
    invalidate_data_read_cache(file_path)


async def write_json_file(file_path: Path, data: list):
    """异步写入 JSON 文件

    Args:
        file_path: 文件路径
        data: 数据列表
    """
    await asyncio.to_thread(_sync_write_json, file_path, data)


async def write_json_file_locked(file_path: Path, data: list):
    """写 JSON 文件，并在**写线程内**持有该路径的 `path_lock`

    与 `mutate_json_file`（读-改-写整段持锁）共用同一把按路径的可重入锁。上传是整份
    覆盖：若它的写不参与这把锁，一次「读回旧快照 → 上传落盘 → 旧快照整份写回」的交错
    就会把上传的整份数据集凭空吞掉，而两个请求都回 200。锁必须在线程里拿、不能在
    `await` 上持线程锁（理由同 `mutate_json_file`）。

    Args:
        file_path: 文件路径
        data: 数据列表
    """
    def _locked_write():
        with path_lock(file_path):
            _sync_write_json(file_path, data)

    await asyncio.to_thread(_locked_write)


async def run_in_thread(func: Callable[..., Any], *args, **kwargs) -> Any:
    """在线程池中执行阻塞函数

    Args:
        func: 待执行函数
        *args: 位置参数
        **kwargs: 关键字参数

    Returns:
        函数返回值
    """
    return await asyncio.to_thread(func, *args, **kwargs)


async def run_in_thread_locked(file_path: Path, func: Callable[..., Any],
                               *args, **kwargs) -> Any:
    """在按路径的锁里跑一段同步的整段操作（t427）

    `mutate_json_file` 管的是「读回列表 → 就地改 → 写回」的短段；写盘变换类端点
    的整段（读输入 → 变换 → 整份写回）同样不能拆成两次原子：输入与输出是同一个
    文件时，两个请求各自拿着旧快照写回，后写的那一份会把前一次 update / delete
    抹掉（与 t419 的 translate 同因）。这里与 `mutate_json_file` 共用同一把
    `path_lock`（可重入的线程锁）⇒ 整段必须放进工作线程，并与并发写者互斥。

    Args:
        file_path: 被读写的那个文件（锁的键）
        func: 同步函数，整段在锁内执行
        *args: 位置参数
        **kwargs: 关键字参数

    Returns:
        函数返回值
    """
    def _locked():
        with path_lock(file_path):
            result = func(*args, **kwargs)
            invalidate_data_read_cache(file_path)
            return result

    return await asyncio.to_thread(_locked)


def require_file(filename: str) -> Path:
    """校验文件存在、位于白名单目录内并返回路径

    Args:
        filename: 文件名或路径

    Returns:
        Path 实例

    Raises:
        HTTPException: 400 参数非法；403 路径越界；404 文件不存在
    """
    return resolve_data_path(filename)


def load_items(filename: str) -> List[dict]:
    """同步加载数据文件（供线程内使用）

    Args:
        filename: 文件路径

    Returns:
        数据列表

    Raises:
        HTTPException: 400 参数非法 / 文件不是合法 JSON；403 路径越界；404 文件不存在
    """
    return read_items(require_file(filename))


def save_items(filename: str, items: List[dict]):
    """同步保存数据文件（供线程内使用）

    Args:
        filename: 文件路径
        items: 数据列表
    """
    _sync_write_json(resolve_data_path(filename, for_write=True), items)


def _json_decode_detail(exc: json.JSONDecodeError) -> str:
    """JSON 解析失败的那句中文判决（**两把门口共用一份** ⇒ 判据住一处）

    `to_http_error` 与 `raise_boundary_error` 都用它 ⇒ 同一份坏文件在两条路上拿到
    **逐字相同**的那句判决（`数据文件不是合法 JSON（第 N 行第 M 列）`）。
    只回传行列号：足够定位，又不泄漏实现细节。

    放在这里而不是 `to_http_error` 上面，是因为**行号纪律**：卷二账本 L304 块有一处
    在册引用钉在 `def to_http_error(` 的现量行（`api/deps.py:525`）⇒ 这只 helper
    落在它**之下**才不会把那一格顶走（`api/deps.py` 全仓无在册引用指向 821 之后）。
    """
    return f"数据文件不是合法 JSON（第 {exc.lineno} 行第 {exc.colno} 列）"


def raise_boundary_error(
    exc: Exception,
    *,
    not_found: str = "资源不存在",
    not_found_types: Tuple[type, ...] = (),
    boundary_types: Tuple[type, ...] = (),
) -> None:
    """SDK 那把门口判据（``DataValidationError``）落 **400**，其余照旧收敛 500

    **A280 / L311**：另接一只**「资源不存在」**的窄口（``not_found_types``）——
    形状与 ``to_http_error`` 的同名参数逐格一致（A77：判据住一处，两把门口同形）。
    语义明确的「不存在」类异常（如 ``VersionError`` 的唯一抛出点是「版本不存在」）
    在这里落 **404**，而不是被一刀切折成 500；文案取**固定**的 ``not_found``，
    不回显调用方给的名字。

    **A280 / L313**：再接**第二只窄口**（``boundary_types``）—— **400 档的域判决白名单**，
    与 ``not_found_types`` 逐格同形（同名同形、同样是**按类型放行**而不是按父类放行）。
    它存在的理由：有的模块把域判决**折成了自己的异常**（``augmentor/dedup.py`` 把
    ``require_ratio`` 那句判决折成 ``DedupError``），那一族不在 ``DataValidationError``
    家族里 ⇒ 按家族放行接不住它 ⇒ 只能按**具名类型**点名放行。
    **为什么不用 ``ValueError`` 泛档**：泛档会把**内部**异常也回成 400 + 原文
    （A386 那一族「内部异常原文当 400 判决外发」），而一刀切 500 又会把调用方的参数缺陷
    说成服务端故障 ⇒ 两头都错时取中间：**具名放行、其余照旧 500**。
    文档取 ``str(exc)``，与 400 档同口径（``to_http_error`` 的 ``ValueError`` 支同样回原文）。

    与 `raise_internal_error` 的差别只有一格，而这一格是**语义**的：
    `augmentor/validation.require_within_dir` 拦的是「调用方把一个名字当路径片段用、
    而它拼出了自己的目录之外」（版本 ID / 任务 ID / 数据集名 / 分片前缀），那是
    **请求方的错**，客户端必须拿到那句判决，而不是「服务器内部错误」这种把参数缺陷
    伪装成服务端故障的答案。反过来，`VersionError`（同为 ``ValueError`` 子类）与其余
    未分类异常**不在本函数放行之列** —— 一刀切把它们改成 400 会动到对外状态码契约
    （A280 那一族，待拍），所以这里按**类型**放行而不是按「是不是 ValueError」放行。

    文案取 `str(exc)` 与 400 档同口径（`to_http_error` 的 ValueError 支同样回原文）；
    `require_within_dir` 的文案刻意只含名字与目录标签，不含解析后的绝对落点。
    """
    if not_found_types and isinstance(exc, not_found_types):
        raise HTTPException(status_code=404, detail=not_found)
    if isinstance(exc, VisualizationError):
        # 可选可视化依赖（wordcloud / matplotlib / scikit-learn）缺失：不是服务端
        # 未知故障，也不是请求方参数错误 ⇒ 503 + 可行动的缺失清单，而不是 200 空图。
        raise HTTPException(status_code=503, detail=VISUALIZATION_DEPS_MISSING_DETAIL)
    if isinstance(exc, json.JSONDecodeError):
        # A280 / L314：坏 JSON 文件是**客户端那份文件**的错 ⇒ 400 + 同一句中文判决
        # （与 `to_http_error` 那一档逐字同源 ⇒ 判据住一处；只回行列号，不回原文）。
        raise HTTPException(status_code=400, detail=_json_decode_detail(exc))
    if isinstance(exc, UnicodeDecodeError):
        # t565：与 `to_http_error` 同一窄口、同一句固定文案（判据住一处）。
        raise HTTPException(status_code=400, detail=_unicode_decode_detail(exc))
    if isinstance(exc, DataValidationError) or (
        boundary_types and isinstance(exc, boundary_types)
    ):
        raise HTTPException(status_code=400, detail=str(exc))
    raise_internal_error(exc)


async def mutate_json_file(file_path: Path, transform: Callable[[List], None]) -> None:
    """在同一把按路径的锁里完成 **读 → 改 → 写**（L273 为「丢更新」那一族而立）

    为什么锁必须罩住整段而不只是写那一步：`read_json_file` 与 `write_json_file` 各自都是
    原子的，但**两次原子不等于一次原子**。两个请求各自读回同一份旧内容、各自只改自己那
    一格、各自把**整份**写回，后写的那一份带着旧快照 ⇒ 前一次改动凭空消失，而两边都拿到
    `{"success": true}`。实测（Temp 沙箱、单进程单 worker）：200 条数据集上 20 支并发
    `PUT /api/data/update` 只有 1 处落盘，`DELETE` 20 支只删掉 1 条。

    锁是 `threading.RLock`（可重入：外层整段与内层自保护的读点用同一个路径键）而不是
    `asyncio.Lock`，所以整段读-改-写**放进一支工作线程**里跑：
    一则在 `await` 上持有线程锁是错的，二则这样能和本仓的同步写者（`augmentor/backup.py`
    的索引、`augmentor/version_control.py` 与 `versioning.py` 的版本账）共用同一把按路径的锁，
    异步面与同步面之间也互斥。

    只管**同进程**：多 worker（多进程）部署下这把锁跨不出去，那一档记在账本里待拍。

    Args:
        file_path: 目标数据集路径
        transform: 就地对读回的记录列表做修改的函数；它抛出的异常（含 `HTTPException`）
            原样上抛，此时**不写盘**，磁盘保持进入时的内容
    """
    def _read_modify_write():
        with path_lock(file_path):
            items = read_items(file_path)
            transform(items)
            atomic_write_json(file_path, items)
            invalidate_data_read_cache(file_path)

    await asyncio.to_thread(_read_modify_write)


# L333/A353：严格 JSON 读侧的唯一判据。`json.load(parse_constant=...)` 把
# `NaN` / `Infinity` / `-Infinity` 三个字面量交给它；抛 HTTPException(400) 而不是
# ValueError，是为了让「不是合法 JSON」与 to_http_error 的 400 口径一致，同时保留
# read_items 里 `raise to_http_error(e) from e` 这格直接出声形状（l265 名册不因此变松）。
def _reject_nonfinite(_literal: str):
    raise HTTPException(status_code=400, detail="数据集含非有限数值，不是合法 JSON")


# L337/A356 候选② + ③：Windows 上读句柄与写侧 `os.replace` 相撞的那一瞬会抛
# `PermissionError [Errno 13]`（POSIX 的 rename 不受打开句柄影响）。瞬时失败可能落在
# `open()` 也可能落在随后的 `read()`，所以**整段读**一起重试：3 次、间隔 10ms，
# 窗口一过读就成功；三次都失败按题 1 放行的状态码口径回 **503**（服务暂时不可用），
# 错误体是中文固定文案，原文只进服务端日志、不进响应体也不落部署路径。
# 循环刻意住在这个 helper 里而不是 `read_items` 体内：l298 的结构臂钉的是「读侧
# 有没有重试循环」，把它抽出来既不放松那把尺子，也让判据只有一份。
#
# 候选② 先补记：同一替换窗口里读者还会撞上另外两形 —— ① 目录项正在换名 ⇒ `open()`
# 抛 `FileNotFoundError`；② 已打开但内容尚未落定 ⇒ 读到空文本。两形与 PermissionError
# 同窗口、同退避，但**耗尽后的归宿不同**：文件真不存在就原样抛 `FileNotFoundError`
# （路由层照旧折 404），空内容就原样抛标准 `JSONDecodeError`（`read_items` 照旧折
# 400）—— 只有 PermissionError 回 503。**非空的坏 JSON 绝不重试**：损坏是确定性
# 错误，重试只会把它藏起来。每形重试各记一次数，事后能判断窗口是否真的发生过。
_READ_RETRY_COUNTS = {"permission": 0, "missing": 0, "empty": 0}


def _read_json_with_retry(file_path, *, attempts: int = 3, delay: float = 0.01):
    import time

    last = None
    for i in range(attempts):
        try:
            with open(file_path, "r", encoding="utf-8") as f:
                text = f.read()
        except PermissionError as exc:
            last = exc
            _READ_RETRY_COUNTS["permission"] += 1
            logger.warning("读数据集撞上瞬时 PermissionError，第 %s/%s 次重试: %s",
                           i + 1, attempts, exc)
            if i + 1 < attempts:
                time.sleep(delay)
            continue
        except FileNotFoundError as exc:
            last = exc
            _READ_RETRY_COUNTS["missing"] += 1
            logger.warning("读数据集撞上瞬时 FileNotFoundError（写侧正在替换？），"
                           "第 %s/%s 次重试: %s", i + 1, attempts, exc)
            if i + 1 < attempts:
                time.sleep(delay)
            continue
        except UnicodeDecodeError as exc:
            # t548 / t538-F2：不是 UTF-8 是确定性的客户端文件问题 ⇒ 不重试，
            # 400 点名文件与编码（与上传端点那句「不是合法的 UTF-8 文本」同口径）。
            raise HTTPException(
                status_code=400,
                detail=(f"数据文件不是 UTF-8 编码：{Path(file_path).name}"
                        f"（第 {exc.start} 字节起无法解码）"),
            ) from exc
        try:
            return json.loads(text, parse_constant=_reject_nonfinite)
        except json.JSONDecodeError as exc:
            if text.strip():
                raise
            last = exc
            _READ_RETRY_COUNTS["empty"] += 1
            logger.warning("读数据集读到空内容（写侧正在替换？），第 %s/%s 次重试",
                           i + 1, attempts)
            if i + 1 < attempts:
                time.sleep(delay)
    if not isinstance(last, PermissionError):
        raise last
    logger.exception("读数据集重试耗尽，按 503 回执", exc_info=last)
    raise HTTPException(status_code=503, detail="数据集正被写入，请稍后重试") from last

def stage_gates(config) -> dict:
    """L343/A271：十只出厂与行为对齐的阶段闸，逐节读一次并回显生效值。

    今天这十只端点/阶段都无条件在跑，出厂值原先却是 False —— 真接进阶段入口
    会一次性关掉十个功能。按用户代拍口径先把出厂值对齐成 True（行为零漂移），
    再让它们有真实读者：本函数由 get_pipeline() 在装配时调用一次，
    结果挂在管道上供阶段入口与排障回显读取。

    L345 起关闸判定实时走本函数：StageGateMiddleware 按 STAGE_ENDPOINTS 映射
    把对应端点挡回 400；出厂全 True ⇒ 零行为漂移（见卷二 L343 日志块）。
    """
    return {
        "context": config.context.enabled,
        "sampler": config.sampler.enabled,
        "expander": config.expander.enabled,
        "tracker": config.tracker.enabled,
        "rag": config.rag.enabled,
        "evaluation": config.evaluation.enabled,
        "multimodal": config.multimodal.enabled,
        "benchmark": config.benchmark.enabled,
        "active_learning": config.active_learning.enabled,
        "frameworks": config.frameworks.enabled,
    }


# ---------------------------------------------------------------------------
# t164：密钥取值与安全配置（刻意追加在文件末尾，不动上方任何在册引用的行号）
# ---------------------------------------------------------------------------


class SecurityConfigError(RuntimeError):
    """安全相关配置自相矛盾（空白密钥等）：启动期就该拒绝，而不是静默降级"""


def api_key_value() -> Optional[str]:
    """``AUGMENTOR_API_KEY`` 的有效值

    ``api_key_required`` 判的是「有没有可用密钥」；本函数把「没设」与
    「设了但是空白」分开：后者是一个手滑的 ``AUGMENTOR_API_KEY=``，
    改前被 ``.strip()`` 折成「未设置」、鉴权静默关闭。启动期由
    ``api.main.validate_bind_security`` 之外的 ``api.main`` 导入期检查拒收它。

    Returns:
        去空白后的密钥；环境变量不存在时返回 None

    Raises:
        SecurityConfigError: 变量存在但值为空白
    """
    raw = os.environ.get(API_KEY_ENV)
    if raw is None:
        return None
    value = raw.strip()
    if not value:
        raise SecurityConfigError(
            f"{API_KEY_ENV} 已设置但为空白：请填入真实密钥，或删除该环境变量"
            "（零配置只在服务绑定回环地址时可用）"
        )
    return value


def api_key_matches(supplied: Optional[str]) -> bool:
    """请求头送来的 ``X-API-Key`` 是否与当前密钥匹配（常量时间）

    全仓唯一的密钥比较点：``WriteTransportGate`` 与 ``verify_api_key`` 都调这里，
    守卫 ``test_api_key_charset_l269`` 因此仍然只量到一处 ``compare_digest``。

    Args:
        supplied: 请求头里的密钥；缺省为 None

    Returns:
        是否匹配；未设密钥时恒为 False（没有可比的值）
    """
    expected = api_key_value()
    if not supplied or not expected:
        return False
    return secrets.compare_digest(supplied.encode(), expected.encode())


def _unicode_decode_detail(exc: UnicodeDecodeError) -> str:
    """非 UTF-8 文件的固定判决（``to_http_error`` 与 ``raise_boundary_error`` 共用）

    只回字节偏移：够定位编码坏点，又不外泄解码器英文原文（与 ``_json_decode_detail`` 同纪律）。
    放在文件末尾是为了不动既有行号（``api/deps.py:525`` 等在册引用零平移）。
    """
    return f"数据文件不是 UTF-8 编码（第 {exc.start} 字节起无法解码）"
