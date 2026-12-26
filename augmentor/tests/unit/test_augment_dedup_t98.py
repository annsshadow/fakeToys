# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t98：同一输入的并发增强只真正跑一次（`_run_deduped`），不同输入不受影响。

来源是 t90 的实测：task_id 只由输入路径派生，两个并发请求各自把模型再打一遍
（12 次调用而非 6 次）。这里用可计数的假执行钉住四条：
同参数只跑一次且产物一致、不同参数各跑一次、不同 task_id 仍然并行、
先到者失败或产物不全时后到者自己跑。
"""

import threading
import time
from pathlib import Path

import pytest

from api.routes.augment import _INFLIGHT, _INFLIGHT_LOCK, _run_deduped


@pytest.fixture(autouse=True)
def _clean_inflight():
    """每个用例前后都清掉进程内占位表，免得上一个用例的残留干扰。"""
    with _INFLIGHT_LOCK:
        _INFLIGHT.clear()
    yield
    with _INFLIGHT_LOCK:
        _INFLIGHT.clear()


class FakeModelRun:
    """记录调用次数与时间窗；每跑一次写一份产物并返回报告。"""

    def __init__(self, delay: float = 0.25, fail_first: bool = False, failed_items: int = 0):
        self.delay = delay
        self.fail_first = fail_first
        self.failed_items = failed_items
        self.calls = 0
        self.spans = []
        self._lock = threading.Lock()

    def __call__(self, output_path) -> dict:
        with self._lock:
            self.calls += 1
            n = self.calls
        if self.fail_first and n == 1:
            raise RuntimeError("先到者失败")
        start = time.monotonic()
        time.sleep(self.delay)
        Path(output_path).write_text(f'{{"run": {n}}}', encoding="utf-8")
        with self._lock:
            self.spans.append((start, time.monotonic()))
        return {
            "task_id": "tid",
            "output_file": str(output_path),
            "failed_items": self.failed_items,
        }


def _start(target, *args) -> threading.Thread:
    thread = threading.Thread(target=target, args=args)
    thread.start()
    return thread


def test_same_input_concurrent_calls_model_once(tmp_path):
    fake = FakeModelRun()
    first, second = tmp_path / "first.json", tmp_path / "second.json"
    results = {}

    def worker(name, path):
        results[name] = _run_deduped("tid", ("q",), str(path), lambda: fake(path))

    leader = _start(worker, "leader", first)
    time.sleep(0.05)
    waiter = _start(worker, "waiter", second)
    leader.join(5)
    waiter.join(5)

    assert fake.calls == 1
    assert first.read_text(encoding="utf-8") == second.read_text(encoding="utf-8")
    assert results["leader"]["output_file"] == str(first)
    assert results["waiter"]["output_file"] == str(second)


def test_different_options_run_separately(tmp_path):
    fake = FakeModelRun(delay=0.05)
    a, b = tmp_path / "a.json", tmp_path / "b.json"

    def worker(options, path):
        _run_deduped("tid", options, str(path), lambda: fake(path))

    one = _start(worker, ("q",), a)
    time.sleep(0.03)
    two = _start(worker, ("q", "different"), b)
    one.join(5)
    two.join(5)

    assert fake.calls == 2


def test_different_inputs_still_run_in_parallel(tmp_path):
    fake = FakeModelRun(delay=0.3)
    a, b = tmp_path / "a.json", tmp_path / "b.json"

    def worker(task_id, path):
        _run_deduped(task_id, ("q",), str(path), lambda: fake(path))

    one = _start(worker, "tid-a", a)
    two = _start(worker, "tid-b", b)
    one.join(5)
    two.join(5)

    (s1, e1), (s2, e2) = sorted(fake.spans)
    assert s2 < e1, "不同输入的两段执行必须重叠（没有被去重串行化）"


def test_leader_failure_falls_back_to_own_run(tmp_path):
    fake = FakeModelRun(delay=0.05, fail_first=True)
    first, second = tmp_path / "first.json", tmp_path / "second.json"
    errors = []

    def worker(path):
        try:
            _run_deduped("tid", ("q",), str(path), lambda: fake(path))
        except RuntimeError as exc:
            errors.append(exc)

    leader = _start(worker, first)
    time.sleep(0.02)
    waiter = _start(worker, second)
    leader.join(5)
    waiter.join(5)

    assert len(errors) == 1
    assert fake.calls == 2
    assert second.exists()


def test_leader_with_failed_items_is_not_reused(tmp_path):
    fake = FakeModelRun(delay=0.05, failed_items=2)
    first, second = tmp_path / "first.json", tmp_path / "second.json"

    def worker(path):
        _run_deduped("tid", ("q",), str(path), lambda: fake(path))

    leader = _start(worker, first)
    time.sleep(0.02)
    waiter = _start(worker, second)
    leader.join(5)
    waiter.join(5)

    assert fake.calls == 2


def test_same_output_path_needs_no_copy(tmp_path):
    fake = FakeModelRun(delay=0.1)
    target = tmp_path / "same.json"
    results = []

    def worker():
        results.append(_run_deduped("tid", ("q",), str(target), lambda: fake(target)))

    leader = _start(worker)
    time.sleep(0.02)
    waiter = _start(worker)
    leader.join(5)
    waiter.join(5)

    assert fake.calls == 1
    assert [r["output_file"] for r in results] == [str(target), str(target)]


def test_missing_leader_output_makes_waiter_run(tmp_path):
    fake = FakeModelRun(delay=0.1)
    first, second = tmp_path / "first.json", tmp_path / "second.json"
    results = []

    def leader_run():
        report = fake(first)
        first.unlink()  # 先到者产物在完成前消失
        return report

    def waiter_run():
        report = fake(second)
        results.append(report)
        return report

    leader = _start(lambda: _run_deduped("tid", ("q",), str(first), leader_run))
    time.sleep(0.02)
    waiter = _start(lambda: _run_deduped("tid", ("q",), str(second), waiter_run))
    leader.join(5)
    waiter.join(5)

    assert fake.calls == 2
    assert results and results[0]["output_file"] == str(second)
    assert second.exists()


def test_hung_leader_does_not_block_waiter_forever(tmp_path, monkeypatch):
    """t108 + PR #453 review：先到者卡死时先请求中止，再取得独占权自跑"""
    import api.routes.augment as augment_module

    monkeypatch.setattr(augment_module, "_INFLIGHT_WAIT_SECONDS", 0.2)
    monkeypatch.setattr(augment_module, "_INFLIGHT_CANCEL_GRACE_SECONDS", 1.0)
    release = threading.Event()
    errors = []

    def hung_run():  # 先到者：在 release 之前永不返回
        release.wait(5)
        return {"task_id": "tid", "output_file": "", "failed_items": 0}

    target = tmp_path / "second.json"
    results = []

    def waiter_run():
        target.write_text("{}", encoding="utf-8")
        results.append({"task_id": "tid", "output_file": str(target), "failed_items": 0})
        return results[-1]

    leader = _start(lambda: _run_deduped("tid", ("q",), str(tmp_path / "first.json"), hung_run))
    time.sleep(0.02)
    def guarded_waiter():
        try:
            return _run_deduped("tid", ("q",), str(target), waiter_run)
        except BaseException as exc:
            errors.append(exc)

    waiter = _start(guarded_waiter)
    waiter.join(2)
    rejected = bool(errors) or waiter.is_alive()
    release.set()
    leader.join(5)
    waiter.join(5)

    assert rejected, "先到者未停止时，后到者不得与旧任务并发重跑"
    assert errors and "still running" in str(errors[0])
    assert not results, "旧任务未退出时不得产生第二次执行"


