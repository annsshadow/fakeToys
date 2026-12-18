# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t419：`translate` 就地落盘是读改写，必须与 update 共用 `path_lock`

**缺陷（t390 round6 审计 §3）**：`POST /api/dataset/translate` 在 `output_file` 与
`input_file` 是同一份文件时，读（`read_json_file`）在锁外、写（`atomic_write_json`）
也在锁外；另一个请求持锁改完同一条目之后，翻译线程拿旧快照整份覆盖，改动就丢了。
两个请求都回 200，盘上却少了一次写。

**怎么把竞态变成确定的**：假后端的 `generate` 一进入就举手并阻塞，翻译线程因此
停在「已读完、还没写」的窗口里。主线程这时发一个持锁的 update/delete，等它 200，
再放行翻译。修复前盘上读到的是旧快照的译文；修复后就地写改为锁内按内容合并，
被并发改过的条目保留当前值、没变的条目换成译文。
"""

import json
import pathlib
import threading
from types import SimpleNamespace

import pytest

from augmentor import load_config

AI_DIR = pathlib.Path(__file__).resolve().parents[2]

#: 三条中文语料；内容互不相同，按内容合并时才能逐条对上
ITEMS = [{"instruction": f"原文{i}", "output": f"答{i}"} for i in range(3)]


class GatedBackend:
    """`generate` 进入后举手并等放行；每次调用计数"""

    def __init__(self):
        self.entered = threading.Event()
        self.release = threading.Event()
        self.calls = 0

    def generate(self, prompt: str) -> str:
        self.calls += 1
        self.entered.set()
        if not self.release.wait(timeout=10):
            raise AssertionError("翻译窗口 10 秒内没有被放行，测试自己先超时")
        return "译文"


@pytest.fixture
def http(tmp_path, monkeypatch):
    """数据根 = `tmp_path/ds`（内含一份数据集 JSON），管道用替身，后端由各用例给"""
    root = tmp_path / "ds"
    root.mkdir()
    (root / "p.json").write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(root))
    monkeypatch.chdir(tmp_path)

    import api.deps as deps
    from api.main import app
    from fastapi.testclient import TestClient

    def build(backend):
        config = load_config(str(AI_DIR / "config.yaml"))
        config.versioning.storage_dir = str(tmp_path / "versions")
        config.multilingual.enabled = True
        stub = SimpleNamespace(config=config, model_backend=backend)
        monkeypatch.setattr(deps, "_pipeline", stub)
        return TestClient(app)

    def landed(name="p.json"):
        return json.loads((root / name).read_text(encoding="utf-8"))

    return SimpleNamespace(build=build, landed=landed, root=root)


def _translate_while(http, backend, concurrent_request):
    """在翻译窗口内执行 `concurrent_request(client)`，再收尾翻译请求

    Args:
        http: 本文件的 fixture
        backend: `GatedBackend`
        concurrent_request: 接收一支独立 client、返回响应的函数

    Returns:
        (翻译响应, 并发请求响应)
    """
    translate_client = http.build(backend)
    other_client = http.build(backend)
    result = {}

    def run_translate():
        result["resp"] = translate_client.post(
            "/api/dataset/translate",
            json={"input_file": "p.json", "output_file": "p.json"},
        )

    worker = threading.Thread(target=run_translate, daemon=True)
    worker.start()
    assert backend.entered.wait(timeout=10), "翻译没有进入模型窗口"
    concurrent = concurrent_request(other_client)
    backend.release.set()
    worker.join(timeout=15)
    assert not worker.is_alive(), "翻译线程没有在放行后结束"
    return result["resp"], concurrent


def test_a_concurrent_update_is_not_overwritten_by_the_inplace_translate(http):
    """并发 update 的那一条必须留在盘上，其余条目照常翻译"""
    backend = GatedBackend()

    def update(client):
        return client.put(
            "/api/data/update/p.json",
            params={"index": 0},
            json={"instruction": "并发改写的条目", "output": "并发答案"},
        )

    translated, updated = _translate_while(http, backend, update)
    assert updated.status_code == 200, updated.text
    assert translated.status_code == 200, translated.text

    on_disk = http.landed()
    assert on_disk[0] == {"instruction": "并发改写的条目", "output": "并发答案"}, (
        "并发 update 的改动被 translate 的整份旧快照覆盖（丢失更新）"
    )
    assert [item["instruction"] for item in on_disk[1:]] == ["译文", "译文"]


def test_a_concurrent_delete_is_not_resurrected_by_the_inplace_translate(http):
    """并发 delete 掉的那一条不许被旧快照写回来，剩下的照常翻译"""
    backend = GatedBackend()

    def delete(client):
        return client.delete("/api/data/delete/p.json", params={"index": 0})

    translated, deleted = _translate_while(http, backend, delete)
    assert deleted.status_code == 200, deleted.text
    assert translated.status_code == 200, translated.text

    on_disk = http.landed()
    assert [item["output"] for item in on_disk] == ["答1", "答2"], (
        "被并发删除的条目又从 translate 的旧快照里回来了"
    )
    assert [item["instruction"] for item in on_disk] == ["译文", "译文"]
