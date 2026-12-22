# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T466：向量索引「读在写期间」的一致性。

`GET /api/dataset/vector-status` → `semantic.index_status` → `FAISSDB.load()` 读
`{collection}_meta.json` 与 `{collection}_vectors.npy`；而增强结束时的
`build_vector_index` 会 `FAISSDB.persist()` 重写同一对文件。`persist` 用的是
`open('w') + json.dump` / `np.save`（截断窗口 + 非原子），`load` 又完全不取锁 ⇒
读者会看见半份 meta（JSONDecodeError）或新 meta 配旧向量（撕裂快照）。

判据：读者要么旧完整快照、要么新完整快照，不许半读。
"""

import json
import threading

import numpy as np
import pytest

from augmentor.semantic import index_status
from augmentor.vector.faiss import FAISSDB

DIMENSION = 32
COUNT = 2000


def _seeded_db(tmp_path, collection: str) -> FAISSDB:
    db = FAISSDB(dimension=DIMENSION, collection=collection, storage_dir=str(tmp_path))
    vectors = np.random.default_rng(7).random((COUNT, DIMENSION)).astype(np.float32)
    db.add_vectors(list(vectors), [{"index": i} for i in range(COUNT)])
    db.persist()
    return db


def test_status_never_sees_a_half_written_index(tmp_path):
    """持续 persist 的同时反复读状态：不许抛异常、不许读到撕裂的条数。"""
    collection = "race"
    db = _seeded_db(tmp_path, collection)
    stop = threading.Event()

    def writer():
        while not stop.is_set():
            db.persist()

    thread = threading.Thread(target=writer, daemon=True)
    thread.start()
    try:
        # 旧实现：每读约 7 次就有一次 JSONDecodeError（仓外探针 1044 读 / 141 错）。
        # 150 次读在旧实现上几乎必红，新实现恒绿。
        for _ in range(150):
            status = index_status(
                backend="faiss", dimension=DIMENSION,
                collection=collection, storage_dir=str(tmp_path),
            )
            assert status["count"] in (0, COUNT), status["count"]
    finally:
        stop.set()
        thread.join(timeout=10)


def test_injection_without_the_read_lock_sees_a_half_file(tmp_path, monkeypatch):
    """注入反证：把读侧那把锁摘掉，并让写者停在「meta 已截断、新内容未落」的窗口里。

    证明 ① 锁确实承重；② 半份 meta 会让读者当场 JSONDecodeError，而不是静默给旧值。
    """
    import contextlib

    import augmentor.vector.faiss as faiss_mod

    collection = "injected"
    db = FAISSDB(dimension=8, collection=collection, storage_dir=str(tmp_path))
    db.add_vectors([np.ones(8, dtype=np.float32)], [{"index": 0}])
    db.persist()
    meta_path = tmp_path / f"{collection}_meta.json"

    started, release = threading.Event(), threading.Event()
    real_atomic_write = faiss_mod.atomic_write_json

    def slow_atomic_write(path, payload):
        path.write_text("", encoding="utf-8")  # open('w') 的截断窗口
        started.set()
        assert release.wait(5), "写者没有等到放行"
        real_atomic_write(path, payload)

    monkeypatch.setattr(faiss_mod, "atomic_write_json", slow_atomic_write)
    # 注入：读侧的锁变成空操作，于是它能在写者的窗口中间插进去
    monkeypatch.setattr(faiss_mod, "path_lock", lambda _path: contextlib.nullcontext())

    thread = threading.Thread(target=db.persist, daemon=True)
    thread.start()
    try:
        assert started.wait(5), "写者没有走到截断窗口"
        with pytest.raises(json.JSONDecodeError):
            index_status(
                backend="faiss", dimension=8,
                collection=collection, storage_dir=str(tmp_path),
            )
    finally:
        release.set()
        thread.join(timeout=10)
