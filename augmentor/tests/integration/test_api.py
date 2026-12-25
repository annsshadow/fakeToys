# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""API 集成测试

验证路由注册、参数校验、错误码与核心业务流程的端到端可用性。
"""

import json
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

AI_DIR = Path(__file__).resolve().parent.parent.parent


@pytest.fixture
def pipeline(tmp_path, monkeypatch):
    """构造使用临时目录的管道实例

    Args:
        tmp_path: pytest 临时目录
        monkeypatch: 把当前目录切到 tmp_path —— 可视化/实验/断点等组件的默认输出目录是
            **相对路径**（`visualizations` / `experiments` / `checkpoints`），首次写盘按当时
            的当前目录定基。测试期把 CWD 定到临时目录，任何产品侧的相对落盘都进 tmp 而不落
            仓库根，仓库根残留守卫（conftest 的 `fail_on_repo_residue`）因此保持零白名单。

    Returns:
        AugmentorPipeline 实例
    """
    from augmentor import AugmentorPipeline, load_config
    from augmentor.checkpoint import CheckpointManager
    from augmentor.versioning import VersionManager

    monkeypatch.chdir(tmp_path)
    config = load_config(str(AI_DIR / "config.yaml"))
    config.versioning.storage_dir = str(tmp_path / "versions")

    instance = AugmentorPipeline(config)
    # 重定向到临时目录，避免污染仓库
    instance.version_manager = VersionManager(storage_dir=str(tmp_path / "versions"))
    instance.checkpoint_manager = CheckpointManager(
        checkpoint_dir=str(tmp_path / "checkpoints")
    )
    return instance


@pytest.fixture
def client(pipeline, monkeypatch):
    """构造 TestClient，并注入管道实例

    Args:
        pipeline: 管道实例
        monkeypatch: pytest fixture

    Returns:
        TestClient 实例
    """
    import api.deps as deps
    from api.main import app

    monkeypatch.setattr(deps, "_pipeline", pipeline)
    return TestClient(app)


@pytest.fixture
def data_file(sample_items):
    """在当前工作目录写入临时数据文件，返回可直接拼入 URL 的文件名。

    `/api/data/load/{filename}` 的 `{filename}` 只匹配单个路径段，且路由内部
    按 `Path(filename).resolve()`（基于进程 CWD）解析。因此不能传入绝对路径：
    在 POSIX 上绝对路径会引入额外 `/` 使路由不匹配（404 Not Found），
    而跨盘符（如 Windows 上临时目录在 C:、仓库在 D:）时也无法用相对路径表达。
    此处直接在 CWD 下建同名文件，Windows 与 POSIX 行为完全一致。

    Args:
        sample_items: 样本数据

    Yields:
        可拼入 URL 的文件名
    """
    name = "train_data_api.json"
    path = Path(name)
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(sample_items, f, ensure_ascii=False)
    try:
        yield name
    finally:
        path.unlink(missing_ok=True)


class TestHealth:
    """健康检查"""

    def test_health_ok(self, client):
        """健康检查必须返回 ok，供探针使用"""
        response = client.get("/api/health")

        assert response.status_code == 200
        assert response.json()["status"] == "ok"

    def test_process_time_header_present(self, client):
        """中间件应注入耗时头，便于定位慢请求"""
        response = client.get("/api/health")
        assert "X-Process-Time" in response.headers


class TestDataRoutes:
    """数据管理路由"""

    def test_list_files(self, client):
        """文件列表需返回 JSON 结构"""
        response = client.get("/api/data/list")

        assert response.status_code == 200
        assert "files" in response.json()

    def test_load_with_pagination(self, client, data_file):
        """分页需正确切分数据"""
        response = client.get(f"/api/data/load/{data_file}", params={"page": 1, "page_size": 2})

        assert response.status_code == 200
        payload = response.json()
        assert payload["total"] == 5
        assert len(payload["items"]) == 2

    def test_load_with_search(self, client, data_file):
        """搜索需按关键词过滤"""
        response = client.get(f"/api/data/load/{data_file}", params={"search": "退租"})

        payload = response.json()
        assert payload["total"] == 1

    def test_load_missing_file_404(self, client, tmp_path):
        """文件不存在需返回 404"""
        response = client.get(f"/api/data/load/{tmp_path / 'nope.json'}")
        assert response.status_code == 404

    def test_update_item(self, client, data_file):
        """更新后重新读取应生效"""
        response = client.put(
            f"/api/data/update/{data_file}",
            params={"index": 0},
            json={"instruction": "新问题", "input": "", "output": "新回答"}
        )

        assert response.status_code == 200
        assert response.json()["success"] is True

        reloaded = client.get(f"/api/data/load/{data_file}", params={"page_size": 1})
        assert reloaded.json()["items"][0]["instruction"] == "新问题"

    def test_update_index_out_of_range_400(self, client, data_file):
        """索引越界需返回 400"""
        response = client.put(
            f"/api/data/update/{data_file}",
            params={"index": 999},
            json={"instruction": "x"}
        )
        assert response.status_code == 400

    def test_delete_item(self, client, data_file):
        """删除后总数应减少"""
        response = client.delete(f"/api/data/delete/{data_file}", params={"index": 0})

        assert response.status_code == 200
        reloaded = client.get(f"/api/data/load/{data_file}")
        assert reloaded.json()["total"] == 4


class TestQualityRoutes:
    """质量路由"""

    def test_evaluate(self, client, data_file):
        """质量评估需返回通过率等统计"""
        response = client.post("/api/quality/evaluate", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        assert payload["total_samples"] == 5
        assert 0.0 <= payload["pass_rate"] <= 1.0

    def test_evaluate_missing_file_404(self, client, tmp_path):
        """文件不存在需返回 404"""
        response = client.post(
            "/api/quality/evaluate", json={"input_file": str(tmp_path / "nope.json")}
        )
        assert response.status_code == 404

    def test_dedup(self, client, data_file):
        """去重需返回移除数量"""
        response = client.post("/api/quality/dedup", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        assert payload["original_count"] == 5
        assert payload["deduplicated_count"] <= 5

    def test_report(self, client, data_file):
        """质量报告需包含图表数据"""
        response = client.post("/api/quality/report", json={"input_file": data_file})

        assert response.status_code == 200
        assert "charts" in response.json()

    def test_clean(self, client, data_file):
        """清洗接口需返回统计结果"""
        response = client.post("/api/quality/clean", json={"input_file": data_file})

        assert response.status_code == 200
        assert response.json()["original_count"] == 5

    def test_annotate(self, client, data_file):
        """标注接口需返回意图与情感分布"""
        response = client.post("/api/quality/annotate", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        assert "intent_distribution" in payload
        assert "sentiment_distribution" in payload

    def test_benchmark(self, client, data_file):
        """基准接口需返回指标"""
        response = client.post("/api/quality/benchmark", json={"input_file": data_file})

        assert response.status_code == 200
        assert "metrics" in response.json()

    def test_quality_evaluate_returns_summary(self, client, data_file):
        """质量评估应返回通过率摘要"""
        response = client.post("/api/quality/evaluate", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        for key in ("total_samples", "passed_samples", "pass_rate"):
            assert key in payload

    def test_quality_evaluate_missing_file(self, client, tmp_path):
        """文件不存在应返回 404"""
        response = client.post(
            "/api/quality/evaluate",
            json={"input_file": str(tmp_path / "missing.json")}
        )
        assert response.status_code == 404

    def test_quality_dedup(self, client, data_file):
        """去重接口应返回去重统计"""
        response = client.post("/api/quality/dedup", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        assert "original_count" in payload
        assert "removed_count" in payload

    def test_quality_dedup_missing_file(self, client, tmp_path):
        """去重文件缺失应 404"""
        response = client.post(
            "/api/quality/dedup",
            json={"input_file": str(tmp_path / "no.json")}
        )
        assert response.status_code == 404

    def test_quality_clean(self, client, data_file):
        """清洗接口应返回清洗统计"""
        response = client.post("/api/quality/clean", json={"input_file": data_file})

        assert response.status_code == 200
        assert "cleaned_count" in response.json()

    def test_quality_annotate(self, client, data_file):
        """自动标注接口应返回报告"""
        response = client.post("/api/quality/annotate", json={"input_file": data_file})

        assert response.status_code == 200

    def test_quality_report(self, client, data_file):
        """质量报告接口应返回完整报告结构"""
        response = client.post("/api/quality/report", json={"input_file": data_file})

        assert response.status_code == 200

    def test_outliers_detects_length_field(self, client, data_file):
        """异常检测接口默认基于 length 字段（instruction 长度）"""
        response = client.post("/api/quality/outliers", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        assert "total_items" in payload
        assert "outlier_count" in payload
        assert payload["method"] == "zscore"

    def test_outliers_rejects_unknown_method(self, client, data_file):
        """未知方法应返回 400"""
        response = client.post("/api/quality/outliers", json={
            "input_file": data_file, "method": "mad"
        })
        assert response.status_code == 400

    def test_outliers_iqr_method(self, client, data_file):
        """iqr 方法应正常返回"""
        response = client.post("/api/quality/outliers", json={
            "input_file": data_file, "method": "iqr", "threshold": 1.5
        })
        assert response.status_code == 200
        assert response.json()["method"] == "iqr"

    def test_outliers_missing_file(self, client, tmp_path):
        """文件不存在应返回 404"""
        response = client.post("/api/quality/outliers", json={
            "input_file": str(tmp_path / "nope.json")
        })
        assert response.status_code == 404

    def test_profiling_returns_full_report(self, client, data_file):
        """画像接口应返回全部统计维度"""
        response = client.post("/api/quality/profiling", json={"input_file": data_file})

        assert response.status_code == 200
        payload = response.json()
        for key in ("total_items", "field_completeness", "length_stats",
                    "duplicate_rate", "language_distribution", "top_keywords"):
            assert key in payload

    def test_profiling_save_to_file(self, client, data_file, tmp_path):
        """save=true 时应写出画像文件"""
        output = str(tmp_path / "profile_out.json")
        response = client.post("/api/quality/profiling", json={
            "input_file": data_file, "save": True, "output_path": output
        })
        assert response.status_code == 200
        from pathlib import Path
        assert Path(output).exists()


class TestExportRoutes:
    """导出路由"""

    def test_list_formats(self, client):
        """格式清单需包含五种目标格式"""
        response = client.get("/api/export/formats")

        assert response.status_code == 200
        formats = response.json()["formats"]
        for expected in ["jsonl", "llama_factory", "alpaca", "sharegpt", "chatml"]:
            assert expected in formats

    def test_preview(self, client, data_file):
        """预览需返回转换结果与告警"""
        response = client.post(
            "/api/export/preview", json={"input_file": data_file, "format": "alpaca"}
        )

        assert response.status_code == 200
        payload = response.json()
        assert payload["format"] == "alpaca"
        assert payload["converted_data"]
        assert "warnings" in payload

    def test_preview_invalid_format_400(self, client, data_file):
        """非法格式应返回**可行动的 400 判决**而不是静默成功（**A280 / L314**：改前是 500）

        改前这一支钉着 500（`raise_internal_error` 一刀切）⇒ 客户端把一个自己写错的格式
        看成「服务器内部错误」；本轮按类型放行 ⇒ 域判决落 **400** + 那句点名格式的判决。
        """
        response = client.post(
            "/api/export/preview", json={"input_file": data_file, "format": "nope"}
        )
        assert response.status_code == 400, response.text
        assert "不支持的导出格式" in response.json()["detail"], response.text

    def test_export_to_dir(self, client, data_file, tmp_path):
        """导出接口需实际产出文件"""
        output_dir = tmp_path / "exports"
        response = client.post("/api/data/export", json={
            "input_file": data_file,
            "output_dir": str(output_dir),
            "formats": ["jsonl", "alpaca"]
        })

        assert response.status_code == 200
        files = response.json()["files"]
        assert set(files.keys()) == {"jsonl", "alpaca"}
        for path in files.values():
            assert Path(path).exists()

    def test_export_empty_formats_means_no_artifacts(self, client, data_file, tmp_path):
        """显式空清单 = 一个格式都不导（A343 族），不能被 `or` 读成默认全格式"""
        output_dir = tmp_path / "exports-empty"
        response = client.post("/api/data/export", json={
            "input_file": data_file,
            "output_dir": str(output_dir),
            "formats": [],
        })

        assert response.status_code == 200, response.text
        assert response.json()["files"] == {}
        assert list(output_dir.iterdir()) == []

    def test_export_invalid_format_400(self, client, data_file, tmp_path):
        """非法格式应返回可行动的 400 而不是 500（与预览面同口径）"""
        response = client.post("/api/data/export", json={
            "input_file": data_file,
            "output_dir": str(tmp_path / "exports-bad"),
            "formats": ["nope"],
        })

        assert response.status_code == 400, response.text
        assert "不支持的导出格式" in response.json()["detail"], response.text

    def test_batch_export(self, client, tmp_path, sample_items):
        """批量导出需支持多数据集 × 多格式"""
        first = tmp_path / "ds_a.json"
        second = tmp_path / "ds_b.json"
        for path in (first, second):
            with open(path, 'w', encoding='utf-8') as f:
                json.dump(sample_items, f, ensure_ascii=False)

        response = client.post("/api/export/batch", json={
            "datasets": {"a": str(first), "b": str(second)},
            "output_dir": str(tmp_path / "batch"),
            "formats": ["jsonl", "chatml"]
        })

        assert response.status_code == 200
        results = response.json()["results"]
        assert set(results.keys()) == {"a", "b"}
        assert set(results["a"].keys()) == {"jsonl", "chatml"}

    def test_batch_export_empty_formats_means_no_artifacts(self, client, tmp_path, sample_items):
        """批导出同样把显式空清单当「零产物」"""
        first = tmp_path / "ds_empty.json"
        with open(first, 'w', encoding='utf-8') as f:
            json.dump(sample_items, f, ensure_ascii=False)

        output_dir = tmp_path / "batch-empty"
        response = client.post("/api/export/batch", json={
            "datasets": {"a": str(first)},
            "output_dir": str(output_dir),
            "formats": [],
        })

        assert response.status_code == 200, response.text
        assert response.json()["results"] == {"a": {}}
        assert list(output_dir.iterdir()) == []

    def test_batch_export_invalid_format_400(self, client, tmp_path, sample_items):
        """批导出非法格式同样 400，且在读取数据集之前拒绝"""
        first = tmp_path / "ds_bad.json"
        with open(first, 'w', encoding='utf-8') as f:
            json.dump(sample_items, f, ensure_ascii=False)

        response = client.post("/api/export/batch", json={
            "datasets": {"a": str(first)},
            "output_dir": str(tmp_path / "batch-bad"),
            "formats": ["nope"],
        })

        assert response.status_code == 400, response.text
        assert "不支持的导出格式" in response.json()["detail"], response.text


class TestVersionRoutes:
    """版本路由"""

    def test_create_and_list(self, client, data_file):
        """创建版本后应出现在列表中"""
        created = client.post(
            f"/api/versions/create?filename={data_file}",
            json={"label": "v1", "description": "desc"}
        )

        assert created.status_code == 200
        version_id = created.json()["version_id"]

        listed = client.get("/api/versions")
        assert listed.status_code == 200
        assert any(v["version_id"] == version_id for v in listed.json()["versions"])

    def test_get_version_detail_and_data(self, client, data_file):
        """版本详情与数据均需可读取"""
        version_id = client.post(
            f"/api/versions/create?filename={data_file}", json={}
        ).json()["version_id"]

        detail = client.get(f"/api/versions/{version_id}")
        assert detail.status_code == 200
        assert detail.json()["item_count"] == 5

        data = client.get(f"/api/versions/{version_id}/data")
        assert len(data.json()["items"]) == 5

    def test_get_version_detail_reports_current_flag(self, client, data_file):
        """详情必须和列表同源报告 current；回滚只移动指针，两个版本的详情都要跟着变"""
        first = client.post(
            f"/api/versions/create?filename={data_file}", json={"label": "first"}
        ).json()["version_id"]
        second = client.post(
            f"/api/versions/create?filename={data_file}", json={"label": "second"}
        ).json()["version_id"]

        first_detail = client.get(f"/api/versions/{first}")
        second_detail = client.get(f"/api/versions/{second}")
        assert first_detail.status_code == 200
        assert second_detail.status_code == 200
        assert first_detail.json()["current"] is False
        assert second_detail.json()["current"] is True

        rollback = client.post(f"/api/versions/{first}/rollback")
        assert rollback.json()["success"] is True
        assert client.get(f"/api/versions/{first}").json()["current"] is True
        assert client.get(f"/api/versions/{second}").json()["current"] is False

    def test_history_route_not_shadowed_by_version_id(self, client, data_file):
        """/api/versions/history 不能被 /{version_id} 路由吞掉"""
        client.post(f"/api/versions/create?filename={data_file}", json={})

        response = client.get("/api/versions/history")

        assert response.status_code == 200
        assert "history" in response.json()
        assert len(response.json()["history"]) >= 1

    def test_diff_versions(self, client, data_file):
        """版本对比需返回增删数量"""
        first = client.post(
            f"/api/versions/create?filename={data_file}", json={"label": "a"}
        ).json()["version_id"]
        second = client.post(
            f"/api/versions/create?filename={data_file}", json={"label": "b"}
        ).json()["version_id"]

        response = client.post("/api/versions/diff", json={
            "version1": first, "version2": second
        })

        assert response.status_code == 200
        assert response.json()["added_count"] == 0

    def test_diff_returns_item_previews(self, client, data_file):
        """计数之外要回逐条摘要：新增/移除/修改各带 instruction 与 output"""
        Path(data_file).write_text(json.dumps([
            {"instruction": "keep", "output": "0"},
            {"instruction": "change", "output": "old"},
            {"instruction": "drop", "output": "gone"},
        ], ensure_ascii=False), encoding="utf-8")
        first = client.post(f"/api/versions/create?filename={data_file}", json={}).json()["version_id"]

        Path(data_file).write_text(json.dumps([
            {"instruction": "keep", "output": "0"},
            {"instruction": "change", "output": "new"},
            {"instruction": "add", "output": "fresh"},
        ], ensure_ascii=False), encoding="utf-8")
        second = client.post(f"/api/versions/create?filename={data_file}", json={}).json()["version_id"]

        body = client.post("/api/versions/diff", json={
            "version1": first, "version2": second
        }).json()

        assert (body["added_count"], body["removed_count"], body["modified_count"]) == (1, 1, 1)
        assert body["added_items"] == [{"instruction": "add", "output": "fresh"}]
        assert body["removed_items"] == [{"instruction": "drop", "output": "gone"}]
        assert body["modified_items"] == [{"instruction": "change", "output": "new"}]

    def test_diff_previews_are_capped_and_excerpted(self, client, data_file):
        """逐条摘要必须可控：每类最多 DIFF_PREVIEW_LIMIT 条，单字段最多 DIFF_PREVIEW_TEXT_LIMIT 字符"""
        from api.routes.version import DIFF_PREVIEW_LIMIT, DIFF_PREVIEW_TEXT_LIMIT

        Path(data_file).write_text(json.dumps([{"instruction": "base", "output": "0"}]), encoding="utf-8")
        first = client.post(f"/api/versions/create?filename={data_file}", json={}).json()["version_id"]

        long_text = "长" * (DIFF_PREVIEW_TEXT_LIMIT + 30)
        items = [{"instruction": "base", "output": "0"}] + [
            {"instruction": f"new-{i}", "output": long_text}
            for i in range(DIFF_PREVIEW_LIMIT + 1)
        ]
        Path(data_file).write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
        second = client.post(f"/api/versions/create?filename={data_file}", json={}).json()["version_id"]

        body = client.post("/api/versions/diff", json={
            "version1": first, "version2": second
        }).json()

        # 计数是全长，摘要列表被截到上限；单字段被截断且加省略号
        assert body["added_count"] == DIFF_PREVIEW_LIMIT + 1
        assert len(body["added_items"]) == DIFF_PREVIEW_LIMIT
        assert body["added_items"][0]["instruction"] == "new-0"
        assert body["added_items"][0]["output"].endswith("…")
        assert len(body["added_items"][0]["output"]) == DIFF_PREVIEW_TEXT_LIMIT + 1
        assert body["removed_items"] == [] and body["modified_items"] == []

    def test_rollback_and_delete(self, client, data_file):
        """回滚需成功，且当前版本不可删除"""
        first = client.post(
            f"/api/versions/create?filename={data_file}", json={"label": "first"}
        ).json()["version_id"]
        client.post(f"/api/versions/create?filename={data_file}", json={"label": "second"})

        rollback = client.post(f"/api/versions/{first}/rollback")
        assert rollback.json()["success"] is True

        # 回滚后 first 成为当前版本，删除应被拒：这是调用方的状态冲突（400），
        # 不是服务端故障（旧实现漏映射，通用 except 把它变成了 500）。
        delete_current = client.delete(f"/api/versions/{first}")
        assert delete_current.status_code == 400
        assert delete_current.json()["detail"] == "不能删除当前版本"

    def test_create_missing_file_404(self, client, tmp_path):
        """源文件不存在需返回 404"""
        response = client.post(
            f"/api/versions/create?filename={tmp_path / 'nope.json'}", json={}
        )
        assert response.status_code == 404

    def test_get_version_nonexistent(self, client):
        """获取不存在的版本详情应返回 404（A360 / L311：那一类收窄成了 404）"""
        response = client.get("/api/versions/v_ghost")
        assert response.status_code == 404
        assert response.json()["detail"] == "版本不存在"

    def test_get_version_data_nonexistent(self, client):
        """获取不存在的版本数据应返回 404（A360 / L311）"""
        response = client.get("/api/versions/v_ghost/data")
        assert response.status_code == 404

    def test_rollback_nonexistent_returns_false(self, client):
        """回滚不存在的版本应 success=False 而不是 500"""
        response = client.post("/api/versions/v_ghost/rollback")
        assert response.status_code == 200
        assert response.json()["success"] is False

    def test_delete_nonexistent(self, client):
        """删除不存在的版本：VersionManager 静默成功，接口应返回 200"""
        response = client.delete("/api/versions/v_ghost")
        assert response.status_code == 200
        assert response.json()["success"] is True

    def test_diff_nonexistent_version(self, client):
        """对比不存在的版本应返回 404（A360 / L311）"""
        response = client.post("/api/versions/diff", json={
            "version1": "v_a", "version2": "v_b"
        })
        assert response.status_code == 404

    def test_history_with_limit(self, client, data_file):
        """历史接口支持 limit 参数"""
        client.post(f"/api/versions/create?filename={data_file}", json={})
        response = client.get("/api/versions/history?limit=1")
        assert response.status_code == 200
        assert len(response.json()["history"]) <= 1


class TestConfigRoutes:
    """配置路由"""

    def test_get_config(self, client):
        """配置接口需返回模型与质量配置"""
        response = client.get("/api/config")

        assert response.status_code == 200
        payload = response.json()
        assert payload["default_model"] == "ernie"
        assert "quality" in payload
        assert "vector" in payload

    def test_list_models(self, client):
        """模型列表需包含新增后端"""
        response = client.get("/api/models")

        assert response.status_code == 200
        models = response.json()["models"]
        for expected in ["ernie", "openai", "ollama", "claude", "gemini"]:
            assert expected in models


class TestAugmentRoutes:
    """增强路由"""

    def test_progress(self, client):
        """进度接口需返回结构体"""
        response = client.get("/api/augment/progress")

        assert response.status_code == 200

    def test_checkpoints(self, client):
        """断点列表接口需返回列表"""
        response = client.get("/api/augment/checkpoints")

        assert response.status_code == 200
        assert "checkpoints" in response.json()


class TestMultimodalRoutes:
    """多模态路由"""

    def test_formats(self, client):
        """格式清单需返回图像与音频扩展名"""
        response = client.get("/api/multimodal/formats")

        assert response.status_code == 200
        payload = response.json()
        assert ".png" in payload["image_extensions"]
        assert ".wav" in payload["audio_extensions"]

    def test_process_text_only(self, client):
        """纯文本处理需返回有效记录"""
        response = client.post("/api/multimodal/process", json={"text": "说明文字"})

        assert response.status_code == 200
        assert response.json()["modalities"] == ["text"]

    def test_process_missing_image(self, client):
        """图像缺失时记录无效并带错误信息"""
        response = client.post(
            "/api/multimodal/process", json={"text": "说明", "image": "not-exists.png"}
        )

        assert response.status_code == 200
        assert response.json()["valid"] is False

    def test_scan_missing_directory_400(self, client):
        """目录不存在需返回 400"""
        response = client.post("/api/multimodal/scan", json={"directory": "not-a-dir"})
        assert response.status_code == 400