def test_timeout_never_runs_two_tasks_concurrently(tmp_path, monkeypatch):
    """PR #453 review：超时后必须等旧任务退出，不能与同一 task_id 并发重跑"""
    import api.routes.augment as augment_module

    monkeypatch.setattr(augment_module, "_INFLIGHT_WAIT_SECONDS", 0.05)
    monkeypatch.setattr(augment_module, "_INFLIGHT_CANCEL_GRACE_SECONDS", 0.5)
    release = threading.Event()
    active = []
    max_active = []
    lock = threading.Lock()
    errors = []

    def tracked_run(stop_event):
        with lock:
            active.append(1)
            max_active.append(len(active))
        stop_event.wait(3)
        with lock:
            active.pop()
        return {"task_id": "tid", "output_file": "", "failed_items": 0}

    def run_guarded(fn):
        try:
            return fn()
        except BaseException as exc:
            errors.append(exc)

    leader = _start(lambda: run_guarded(lambda: _run_deduped("tid", ("q",), str(tmp_path / "first.json"), lambda: tracked_run(release))))
    time.sleep(0.02)
    waiter = _start(lambda: run_guarded(lambda: _run_deduped("tid", ("q",), str(tmp_path / "second.json"), lambda: tracked_run(threading.Event()))))
    waiter.join(2)
    assert not waiter.is_alive(), "旧任务未退出时后到者应立刻拒绝，而不是挂住或并发重跑"
    release.set()
    leader.join(5)
    waiter.join(5)
    assert max(max_active) == 1, "同一 task_id 不得有两个并发执行"
    assert errors and "still running" in str(errors[0])


