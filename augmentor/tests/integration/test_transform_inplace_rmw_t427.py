# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t427：写盘变换端点的「就地」读-改-写也必须串行

`POST /api/dataset/{convert,merge,sample,split,aggregate,rag}` 都是「读输入 →
变换 → 整份写回」。输出路径由调用方给，且**允许与输入同一个文件**（既有的
`sample_file(input, output)` 同名覆盖用例就是这一形）。此时两个请求各自读回旧
快照、各自写回，后写的那一份会把并发的 `PUT /api/data/update` /
`DELETE /api/data/delete` 抹掉，两边却都回 200。

判据不靠 sleep 赌窗口：用钩子把变换停在「读完、还没写」的位置，再发一次持锁写。
修复前那次写会在窗口内完成，随后被旧快照覆盖；修复后它必须等到变换写完才轮到
自己。两种结果在最终落盘内容上直接分岔。
"""

import json
import threading
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

AI_DIR = Path(__file__).resolve().parent.parent.parent

ITEMS = [
    {"instruction": "第一条", "output": "答一"},
    {"instruction": "第二条", "output": "答二"},
    {"instruction": "第三条", "output": "答三"},
]

UPDATE = {"instruction": "并发改写的条目", "output": "并发答案"}


@pytest.fixture
def env(tmp_path, monkeypatch):
    """隔离 CWD、数据白名单与管道单例，并准备输入文件与两个客户端"""
    import api.deps as deps
    from api.main import app
    from augmentor import load_config

    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(tmp_path))
    monkeypatch.delenv("AUGMENTOR_API_KEY", raising=False)
    monkeypatch.chdir(tmp_path)
    config = load_config(str(AI_DIR / "config.yaml"))
    monkeypatch.setattr(
        deps, "_pipeline", SimpleNamespace(config=config, model_backend=None))

    (tmp_path / "p.json").write_text(
        json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
    (tmp_path / "train.json").write_text(
        json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")

    return SimpleNamespace(
        tmp=tmp_path,
        client=TestClient(app),
        # 并发那一支单开一个客户端：两个请求真的同时在飞，不共享连接状态。
        side_client=TestClient(app),
    )


class Gate:
    """把一次变换卡在「读完、还没写」处，放行前一直等"""

    def __init__(self):
        self.entered = threading.Event()
        self.release = threading.Event()


def _gate(monkeypatch, owner, name):
    """给 owner.name 装闸；用真函数包装，方法绑定（self）才照常生效"""
    gate = Gate()
    original = getattr(owner, name)

    def hooked(*args, **kwargs):
        gate.entered.set()
        assert gate.release.wait(10), "窗口没有被放行"
        return original(*args, **kwargs)

    monkeypatch.setattr(owner, name, hooked)
    return gate


def _interleave(env, gate, transform_call, concurrent_call):
    """在变换的窗口里插一次持锁写，返回 (变换响应, 并发响应)"""
    seen = {}

    def do_transform():
        seen["transform"] = transform_call(env.client)

    def do_concurrent():
        seen["concurrent"] = concurrent_call(env.side_client)

    transform = threading.Thread(target=do_transform)
    transform.start()
    assert gate.entered.wait(10), "变换没有进入窗口"

    concurrent = threading.Thread(target=do_concurrent)
    concurrent.start()
    # 未持锁：这本地的整份写两秒内必然完成；持锁：它此刻必然还在等。
    concurrent.join(timeout=2)
    gate.release.set()
    transform.join(10)
    concurrent.join(10)
    assert not transform.is_alive() and not concurrent.is_alive(), "有请求没有结束"
    return seen["transform"], seen["concurrent"]


def _disk(env, name="p.json"):
    return (env.tmp / name).read_text(encoding="utf-8")


def _assert_update_kept(env, transform, concurrent, path="p.json"):
    assert transform.status_code == 200, transform.text
    assert concurrent.status_code == 200, concurrent.text
    on_disk = _disk(env, path)
    assert UPDATE["instruction"] in on_disk, on_disk[:400]


def _put_update(client):
    return client.put("/api/data/update/p.json?index=0", json=UPDATE)


def test_convert_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.converter import DatasetConverter

    gate = _gate(monkeypatch, DatasetConverter, "convert")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/convert", json={
            "input_file": "p.json", "output_file": "p.json",
            "target_format": "json"}),
        _put_update,
    )
    _assert_update_kept(env, transform, concurrent)


def test_merge_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.dataset_ops import DatasetOperations

    gate = _gate(monkeypatch, DatasetOperations, "_merge_and_count")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/merge", json={
            "inputs": ["p.json"], "output_file": "p.json",
            "deduplicate": False}),
        _put_update,
    )
    _assert_update_kept(env, transform, concurrent)


def test_sample_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.dataset_ops import DatasetOperations

    gate = _gate(monkeypatch, DatasetOperations, "sample")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/sample", json={
            "input_file": "p.json", "output_file": "p.json", "size": 99}),
        _put_update,
    )
    _assert_update_kept(env, transform, concurrent)


def test_split_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.dataset_ops import DatasetOperations

    gate = _gate(monkeypatch, DatasetOperations, "split")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/split", json={
            "input_file": "train.json", "output_dir": ".",
            "train_ratio": 1.0, "val_ratio": 0.0, "test_ratio": 0.0}),
        lambda c: c.put("/api/data/update/train.json?index=0", json=UPDATE),
    )
    _assert_update_kept(env, transform, concurrent, "train.json")


def test_aggregate_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.aggregator import DataAggregator

    gate = _gate(monkeypatch, DataAggregator, "aggregate")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/aggregate", json={
            "datasets": {"a": "p.json"}, "output_file": "p.json",
            "strategy": "union"}),
        _put_update,
    )
    _assert_update_kept(env, transform, concurrent)


def test_rag_inplace_keeps_a_concurrent_update(env, monkeypatch):
    from augmentor.rag import RAGFormatter

    gate = _gate(monkeypatch, RAGFormatter, "format")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/rag", json={
            "input_file": "p.json", "output_file": "p.json"}),
        _put_update,
    )
    _assert_update_kept(env, transform, concurrent)


def test_rag_inplace_does_not_resurrect_a_concurrent_delete(env, monkeypatch):
    from augmentor.rag import RAGFormatter

    gate = _gate(monkeypatch, RAGFormatter, "format")
    transform, concurrent = _interleave(
        env, gate,
        lambda c: c.post("/api/dataset/rag", json={
            "input_file": "p.json", "output_file": "p.json"}),
        lambda c: c.delete("/api/data/delete/p.json?index=0"),
    )
    assert transform.status_code == 200, transform.text
    assert concurrent.status_code == 200, concurrent.text
    on_disk = _disk(env)
    assert ITEMS[0]["instruction"] not in on_disk, on_disk[:400]
