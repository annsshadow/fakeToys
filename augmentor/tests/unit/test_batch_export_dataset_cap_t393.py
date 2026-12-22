# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t393 守卫：/api/export/batch 的 `datasets` 数量上限（对齐 A402）

**这一轮收的是哪一格**：t390 round6 审计发现的 S 级可证伪缺陷——
`/api/export/batch` 的 `datasets` 只做类型标注、无长度约束，而端点逐个
`load_items(path)` 把整份文件读进内存。这是「小请求体大内存」形态：请求体
只是路径字符串映射，很便宜，但每个条目都要真读一份文件。A402 已给 merge /
aggregate 上了 100 上限，这一格漏了。

**改法**：`MAX_BATCH_EXPORT_DATASETS = 100`，校验**前置于** `load_items` 循环，
超出即 400 拒（不是截断：截断会静默改变语义——「我送了 200 份，你只导了 100
份」而客户端毫不知情，且盘面上根本点不出哪些没导）。

**这一把尺为什么这样摆**：

1. **超限必须是 400 且一格文件都没读**：本守卫用 monkeypatch 把
   `api.routes.export.load_items` 换成探针，断言超限请求**一次都没调到它**。
   这就是可证伪点——把上限判据去掉，101 路径的请求就会进循环读第一份文件，
   探针立即记到调用、用例变红。单纯断言 400 不够：那可能来自后面的读文件失败。
2. **恰好上限之内必须照旧**：100 路径正常 200（上限不是「把端点关掉」）。
3. **边界是闭区间**：恰好 `MAX` 通过、`MAX+1` 拒。

**为什么零 parametrize**：l97 / l98 把全仓 parametrize 三面冻成现量数，本守卫
走类内独立用例，两支普查尺子一格未动。

跑法：`python -m pytest tests/unit/test_batch_export_dataset_cap_t393.py -q --no-cov`
"""
import json

import pytest


def _write_json(path, payload):
    """写一份 JSON 数据集

    Args:
        path: 目标路径
        payload: 要写的内容

    Returns:
        目标路径
    """
    path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
    return path


@pytest.fixture
def client():
    """一个对着临时数据根的 TestClient

    Returns:
        TestClient 实例
    """
    from fastapi.testclient import TestClient

    from api.main import app

    return TestClient(app)


class TestBatchExportDatasetCap:
    """① 请求侧：batch 的 datasets 数量有上限，超出即 400 拒且未读文件"""

    def test_over_cap_returns_400_without_reading_any_file(self, client,
                                                            tmp_path,
                                                            monkeypatch):
        """MAX+1 路径 ⇒ 400，且 load_items 一次都没被调用（可证伪点）"""
        import api.routes.export as export_mod
        from api.routes.export import MAX_BATCH_EXPORT_DATASETS

        read_calls = []

        def spy_load_items(path):
            """探针：记录每一次真实读文件"""
            read_calls.append(path)
            return []

        monkeypatch.setattr(export_mod, "load_items", spy_load_items)

        datasets = {}
        for i in range(MAX_BATCH_EXPORT_DATASETS + 1):
            datasets["d%d" % i] = str(tmp_path / ("in%d.json" % i))

        response = client.post("/api/export/batch", json={
            "datasets": datasets,
            "output_dir": str(tmp_path / "out"),
        })

        assert response.status_code == 400, response.text
        detail = response.json()["detail"]
        assert str(MAX_BATCH_EXPORT_DATASETS) in detail, detail
        assert str(MAX_BATCH_EXPORT_DATASETS + 1) in detail, detail
        assert read_calls == [], "超限请求仍然读了文件：%r" % (read_calls[:3],)

    def test_exactly_at_cap_still_exports(self, client, tmp_path):
        """恰好 MAX 路径 ⇒ 200（上限不是把端点关掉）"""
        from api.routes.export import MAX_BATCH_EXPORT_DATASETS

        datasets = {}
        for i in range(MAX_BATCH_EXPORT_DATASETS):
            path = _write_json(
                tmp_path / ("in%d.json" % i),
                [{"instruction": "x%d" % i, "input": "", "output": "o"}],
            )
            datasets["d%d" % i] = str(path)

        response = client.post("/api/export/batch", json={
            "datasets": datasets,
            "output_dir": str(tmp_path / "out"),
            "formats": ["json"],
        })

        assert response.status_code == 200, response.text
        payload = response.json()
        assert payload["success"] is True
        assert len(payload["results"]) == MAX_BATCH_EXPORT_DATASETS