def test_timeout_reruns_only_after_old_task_exits(tmp_path, monkeypatch):
    """PR #453 review：旧任务在取消宽限期内退出后，后到者接管独占执行权并自跑"""
    import api.routes.augment as augment_module

    monkeypatch.setattr(augment_module, "_INFLIGHT_WAIT_SECONDS", 0.05)
    monkeypatch.setattr(augment_module, "_INFLIGHT_CANCEL_GRACE_SECONDS", 2.0)
    release = threading.Event()
    cancel_seen = threading.Event()
    errors = []
    runs = []

    def leader_run():
        while not release.wait(0.05):
            current = _INFLIGHT.get("tid")
            if current is not None and current.cancel_requested:
                cancel_seen.set()
                break
        return {"task_id": "tid", "output_file": "", "failed_items": 0}

    def waiter_run():
        runs.append(1)
        return {"task_id": "tid", "output_file": str(target), "failed_items": 0}

    target = tmp_path / "second.json"
    leader = _start(lambda: _run_deduped("tid", ("q",), str(tmp_path / "first.json"), leader_run))
    time.sleep(0.02)
    def guarded_waiter():
        try:
            return _run_deduped("tid", ("q",), str(target), waiter_run)
        except BaseException as exc:
            errors.append(exc)

    waiter = _start(guarded_waiter)
    cancel_seen.wait(1.0)
    waiter.join(1.0)
    assert cancel_seen.is_set(), "超时后应先请求取消旧任务"
    leader.join(3)
    waiter.join(3)
    assert not waiter.is_alive(), "旧任务退出后后到者应取得独占权并完成"
    assert len(runs) == 1, "后到者应自跑恰好一次"
    assert not errors, f"旧任务退出后重跑不应失败：{errors}"


def test_copy_failure_falls_back_to_own_run_and_leaves_no_partial(tmp_path, monkeypatch):
    """t108：复用产物的拷贝失败 ⇒ 回退到自己跑，且目标路径不得留下半份文件"""
    import api.routes.augment as augment_module

    first, second = tmp_path / "first.json", tmp_path / "second.json"
    fake = FakeModelRun(delay=0.1)
    results = []

    def broken_copyfile(src, dst):
        Path(dst).write_text("半份", encoding="utf-8")  # 模拟拷到一半失败
        raise OSError("磁盘满")

    def waiter_run():
        results.append(_run_deduped("tid", ("q",), str(second), lambda: fake(second)))

    leader = _start(lambda: _run_deduped("tid", ("q",), str(first), lambda: fake(first)))
    time.sleep(0.02)
    monkeypatch.setattr(augment_module.shutil, "copyfile", broken_copyfile)
    waiter = _start(waiter_run)
    leader.join(5)
    waiter.join(5)

    assert results, "拷贝失败后必须回退到自己跑，而不是把异常丢给调用方"
    assert results[0]["output_file"] == str(second)
    assert second.read_text(encoding="utf-8") == '{"run": 2}', "目标路径不得留下半份拷贝"
