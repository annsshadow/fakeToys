# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t453：`path_lock` 跨进程互斥的守卫

存在理由：L273 的锁一直是 `threading.RLock`，只在**一个进程内**成立。多 worker
部署（`uvicorn --workers>1` / `gunicorn`）下每个 worker 各有一把锁，两个 worker
同时读-改-写同一份数据集仍然会互相覆盖，而且两边都回 `success: true`。本文件钉住
三件事：

1. **两进程**真实并发 50 轮不丢更新（旧实现必红：进程内锁对另一个进程不可见）；
2. 持锁进程被 kill 之后，锁由内核释放，后来者能在超时内拿到，不永久阻塞；
3. 锁文件 `<path>.lock` 不会被数据目录枚举当成数据文件。
"""

import asyncio
import errno
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import pytest

AUGMENTOR_DIR = Path(__file__).resolve().parents[2]

#: 两进程并发写者：每轮在锁内「读整份 → 停一下 → 追加 → 写回」。
#: 停一下是窗口放大器：没有跨进程互斥时两个进程必然读到同一份旧快照。
WRITER = r"""
import json, sys, time
sys.path.insert(0, sys.argv[1])
from augmentor.atomic_write import atomic_write_json, path_lock

target, tag, rounds = sys.argv[2], sys.argv[3], int(sys.argv[4])
for i in range(rounds):
    with path_lock(target):
        with open(target, encoding="utf-8") as fh:
            data = json.load(fh)
        time.sleep(0.02)
        data.append(f"{tag}-{i}")
        atomic_write_json(target, data)
"""

#: 持锁不放的进程：拿到锁、写下 ready、然后睡到被 kill。
HOLDER = r"""
import sys, time
sys.path.insert(0, sys.argv[1])
from augmentor.atomic_write import path_lock

target, ready = sys.argv[2], sys.argv[3]
with path_lock(target):
    with open(ready, "w", encoding="utf-8") as fh:
        fh.write("ready")
    time.sleep(120)
"""

#: 等待者：带超时地取锁，把成败写进退出码（0 成功 / 1 超时）。
WAITER = r"""
import sys
sys.path.insert(0, sys.argv[1])
from augmentor.atomic_write import path_lock

lock = path_lock(sys.argv[2])
ok = lock.acquire(timeout=float(sys.argv[3]))
if ok:
    lock.release()
