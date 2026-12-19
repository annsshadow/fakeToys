# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""整份 JSON 的**原子**落盘 —— 读者永远看不见半份

存在理由是一条实测，不是一种洁癖（L99，`Temp/l99q/fin_after_drain_l99.py`）：一份
240 000 行的 xlsx 上传在服务端要处理 7.44 s，客户端在这段里放弃之后服务端**照样写完**，
而轮询读者在 t=5.76 s 与 6.05 s 两次读到 `JSONDecodeError`（磁盘上分别是 9 239 624 B 与
39 668 789 B，最终 45 840 001 B）。⇒ 旧写法 `open(path, 'w') + json.dump` 的**整个写窗口
都是一份坏数据集**：读端点、列表刷新、任何按 `*.json` 扫目录的消费者在窗口里都会拿到截断
的 JSON，而它们报出来的是一句「文件不是合法 JSON」——一份本来好好的文件被写得像是坏了。

同一轮量出的另一格更值得记：`CheckpointManager.load_checkpoint()` 的读侧是
`except Exception: logger.error(...); return None`，所以断点文件被截断时它不报错，而是
**返回「没有断点」**——上一轮写下的增量文件明明还在盘上，却再也不会被合并。截断在断点这一
条路上的读数不是「一次失败的读取」，是「整段已完成的工作凭空消失」。

因此本模块只管一件事：**要么旧内容，要么新内容，没有中间态**。`os.replace` 在同一文件系统
内是原子替换（Windows 走 `MoveFileExW` 的 `REPLACE_EXISTING`），先写同目录临时件再换过去
就够了。

判据口径（决定哪些写面该走这里，L99 的普查见账本 A182）：只看**读侧拿到截断内容时的行为**
——读侧把坏 JSON 报成异常 / 按未命中重算的，半份窗口是可恢复的代价，不必动；读侧把坏 JSON
**变成一个错误答案**（`return None` 那种）的，必须走原子替换。