sys.exit(0 if ok else 1)
"""


def _spawn(code: str, *args: str):
    """起一个跑内嵌脚本的子进程

    （返回注解故意留空：l105 的 grep 尺子按文本找子进程入口，注解会被它当成
    调用点而与 AST 对不上。）

    Args:
        code: 脚本源码
        *args: 依次接在脚本之后的位置参数

    Returns:
        已启动的进程
    """
    return subprocess.Popen(
        [sys.executable, "-c", code, str(AUGMENTOR_DIR), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )


def _wait_ready(ready: Path, proc, deadline_s: float = 20.0) -> None:
    """等到子进程写下 ready 标记（或超时/进程已退出时判红）

    Args:
        ready: 标记文件
        proc: 子进程
        deadline_s: 最长等待秒数
    """
    deadline = time.monotonic() + deadline_s
    while time.monotonic() < deadline:
        if ready.exists():
            return
        if proc.poll() is not None:
            out, err = proc.communicate()
            pytest.fail(
                f"持锁进程提前退出 rc={proc.returncode}\nstdout={out}\nstderr={err}"
            )
        time.sleep(0.02)
    proc.kill()
    pytest.fail(f"{deadline_s}s 内没等到 ready 标记：子进程没有拿到锁")


def test_two_processes_do_not_lose_updates(tmp_path):
    """两个进程各 50 轮读-改-写 ⇒ 最终 100 条，一条不丢

    这是本任务的核心判据。旧实现（纯 `threading.RLock`）在这里必红：两个进程各持
    自己那把锁，交替读同一份快照，最终只剩约 50 条。
    """
    target = tmp_path / "race.json"
    target.write_text("[]", encoding="utf-8")

    procs = [_spawn(WRITER, str(target), tag, "50") for tag in ("A", "B")]
    results = [proc.communicate(timeout=120) for proc in procs]

    for proc, (out, err) in zip(procs, results):
        assert proc.returncode == 0, (
            f"写者失败 rc={proc.returncode}\nstdout={out}\nstderr={err}"
        )

    data = json.loads(target.read_text(encoding="utf-8"))
    assert len(data) == 100, f"丢更新：期望 100 条，实得 {len(data)} 条"
    assert set(data) == {f"{tag}-{i}" for tag in ("A", "B") for i in range(50)}


def test_lock_is_mutually_exclusive_across_processes(tmp_path):
    """另一进程持锁期间，`acquire(timeout=0.3)` 必须失败；它放锁后能取到

    这条不依赖「丢更新恰好发生」的概率，直接量互斥本身。
    """
    target = tmp_path / "mutex.json"
    target.write_text("[]", encoding="utf-8")
    ready = tmp_path / "ready.flag"

    holder = _spawn(HOLDER, str(target), str(ready))
    try:
        _wait_ready(ready, holder)
        assert _spawn(WAITER, str(target), "0.3").wait(timeout=30) == 1, (
            "持锁期间不该取到锁"
        )
    finally:
        holder.kill()
        holder.communicate(timeout=30)

    assert _spawn(WAITER, str(target), "10").wait(timeout=30) == 0, (
        "持锁者已死，后来者必须能取到锁"
    )


def test_killed_lock_holder_does_not_block_forever(tmp_path):
    """kill 掉持锁进程后，锁由内核释放，后来者在超时内获得（崩溃释放）

    flock / msvcrt 字节区间锁都随进程句柄关闭而释放；若换回「进程内锁 + 从不清理的
    锁文件」那种实现，这里会超时判红而不是永久挂起（等待者自带 timeout）。
    """
    target = tmp_path / "crash.json"
    target.write_text("[]", encoding="utf-8")
    ready = tmp_path / "crash.ready"

    holder = _spawn(HOLDER, str(target), str(ready))
    try:
        _wait_ready(ready, holder)
    finally:
        holder.kill()
        holder.communicate(timeout=30)

    assert _spawn(WAITER, str(target), "10").wait(timeout=30) == 0, (
        "被 kill 的持锁者不应留下死锁"
    )


def test_lock_file_is_not_listed_as_dataset(tmp_path, monkeypatch):
    """锁文件不落进数据目录 ⇒ 枚举名单只有真数据文件，只读面也不会凭空建目录

    锁文件集中在系统临时目录（`_lock_file_for` 的哈希名）。同目录放置会让「列出
    一个不存在的备份目录」这类只读操作凭空建出目录（l249 的 A307 承诺），这也是
    选择集中放置的原因。
    """
    from api.routes import data as data_module
    from augmentor.atomic_write import path_lock

    data_dir = tmp_path / "data"
    data_dir.mkdir()
    target = data_dir / "train_data_a.json"
    target.write_text("[]", encoding="utf-8")

    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(data_dir))

    lock = path_lock(target)
    with lock:
        assert Path(lock._lock_path).exists(), "取锁时应建立 OS 锁文件"
        assert (
            Path(lock._lock_path).parent
            == Path(tempfile.gettempdir()) / "augmentor-path-locks"
        )
        assert list(data_dir.iterdir()) == [target], "数据目录里不该出现锁文件"
        listing = asyncio.run(data_module.list_data_files(all_files=True))

    names = [item["name"] for item in listing["files"]]
    assert names == ["train_data_a.json"], names


def test_nested_acquire_on_one_path_does_not_self_deadlock(tmp_path):
    """同一线程嵌套两次：最外层才取文件锁，内层只加深深度（否则自锁死）"""
    from augmentor.atomic_write import path_lock

    target = tmp_path / "nested.json"
    lock = path_lock(target)
    with lock, lock:
        assert lock._is_owned()
    assert not lock._is_owned()
    with lock:
        pass


def test_lock_acquisition_has_no_measurable_idle_cost(tmp_path):
    """单 writer 空闲路径：1000 次取/放锁不 sleep、不轮询（争用才付代价）"""
    from augmentor.atomic_write import path_lock

    lock = path_lock(tmp_path / "idle.json")
    started = time.monotonic()
    for _ in range(1000):
        with lock:
            pass
    elapsed = time.monotonic() - started
    assert elapsed < 5.0, f"空闲取锁 1000 次花了 {elapsed:.3f}s，说明走了轮询"


class _FakeFcntl:
    """假的 `fcntl`：记录 flock 操作，可按操作注入失败

    Windows 上没有真的 `fcntl`，但 POSIX 分支的代码必须被读到，否则那一支在
    本机永远是覆盖率黑洞。把它塞进 `sys.modules` 就能在任一平台上走同一段代码。
    """

    LOCK_EX = 2
    LOCK_NB = 4
    LOCK_UN = 8

    def __init__(self):
        self.calls = []
        #: 命中这个操作时抛 OSError(errno)
        self.fail_op = None
        self.errno = None

    def flock(self, fd, op):
        self.calls.append(op)
        if self.fail_op is not None and op == self.fail_op:
            raise OSError(self.errno, "fake flock failure")


def _use_posix_branch(monkeypatch):
    """让 `_try_lock_fd` / `_release_file_lock` 走 POSIX 分支（用假 fcntl）

    Args:
        monkeypatch: pytest 的 monkeypatch fixture

    Returns:
        (atomic_write 模块, 假 fcntl)
    """
    from augmentor import atomic_write as aw

    fake = _FakeFcntl()
    monkeypatch.setattr(aw, "_IS_WINDOWS", False)
    monkeypatch.setitem(sys.modules, "fcntl", fake)
    return aw, fake


def test_posix_branch_takes_and_releases_flock(tmp_path, monkeypatch):
    """非 Windows 分支：加锁用 LOCK_EX|LOCK_NB，释放用 LOCK_UN"""
    aw, fake = _use_posix_branch(monkeypatch)
    lock = aw.path_lock(tmp_path / "posix.json")
    assert lock.acquire(blocking=False)
    lock.release()
    assert fake.calls == [fake.LOCK_EX | fake.LOCK_NB, fake.LOCK_UN]


def test_posix_branch_contention_returns_false(tmp_path, monkeypatch):
    """POSIX 分支撞锁：EAGAIN 视为「被持有」而不是异常，RLock 必须退回"""
    aw, fake = _use_posix_branch(monkeypatch)
    fake.fail_op = fake.LOCK_EX | fake.LOCK_NB
    fake.errno = errno.EAGAIN
    lock = aw.path_lock(tmp_path / "busy.json")
    assert lock.acquire(blocking=False) is False
    assert not lock._is_owned()
    # 带超时：轮询到 deadline 也必须失败，而不是永远转
    assert lock.acquire(timeout=0.05) is False
    assert not lock._is_owned()


def test_posix_branch_unexpected_error_propagates_and_releases(tmp_path, monkeypatch):
    """EINVAL 这类非争用错误要原样上抛，且进程内 RLock 不能残留"""
    aw, fake = _use_posix_branch(monkeypatch)
    fake.fail_op = fake.LOCK_EX | fake.LOCK_NB
    fake.errno = errno.EINVAL
    lock = aw.path_lock(tmp_path / "boom.json")
    with pytest.raises(OSError):
        lock.acquire()
    assert not lock._is_owned(), "加锁出错时进程内 RLock 必须退出"
    fake.fail_op = None
    with lock:
        pass


def test_posix_branch_unlock_failure_still_closes(tmp_path, monkeypatch):
    """解锁失败：fd 仍要关闭，异常上抛，RLock 也要退出"""
    aw, fake = _use_posix_branch(monkeypatch)
    lock = aw.path_lock(tmp_path / "unlock.json")
    assert lock.acquire()
    fake.fail_op = fake.LOCK_UN
    fake.errno = errno.EIO
    with pytest.raises(OSError):
        lock.release()
    assert not lock._is_owned()


@pytest.mark.skipif(os.name != "nt", reason="msvcrt 只在 Windows 上存在")
def test_windows_locking_failure_returns_false(tmp_path, monkeypatch):
    """Windows 分支：msvcrt 报忙时返回 False（不是把异常漏出去）"""
    import msvcrt

    from augmentor import atomic_write as aw

    fd = aw._open_lock_file(aw._lock_file_for(str(tmp_path / "win.json")))
    try:

        def _busy(*args):
            raise OSError(errno.EACCES, "busy")

        monkeypatch.setattr(msvcrt, "locking", _busy)
        assert aw._try_lock_fd(fd) is False
    finally:
        os.close(fd)


def test_thread_contention_returns_false(tmp_path):
    """同进程另一线程持锁时，`acquire(blocking=False)` 返回 False 而不是等"""
    import threading

    from augmentor.atomic_write import path_lock

    lock = path_lock(tmp_path / "threads.json")
    result = []
    assert lock.acquire()
    try:
        worker = threading.Thread(
            target=lambda: result.append(lock.acquire(blocking=False))
        )
        worker.start()
        worker.join(timeout=10)
    finally:
        lock.release()
    assert result == [False]


def test_release_without_acquire_raises(tmp_path):
    """没持锁就 release：交给 RLock 自己报错（而不是悄悄吞掉）"""
    from augmentor.atomic_write import path_lock

    lock = path_lock(tmp_path / "never.json")
    with pytest.raises(RuntimeError):
        lock.release()


def test_open_lock_file_without_parent_dir(tmp_path, monkeypatch):
    """锁文件路径没有目录部分时不去建目录（`parent` 为空的分支）"""
    from augmentor import atomic_write as aw

    monkeypatch.chdir(tmp_path)
    fd = aw._open_lock_file("bare.lock")
    try:
        assert (tmp_path / "bare.lock").exists()
    finally:
        os.close(fd)


@pytest.mark.skipif(os.name != "nt", reason="msvcrt 只在 Windows 上存在")
def test_first_use_byte_race_does_not_crash_the_waiter(tmp_path, monkeypatch):
    """两个进程同时首次打开空锁文件：后到者补字节时撞上前者的字节锁

    旧实现 `_ensure_lock_file_byte` 是「看 size==0 再写」的 check-then-act：
    等待者读到 0 之后，持有者补上字节并把它锁住，等待者的 `os.write` 就撞上
    msvcrt 的字节区间锁 ⇒ `PermissionError`，进程直接崩而不是排队等锁。
    全量下偶发失败就是这个窗口（单跑很难撞上）。
    """
    from augmentor import atomic_write as aw

    lock_path = str(tmp_path / "first-use.lock")
    waiter_fd = os.open(lock_path, os.O_RDWR | os.O_CREAT, 0o600)  # 空文件
    reached = threading.Event()
    release = threading.Event()
    real_write = os.write

    def gated_write(fd, data):
        if fd == waiter_fd:
            reached.set()
            assert release.wait(5), "主线程没有放行"
        return real_write(fd, data)

    monkeypatch.setattr(aw.os, "write", gated_write)
    outcome = {}

    def waiter():
        try:
            aw._ensure_lock_file_byte(waiter_fd)
            outcome["ok"] = True
        except BaseException as exc:  # noqa: BLE001 - 把旧实现的崩带回主线程
            outcome["exc"] = exc

    thread = threading.Thread(target=waiter)
    thread.start()
    holder_fd = None
    try:
        assert reached.wait(5), "等待者没走到写字节那一步"
        # 此刻等待者已读过 size=0 并停在 write 前；持有者补字节并锁住它
        holder_fd = aw._open_lock_file(lock_path)
        assert aw._try_lock_fd(holder_fd), "持有者没拿到字节锁，这一臂没牙"
        release.set()
        thread.join(timeout=5)
    finally:
        release.set()
        thread.join(timeout=5)
        os.close(waiter_fd)
        if holder_fd is not None:
            aw._release_file_lock(holder_fd)

    assert "exc" not in outcome, f"等待者被字节锁撞崩了：{outcome.get('exc')!r}"