刻意不做的事：不加 `os.fsync`。本轮修的是「读者看见半份」，它只需要原子替换；`fsync` 管的
是断电之后的持久性，是另一条主张，而且要拿真实写盘开销去换，本仓没测过那份开销。
"""

import errno
import hashlib
import json
import logging
import os
import secrets
import tempfile
import threading
import time
from pathlib import Path
from typing import Any, Dict, List, Optional, Union

logger = logging.getLogger(__name__)

# 同名并发替换在 Windows 上会撞到瞬时的 `ERROR_ACCESS_DENIED`：两支线程同时把各自的临时件
# 换到同一个目标时，后到的那支会被拒绝（L99 的并发守卫实测：8 支线程同一时刻写同一文件，
# 不打重试必有 PermissionError）。旧写法不报这个错，因为它让两支线程**同时往同一个文件里
# 交错写**——那是一份坏文件而没有人出声。所以这里换成正面处置：短暂退避重试，换上就成功，
# 上限内始终失败才抛。上限 5 次 × 20 ms ⇒ 最坏多花 0.08 s，且只在真的撞车时才付。
_SWAP_ATTEMPTS = 5
_SWAP_BACKOFF_S = 0.02


def _replace_with_retry(src: Path, dst: Path):
    """`os.replace` 的有界重试档，只对 Windows 的瞬时拒绝访问重试

    最后一次替换刻意放在循环外：它让「上限内始终被拒」不需要一个 `if attempt == 末次: raise`
    的分支，于是循环的自然出口就是「前面每次都被拒、最后一次照常上抛」这条真实路径。
    旧写法那条 `raise` 让循环出口结构上不可达，覆盖率只能挂着一个永远红不了的偏支。
    """
    for _attempt in range(_SWAP_ATTEMPTS - 1):
        try:
            os.replace(src, dst)
            return
        except PermissionError:
            time.sleep(_SWAP_BACKOFF_S)
    os.replace(src, dst)


def atomic_replace(src: Path, dst: Path) -> None:
    """把已经写好的临时件原子替换到目标路径（带 Windows 占用重试）

    给「自己渲染非 JSON 格式、但仍要求读者只看见旧或新完整文件」的写边复用：
    与 `atomic_write_json` / `atomic_write_text` 同一套替换语义，不另抄一份重试策略。

    调用方负责在 `finally` 里清理临时件（替换成功后它已不存在，`missing_ok` 即可）。

    Args:
        src: 已写完的临时文件（必须与目标同卷，否则 `os.replace` 会退化成复制）
        dst: 目标文件

    Raises:
        OSError: 重试上限内仍无法替换（目标被独占等）
    """
    _replace_with_retry(Path(src), Path(dst))


def _discard_tmp(tmp: Path) -> None:
    """尽力清掉临时件，任何清理失败都不许顶替调用方正在抛的那个异常

    两格各管一件事。`missing_ok=True` 管「临时件已经不在」：`os.replace` 成功之后它本该
    消失，判过存在再删仍然留着一个并发窗口。外层 `except OSError` 管「删它这件事失败」：
    Windows 上杀软或索引器暂占句柄时 `unlink` 抛 `PermissionError`，而 `finally` 里抛出的
    异常会**顶替**上面那次真正的写失败，把本模块 docstring 承诺的「异常原样上抛」变成一句
    不相干的清理报错。留在盘上的临时件不匹配任何目录扫描（前导点 + `.tmp-` 中段），代价是
    垃圾而不是坏答案，所以这里出声即可、不升级成失败。
    """
    try:
        tmp.unlink(missing_ok=True)
    except OSError as cleanup_error:
        logger.warning("清理临时件失败 %s: %s", tmp, cleanup_error)


def atomic_write_json(file_path: Path, data: Union[List, Any],
                       ensure_ascii: bool = False, indent: Optional[int] = None):
    """把 `data` 序列化成紧凑 JSON，原子地替换到 `file_path`

    失败语义：序列化或写盘抛错时目标文件**保持原样**（旧内容还在），临时件被清掉，
    异常原样上抛交给调用方判决 —— 本模块不吞异常，因为吞掉它就把「写失败」变成了
    「写成功但内容没变」。

    Args:
        file_path: 目标路径，父目录不存在时创建
        data: 可 JSON 序列化的对象（数据集是 list，断点与索引是 dict）

    Raises:
        OSError: 建目录失败，或临时件写失败，或替换在重试上限内始终被拒绝
        TypeError: 不可序列化的值；ValueError: 非有限浮点 NaN/Inf（L333/A353，均在临时件上抛，目标不受影响）
    """
    file_path = Path(file_path)
    file_path.parent.mkdir(parents=True, exist_ok=True)
    # 前导点 + `.tmp-` 中段：让它不匹配 `*.json`，否则目录扫描会把半份临时件当成一份
    # 数据文件列出来 —— 那只是把缺陷换了个位置。随机后缀保证同名并发写不互相踩临时件。
    tmp = file_path.with_name(f".{file_path.name}.tmp-{secrets.token_hex(4)}")
    try:
        with open(tmp, "w", encoding="utf-8") as f:
            if indent is None:
                json.dump(data, f, ensure_ascii=ensure_ascii, separators=(",", ":"), allow_nan=False)  # L333/A353 严格 JSON
            else:
                json.dump(data, f, ensure_ascii=ensure_ascii, indent=indent, allow_nan=False)  # L333/A353
        _replace_with_retry(tmp, file_path)
    finally:
        _discard_tmp(tmp)


def atomic_write_text(file_path: Path, text: str):
    """把一段文本原子地替换到 `file_path`（L163 为 JSONL 导出边而加）

    与 `atomic_write_json` 同一替换语义：失败时目标保持原样、临时件清掉、
    异常原样上抛。临时件命名同样以「前导点 + `.tmp-` 中段」避开 `*.json`
    与 `*.jsonl` 的目录扫描。
    """
    file_path = Path(file_path)
    file_path.parent.mkdir(parents=True, exist_ok=True)
    tmp = file_path.with_name(f".{file_path.name}.tmp-{secrets.token_hex(4)}")
    try:
        with open(tmp, "w", encoding="utf-8", newline="") as f:
            f.write(text)
        _replace_with_retry(tmp, file_path)
    finally:
        _discard_tmp(tmp)


# ============ 读-改-写的互斥（L273，t453 起跨进程） ============

#: 按「规范化后的绝对路径」登记的互斥锁。第二把尺子管的是本模块 docstring
#: 没覆盖的那一半承诺：`os.replace` 保证**读者**看不见半份，它保证不了**写者**不互相
#: 覆盖 —— 两个写者各自先读整份、各自改自己那一格、各自整份写回，后写的那一份带着
#: 旧快照，把前一次改动凭空抹掉，而两边都回了 `success: true`。
#: 实测（Temp 沙箱，`probe_race.py` / `probe1_guard.py` / `probe3_versions.py`）：
#: 同一份 200 条数据集上 20 支并发 `PUT /api/data/update` ⇒ 落盘 1 处、丢 19 处，
#: 全部 200；50 支时另有 3 支 500（读侧撞 Windows 的瞬时拒绝访问）；并发 `DELETE` 20 支
#: ⇒ 只删掉 1 条，丢 19 次删除；备份索引 20 次创建 ⇒ 索引 1 行、盘上 20 份文件，
#: 那 19 份对 `list` / `restore` / `delete` / `clean_old_backups` 全部不可见。
#:
#: t453：这些锁以前只是 `threading.RLock`，多 worker 部署（uvicorn --workers>1 /
#: gunicorn）下每个进程各有一把，跨进程照样丢更新。现在每把锁额外持有一个**操作系统
#: 文件锁**（POSIX 用 `fcntl.flock`，Windows 用 `msvcrt.locking` 的 1 字节区间锁），
#: 锁文件是数据文件同目录的 `<path>.lock`。flock / 字节区间锁都随进程退出（含
#: kill -9）由内核释放，所以崩溃的持锁者不会把后来者永久挡住。
_PATH_LOCKS: Dict[str, "_PathLock"] = {}
_PATH_LOCKS_REGISTRY = threading.Lock()

#: 锁文件后缀。锁文件**不落在数据目录**里，而是集中在系统临时目录下
#: `augmentor-path-locks/`，文件名是规范化路径的 SHA-256（见 `_lock_file_for`）。
#: 取舍：同目录 `<path>.lock` 更直观，但只读面（列备份、读依赖图）会对「本不该存在
#: 的目录」取锁，于是凭空建出目录/文件，违反 A307 / l249 的只读承诺；集中放置让数据
#: 目录的枚举与只读语义一字不动（全量实测见 t453 note）。
LOCK_SUFFIX = ".lock"

#: 争用时轮询的间隔。只在真的撞锁时才付；单 writer 的空闲路径是一次
#: `open` + 一次非阻塞 `flock`/`locking`，不 sleep。
LOCK_POLL_INTERVAL = 0.02

#: `RLock` 的真实类型（`threading.RLock` 是工厂函数）。继承它而不是包一层，
#: 是为了让既有调用方/尺子看到的仍是 `isinstance(lock, type(threading.RLock()))`，
#: 同时拿到 `acquire(blocking, timeout)` / `_is_owned` 这些原生语义。
_RLOCK_TYPE = type(threading.RLock())

#: 平台判据。写成模块常量而不是每次读 `os.name`：测试可以在 Windows 上用假的
#: `fcntl` 模块覆盖 POSIX 那一支（反之亦然），两条分支都留下真实读数。
_IS_WINDOWS = os.name == "nt"


def _ensure_lock_file_byte(fd: int) -> None:
    """Windows 的字节区间锁需要文件里真的有那一字节

    `msvcrt.locking` 锁的是「当前位置起的 n 字节」区间，区间越过 EOF 在部分
    Windows 版本上直接报错；先补一个字节，之后的加锁总是锁同一字节。

    ⚠️ t583：这里的「先看 size==0 再写」是 check-then-act。两个进程**首次**
    打开同一只空锁文件时：等待者读到 0，持有者补上字节并对它上了 msvcrt 字节锁，
    等待者随后那次 `os.write` 就撞上强制锁 ⇒ `PermissionError`，进程当场崩，
    而不是排队等锁（全量下偶发失败的真因）。写失败时再读一次 size：已经有字节
    就说明是「别人补好了并锁住」，放过；仍为空才是真的权限问题，原样上抛。
    """
    if _IS_WINDOWS and os.fstat(fd).st_size == 0:
        try:
            os.write(fd, b"\0")
        except PermissionError:
            if os.fstat(fd).st_size == 0:
                raise


def _lock_file_for(key: str) -> str:
    """规范化路径 → 锁文件路径

    同机所有进程用同一个系统临时目录，因此同一份数据文件在任一 worker 里都落到
    同一个锁文件上。哈希而不是路径拼接：数据目录里不会多出任何东西，长路径也不会
    撞上 Windows 的 260 字符上限。

    Args:
        key: `normcase(abspath(...))` 之后的路径

    Returns:
        锁文件的绝对路径（目录可能尚不存在，取锁时才建）
    """
    digest = hashlib.sha256(key.encode("utf-8")).hexdigest()
    return os.path.join(
        tempfile.gettempdir(), "augmentor-path-locks", digest + LOCK_SUFFIX
    )


def _open_lock_file(lock_path: str) -> int:
    """打开（必要时创建）锁文件，返回 fd

    Args:
        lock_path: `<数据文件>.lock` 的绝对路径

    Returns:
        已打开的 fd（调用方负责关闭）
    """
    parent = os.path.dirname(lock_path)
    if parent:
        os.makedirs(parent, exist_ok=True)
    fd = os.open(lock_path, os.O_RDWR | os.O_CREAT, 0o600)
    _ensure_lock_file_byte(fd)
    return fd


def _try_lock_fd(fd: int) -> bool:
    """非阻塞地尝试取排他锁

    Args:
        fd: 锁文件 fd

    Returns:
        取到返回 True；被别人持有返回 False
    """
    if _IS_WINDOWS:
        import msvcrt

        os.lseek(fd, 0, os.SEEK_SET)
        try:
            msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)
            return True
        except OSError:
            return False

    import fcntl

    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except OSError as exc:
        if exc.errno in (errno.EAGAIN, errno.EACCES):
            return False
        raise


def _acquire_file_lock(lock_path: str, blocking: bool, timeout: float) -> Optional[int]:
    """取锁文件的排他锁，语义对齐 `threading.Lock.acquire`

    Args:
        lock_path: 锁文件路径
        blocking: False 时只试一次
        timeout: 秒；负数表示无限等

    Returns:
        成功返回 fd；失败返回 None（fd 已关闭）
    """
    fd = _open_lock_file(lock_path)
    try:
        if not blocking:
            if _try_lock_fd(fd):
                return fd
        else:
            deadline = (
                time.monotonic() + timeout
                if timeout is not None and timeout >= 0
                else None
            )
            while True:
                if _try_lock_fd(fd):
                    return fd
                if deadline is not None and time.monotonic() >= deadline:
                    break
                time.sleep(LOCK_POLL_INTERVAL)
    except BaseException:
        # 加锁本身出错（不是「被别人持有」）时也要把 fd 关掉，再原样上抛。
        os.close(fd)
        raise
    os.close(fd)
    return None


def _release_file_lock(fd: int) -> None:
    """释放并关闭锁文件 fd

    关闭写在 `except` / `else` 两支而不是 `finally`：`finally` 里的裸清理步会在
    解锁自身失败时把那次失败顶替成「关闭失败」（A378 那一族，l281 有全仓尺子）。

    Args:
        fd: `_acquire_file_lock` 返回的 fd
    """
    try:
        if _IS_WINDOWS:
            import msvcrt

            os.lseek(fd, 0, os.SEEK_SET)
            msvcrt.locking(fd, msvcrt.LK_UNLCK, 1)
        else:
            import fcntl

            fcntl.flock(fd, fcntl.LOCK_UN)
    except BaseException:
        os.close(fd)
        raise
    else:
        os.close(fd)


class _PathLock(_RLOCK_TYPE):
    """一把按路径的锁：进程内可重入 + 跨进程文件锁

    进程内那层仍是 `RLock`（重入的理由见 `path_lock`）。文件锁只在**最外层**
    取一次：同一线程重入时深度 > 0，直接跳过文件锁，否则 flock / msvcrt 会把
    同一进程的第二次加锁当成另一个持有者而自锁死。
    """

    def __init__(self, lock_path: str):
        super().__init__()
        self._lock_path = lock_path
        #: 每线程的 {depth, fd}：文件锁由最外层那次持有，也由它释放。
        self._state = threading.local()

    def __enter__(self):
        # 必须显式走 Python 层：`_thread.RLock` 的 C 实现 __enter__ 会直接调 C 的
        # acquire，绕过子类覆盖的 acquire ⇒ 文件锁根本不会取（t453 实测：两进程
        # 都进 `with path_lock(...)` 却互不排斥）。
        self.acquire()
        return self

    def __exit__(self, exc_type, exc_value, traceback):
        self.release()
        return False

    def acquire(self, blocking: bool = True, timeout: float = -1) -> bool:
        if not super().acquire(blocking=blocking, timeout=timeout):
            return False
        depth = getattr(self._state, "depth", 0)
        if depth == 0:
            try:
                fd = _acquire_file_lock(self._lock_path, blocking, timeout)
            except BaseException:
                # 文件锁这一层抛了（不是「没取到」，而是真的出错），进程内那层
                # 也必须退回去，否则这把 RLock 会永远停在本线程手里。
                super().release()
                raise
            if fd is None:
                super().release()
                return False
            self._state.fd = fd
        self._state.depth = depth + 1
        return True

    def release(self) -> None:
        depth = getattr(self._state, "depth", 0)
        if depth:
            if depth == 1:
                fd = self._state.fd
                self._state.fd = None
                self._state.depth = 0
                try:
                    _release_file_lock(fd)
                except BaseException:
                    super().release()
                    raise
            else:
                self._state.depth = depth - 1
        super().release()


#: 锁表键数上限。表本身按路径**单调增长**、没有任何东西会把它缩小，而它的键来自
#: 请求方能点名的数据集文件名 ⇒ 「碰过的文件数量是有界的」这句话在这仓里没有 enforce
#: 它的那段代码（实测 `Temp/probe_l283_locks.py`：20 000 个不同路径登记 **6.25 MB**、
#: 每格约 312 B，且把路径对象全部丢弃、文件也不存在之后，一格都不退）。
#: 与 `api/middleware/rate_limit.py` 的 `DEFAULT_MAX_KEYS` 同一取向：封顶而不是回收。
#: 为什么不回收： eviction 必须在「取出锁」与「拿到锁」之间开窗，那正是丢更新那一族的
#: 形状 —— A 线程刚取到锁对象还没进 `with`，B 线程把这一格删掉，C 线程给同一路径建出
#: 第二把锁，两边并发写同一份文件而两边都回 `success: true`。宁可超限之后所有路径共用
#: 一把锁（只会多串行化，永远不会少），也不留这种窗。
MAX_PATH_LOCKS = 10000

#: 超限之后的共用锁。它是**更严格**而不是更宽松：拿到它的两个不同文件会被串行化，
#: 而串行化永远不会造成丢更新。锁文件同样放在系统临时目录（跨进程同机共享），
#: 不落在任何数据目录里。
_SPILL_LOCK = _PathLock(_lock_file_for("<path-lock-spill>"))


def path_lock(file_path: Any) -> "_PathLock":
    r"""取（并记住）`file_path` 这一把锁 —— 同一个文件路径的读-改-写共用一把

    为什么可重入：锁按路径建键之后，「外层罩住整段读-改-写」与「内层
    那个读写同一份文件的辅助方法自保」会**套在同一把锁上**（`version_control._load_index`
    被 `create_version` 在锁内调用就是这一形）。普通锁同线程重入会当场自锁死，可重入锁
    让两处各自成立、合起来仍然是一趟。

    t453 起它同时是**跨进程**的：最外层取锁时在一个集中的锁文件（系统临时目录
    下 `augmentor-path-locks/<sha256(规范化路径)>.lock`）上取操作系统文件锁
    （POSIX `fcntl.flock` / Windows `msvcrt.locking`），多 worker 部署共享同一把锁。
    文件锁随进程退出由内核释放，持锁进程被 kill 也不会留下死锁。

    键取 `normcase(abspath(...))`：同一份文件被写成相对与绝对两种形状时必须是同一把锁，
    否则锁就只是装饰。Windows 上 `normcase` 顺带折叠大小写（盘符路径本就不区分大小写）。

    锁表按路径单调增长、**不回收**，因此有一条硬上限 `MAX_PATH_LOCKS`（理由与实测见
    那一格的注释）：一个进程碰过的文件数量在正常使用里是有界的（数据集名、备份索引、
    版本目录），但键来自请求方能点名的文件名，所以「有界」必须由代码 enforce 而不是
    靠假设。上限之内同一个路径永远是同一把锁（`is` 相同），超限之后新路径共用一把
    spill 锁（它的锁文件在系统临时目录，同样跨进程）—— 那只会多串行化，永远不会放宽。

    Args:
        file_path: 目标文件路径（`str` 或 `Path`）

    Returns:
        该路径专属的 `_PathLock`（是 `threading.RLock` 的子类，API 兼容）
    """
    key = os.path.normcase(os.path.abspath(str(file_path)))
    with _PATH_LOCKS_REGISTRY:
        lock = _PATH_LOCKS.get(key)
        if lock is None:
            if len(_PATH_LOCKS) >= MAX_PATH_LOCKS:
                return _SPILL_LOCK
            lock = _PathLock(_lock_file_for(key))
            _PATH_LOCKS[key] = lock
        return lock
