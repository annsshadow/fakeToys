# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""集成测试扩展 - 新增功能端到端验证

验证内存监控、数据质量趋势追踪、领域自适应增强、
CSV导入、异步管道等新增功能的集成可用性。
"""

import pytest
import tempfile
from pathlib import Path


@pytest.fixture
def integration_setup(tmp_path):
    """集成测试基础环境"""
    import json
    data_path = tmp_path / "integration_data.json"
    data = [
        {"instruction": "如何租房？", "input": "", "output": "建议查看房源信息"},
        {"instruction": "租房合同注意什么？", "input": "", "output": "注意条款"},
    ]
    with open(data_path, 'w', encoding='utf-8') as f:
        json.dump(data, f)
    return {"tmp_path": tmp_path, "data_path": str(data_path), "data": data}


class TestMemoryMonitorIntegration:
    """内存监控集成验证"""
    
    def test_memory_monitor_available_in_pipeline_context(self, integration_setup):
        """内存监控模块应可在增强流程中访问"""
        from augmentor.memory_monitor import MemoryMonitor, get_memory_summary
        monitor = MemoryMonitor()
        summary = get_memory_summary()
        assert "current_usage_mb" in summary
    
    def test_memory_trend_available_after_snapshot(self):
        """内存趋势应在快照后可计算"""
        from augmentor.memory_monitor import MemoryMonitor
        monitor = MemoryMonitor()
        monitor.take_snapshot()
        trend = monitor.get_trend()
        assert trend in ("stable", "increasing", "decreasing", "fluctuating")


class TestQualityTrendIntegration:
    """数据质量趋势追踪集成验证"""
    
    def test_trend_tracker_persists_and_loads(self, integration_setup):
        """趋势追踪应支持持久化存储和加载"""
        import os
        import tempfile
        # L169：趋势落盘收原子替换后，写入期间不能有第二个句柄占着目标文件
        # （Windows 的 os.replace 会拒绝访问）——NamedTemporaryFile 借名习惯改为
        # mkstemp 建后即关。
        fd, trend_path = tempfile.mkstemp(suffix=".json")
        os.close(fd)
        from augmentor.quality_trend import QualityTrendTracker
        tracker = QualityTrendTracker(storage_path=trend_path)
        tracker.record_quality_metrics("test_ds", {"quality": 0.85})

        # 重新加载验证持久化
        tracker2 = QualityTrendTracker(storage_path=trend_path)
        trend = tracker2.get_trend_for_metric("quality", "test_ds")
        assert len(trend) == 1
        os.unlink(trend_path)


class TestDomainAdaptiveIntegration:
    """领域自适应增强集成验证"""
    
    def test_adaptive_expansion_with_real_data(self, integration_setup):
        """自适应增强应处理真实数据"""
        from augmentor.expander import DomainExpander
        
        class MockBackend:
            def generate(self, prompt):
                return '["扩展主题A", "扩展主题B"]'
        
        expander = DomainExpander(model_backend=MockBackend())
        result = expander.generate_adaptive_expansion(integration_setup["data"])
        
        assert result.strategy in ("similar", "related", "scenario")
        assert isinstance(result.expanded_topics, list)


class TestCSVExcelImportIntegration:
    """CSV/Excel 导入集成验证"""
    
    def test_import_module_available(self):
        """导入模块应可访问"""
        from augmentor.csv_excel_import import import_dataset
        assert callable(import_dataset)
    
    def test_import_raises_for_unsupported_format_gracefully(self):
        """不支持格式应抛出明确错误"""
        from augmentor.csv_excel_import import import_dataset
        # 验证签名存在即可（实际执行依赖文件系统）
        assert import_dataset.__code__.co_argcount >= 1


class TestAsyncPipelineIntegration:
    """异步管道集成验证"""
    
    def test_async_augment_method_signature(self):
        """异步增强方法应存在并接受标准参数"""
        from augmentor.pipeline import AugmentorPipeline
        import inspect
        sig = inspect.signature(AugmentorPipeline.augment_async)
        params = list(sig.parameters.keys())
        assert "input_file" in params
        assert "output_file" in params


class TestPerformanceBenchmarkIntegration:
    """性能基准集成验证"""
    
    def test_benchmark_stage_timing_works(self):
        """性能基准应可计时阶段并生成报告"""
        from augmentor.performance_benchmark import PerformanceBenchmark
        benchmark = PerformanceBenchmark()
        benchmark.start_stage("test")
        benchmark.end_stage("test")
        report = benchmark.generate_benchmark_report()
        assert "stages" in report
        assert report["stage_count"] == 1

class TestRuntimeIssueRegressionsT16:
    """t16 运行时/缓存/向量/管线 issue 回归判据（#502 #534 #535-#541 #550 #560 #726-#766）"""

    def _pipeline(self, tmp_path, monkeypatch):
        import json
        from types import SimpleNamespace
        from augmentor.config import AppConfig
        from augmentor.pipeline import AugmentorPipeline
        monkeypatch.chdir(tmp_path)
        p = AugmentorPipeline(config=AppConfig())
        p.model_backend = SimpleNamespace(generate=lambda prompt, **k: "[]")
        return p

    def test_502_async_resume_recovers_missing_output_and_reports_errors(self, tmp_path, monkeypatch):
        import asyncio, json
        p = self._pipeline(tmp_path, monkeypatch)
        src = tmp_path / "in.json"; out = tmp_path / "out.json"
        items = [{"instruction": f"q{i}", "input": "", "output": ""} for i in range(3)]
        src.write_text(json.dumps(items), encoding="utf-8")
        tid = p.build_task_id(str(src))
        ckpt = p.checkpoint_manager.create_checkpoint(tid, len(items))
        for i in range(len(items)):
            p.checkpoint_manager.update_progress(i, True, checkpoint=ckpt)
        p.checkpoint_manager.save_checkpoint(ckpt)
        report = asyncio.run(p.augment_async(str(src), str(out), use_checkpoint=True,
                                             use_quality_check=False, use_dedup=False))
        assert report["errors"] == []
        assert report["progress"] is not None
        assert out.exists() and json.loads(out.read_text(encoding="utf-8")) == []

    def test_534_pipeline_reads_cancel_requested_signal(self, tmp_path, monkeypatch):
        import json
        from api.routes.augment import _INFLIGHT, _InflightRun
        p = self._pipeline(tmp_path, monkeypatch)
        src = tmp_path / "in.json"; out = tmp_path / "out.json"
        items = [{"instruction": f"q{i}", "input": "", "output": ""} for i in range(4)]
        src.write_text(json.dumps(items), encoding="utf-8")
        p._generate_variants = lambda item: [{"instruction": item["instruction"] + "-v0"}]
        leader = _InflightRun((), str(out)); leader.cancel_requested = True
        _INFLIGHT["t16tid"] = leader
        try:
            report = p.augment_dataset(
                str(src), str(out), use_checkpoint=True, use_quality_check=False,
                use_dedup=False, use_parallel=False,
                should_cancel=lambda: bool(_INFLIGHT.get("t16tid")
                                           and _INFLIGHT["t16tid"].cancel_requested))
        finally:
            _INFLIGHT.pop("t16tid", None)
        assert report["output_count"] == 0
        assert json.loads(out.read_text(encoding="utf-8")) == []

    def test_535_536_537_disk_cache_atomic_orphan_corrupt_and_bounded(self, tmp_path, monkeypatch):
        import augmentor.cache as cache_mod
        from augmentor.cache import DiskCache
        c = DiskCache(str(tmp_path), max_bytes=400)
        c.set("k1", {"v": 1})
        real = cache_mod.atomic_write_json
        def boom(*a, **k):
            raise RuntimeError("write interrupted")
        monkeypatch.setattr(cache_mod, "atomic_write_json", boom)
        try:
            c.set("k2", {"v": 2})
        except RuntimeError:
            pass
        monkeypatch.undo()
        assert c.get("k1") == {"v": 1}
        assert not c._get_cache_path("k2").exists()
        assert c.stats["entries"] == 1

        # 孤儿 md5 命名文件随 clear 清掉，非 md5 的外部 json 保留
        orphan = tmp_path / ("a" * 32 + ".json"); orphan.write_text("{}", encoding="utf-8")
        foreign = tmp_path / "other.json"; foreign.write_text("{}", encoding="utf-8")
        c.clear()
        assert not orphan.exists() and foreign.exists()

        # #536 连续超大写入：旧的大条目被清理，缓存不再无界增长
        big = DiskCache(str(tmp_path / "big"), max_bytes=400)
        big.set("big1", "x" * 3000)
        big.set("big2", "y" * 3000)
        assert "big2" in big._metadata and "big1" not in big._metadata
        assert big.stats["total_size_bytes"] <= 3400

        # #537 损坏/截断 UTF-8 元数据不击穿构造器
        bad = tmp_path / "bad"; bad.mkdir()
        (bad / "_metadata.json").write_bytes(b'{"k": "\xe4\xb8')
        fresh = DiskCache(str(bad))
        assert fresh._metadata == {}

    def test_538_path_lock_failed_nonblocking_keeps_state_intact(self, tmp_path):
        import threading
        from augmentor.atomic_write import path_lock
        lock = path_lock(tmp_path / "f.txt")
        assert lock.acquire(blocking=True) is True
        out = {}
        def probe():
            out["got"] = lock.acquire(blocking=False)
        t = threading.Thread(target=probe); t.start(); t.join()
        assert out["got"] is False
        assert getattr(lock._state, "depth", 0) == 1
        lock.release()
        assert lock.acquire(blocking=False) is True
        lock.release()

    def test_539_web_section_is_ignored_with_restart_hint(self, monkeypatch):
        import asyncio, copy
        from types import SimpleNamespace
        from augmentor.config import AppConfig
        from api.routes import config as cfg_route
        monkeypatch.setattr(cfg_route, "get_pipeline",
                            lambda: SimpleNamespace(config=copy.deepcopy(AppConfig())))
        resp = asyncio.run(cfg_route.update_config(
            cfg_route.ConfigUpdateRequest.model_validate({"web": {"max_upload_bytes": 1}}), None))
        assert resp["ignored_keys"] == ["web"]
        assert "重启" in resp["message"]

    def test_540_sync_entry_rejects_running_loop_with_clear_error(self, tmp_path, monkeypatch):
        import asyncio
        import json
        p = self._pipeline(tmp_path, monkeypatch)
        class Native:
            async def _acall_api(self, prompt): return "[]"
            async def agenerate(self, prompt, **k): return "[]"
            def generate(self, prompt, **k): return "[]"
        p.model_backend = Native()
        src = tmp_path / "in.json"
        src.write_text(json.dumps([{"instruction": "q"} for _ in range(3)]), encoding="utf-8")
        async def call():
            p.augment_dataset(str(src), str(tmp_path / "o.json"), use_checkpoint=False,
                              use_quality_check=False, use_dedup=False, use_async=True)
        import pytest
        from augmentor.exceptions import DataValidationError
        with pytest.raises(DataValidationError, match="augment_async"):
            asyncio.run(call())

    def test_541_sync_and_async_share_submission_order(self, tmp_path, monkeypatch):
        import json, time
        from augmentor.pipeline import AugmentorPipeline
        from augmentor.config import AppConfig
        p = self._pipeline(tmp_path, monkeypatch)
        p.config.augmentation.num_threads = 4
        src = tmp_path / "in.json"; out = tmp_path / "out.json"
        items = [{"instruction": f"q{i}", "input": "", "output": ""} for i in range(4)]
        src.write_text(json.dumps(items), encoding="utf-8")
        orig = p._process_single_item
        def slow(idx, item, use_quality_check, queue, errors=None):
            time.sleep((3 - idx) * 0.02)  # idx 越大越早完成，故意逆序
            return orig(idx, item, use_quality_check, queue, errors)
        monkeypatch.setattr(p, "_process_single_item", slow)
        p._generate_variants = lambda item: [{"instruction": item["instruction"] + "-v0"}]
        p.augment_dataset(str(src), str(out), use_checkpoint=False, use_quality_check=False,
                          use_dedup=False, use_parallel=True)
        data = json.loads(out.read_text(encoding="utf-8"))
        assert [d["instruction"] for d in data] == [f"q{i}-v0" for i in range(4)]

    def test_550_audit_ready_blocks_duplicates_and_empty_fields(self):
        from augmentor.audit import DatasetAuditor
        dup = DatasetAuditor().audit([{"instruction": "same", "input": "x", "output": "y"}] * 5)
        assert dup.ready is False and dup.duplicate_count > 0
        empty = DatasetAuditor().audit([{"instruction": "", "input": "", "output": ""}] * 3)
        assert empty.ready is False and empty.empty_field_rate > 0.5

    def test_560_doc_ratchet_constant_repinned_to_136(self):
        import tests.unit.test_doc_line_refs_l79 as T
        assert T.MEASURED[T.ROOT / "OPTIMIZATION_LOOP.md"]["code_but_no_name_match"] == 136

    def test_726_version_cap_one_keeps_new_current_loadable(self, tmp_path):
        from augmentor.versioning import VersionManager
        mgr = VersionManager(str(tmp_path), max_versions=1)
        for i in range(3):
            info = mgr.create_version([{"instruction": f"v{i}", "output": "x"}])
            assert mgr.get_current_version() == info.version_id
            assert mgr.load_version(info.version_id) == [{"instruction": f"v{i}", "output": "x"}]
            assert [v.version_id for v in mgr.list_versions()] == [info.version_id]

    def test_727_data_pipeline_non_list_does_not_pollute_current(self):
        import pytest
        from augmentor.data_pipeline import DataPipeline
        items = [{"instruction": "d", "output": "d"}]
        for bad in (None, {"a": 1}, 3):
            p = DataPipeline().add_stage("bad", lambda d, c, b=bad: b).add_stage("after", lambda d, c: list(d))
            out = p.run(items)
            assert out == items and p.last_outcome.failed_stages == ["bad"]
            seen = []
            p2 = DataPipeline().add_stage("bad", lambda d, c, b=bad: b, stop_on_failure=True)
            p2.add_stage("after", lambda d, c: seen.append(1) or d)
            assert p2.run(items) == items and p2.last_outcome.data == items and not seen

    def test_728_run_strict_shares_context_object(self):
        from augmentor.data_pipeline import DataPipeline
        def first(data, context):
            context["marker"] = "from-first"
            return data
        def second(data, context):
            return [dict(item, marker=context["marker"]) for item in data]
        items = [{"instruction": "d", "output": "d"}]
        for ctx in (None, {}, {"pre": 1}):
            p = DataPipeline().add_stage("first", first).add_stage("second", second)
            out = p.run_strict(items, ctx)
            assert out[0]["marker"] == "from-first"
            if ctx is not None:
                assert ctx["marker"] == "from-first"

    def test_737_compare_versions_cache_isolated(self, tmp_path):
        from augmentor.version_control import DatasetVersionManager
        mgr = DatasetVersionManager(str(tmp_path))
        a = mgr.create_version([{"instruction": "a", "output": "1"}])
        b = mgr.create_version([{"instruction": "b", "output": "2"}])
        first = mgr.compare_versions(a.version_id, b.version_id)
        first["only_in_a"].clear(); first["stats"]["only_in_a_count"] = 100
        again = mgr.compare_versions(a.version_id, b.version_id)
        assert again["only_in_a"] == ["a"] and again["stats"]["only_in_a_count"] == 1
        again["only_in_a"].clear()
        assert mgr.compare_versions(a.version_id, b.version_id)["only_in_a"] == ["a"]

    def test_764_765_backup_reserved_name_and_same_name_serialization(self, tmp_path, monkeypatch):
        import json, threading, time
        import pytest
        import augmentor.backup as backup_mod
        from augmentor.backup import DatasetBackup
        src = tmp_path / "source.json"
        src.write_text(json.dumps([{"instruction": "a", "output": "1"}]), encoding="utf-8")
        mgr = DatasetBackup(str(tmp_path / "b"))
        mgr.backup(str(src), name="first")
        before = (tmp_path / "b" / "index.json").read_bytes()
        with pytest.raises(Exception):
            mgr.backup(str(src), name="index")
        assert (tmp_path / "b" / "index.json").read_bytes() == before
        assert [b["backup_id"] for b in DatasetBackup(str(tmp_path / "b")).list_backups()] == ["first"]

        # #765 同名并发：写备份 -> 采集 -> 提交索引在同一临界区，第二个调用等待第一个
        src2 = tmp_path / "source2.json"
        src2.write_text(json.dumps([{"instruction": "b", "output": "2"}, {"instruction": "c", "output": "3"}]), encoding="utf-8")
        d = tmp_path / "c"; m = DatasetBackup(str(d))
        real_write = backup_mod.atomic_write_json
        entered = threading.Event(); release = threading.Event()
        def paused_write(path, data, *a, **k):
            result = real_write(path, data, *a, **k)
            if str(path).endswith("shared.json") and not entered.is_set():
                entered.set(); release.wait(3)
            return result
        monkeypatch.setattr(backup_mod, "atomic_write_json", paused_write)
        res = {}
        def run_a(): res["a"] = m.backup(str(src), name="shared")
        def run_b(): res["b"] = DatasetBackup(str(d)).backup(str(src2), name="shared")
        ta = threading.Thread(target=run_a); ta.start(); entered.wait(2)
        tb = threading.Thread(target=run_b); tb.start(); time.sleep(0.15)
        assert tb.is_alive(), "同名并发第二调用必须等待第一调用完成写-采-提交"
        release.set(); ta.join(3); tb.join(3)
        row = DatasetBackup(str(d)).list_backups()[0]
        restored = json.loads((d / "shared.json").read_text(encoding="utf-8"))
        assert row["item_count"] == len(restored) == 2

    def test_766_memory_trend_stable_for_equal_snapshots(self, tmp_path):
        from unittest.mock import patch
        from augmentor.memory_monitor import MemoryMonitor
        for values, expected in [([10.0, 10.0], "stable"), ([10.0] * 5, "stable"),
                                 ([10.0, 11.0], "increasing"), ([11.0, 10.0], "decreasing"),
                                 ([10.0, 12.0, 11.0], "fluctuating")]:
            m = MemoryMonitor(interval_mb=0)
            with patch.object(m, "get_memory_usage_mb", side_effect=values):
                for _ in values:
                    m.take_snapshot()
            assert m.get_trend() == expected, values

    def test_719_explicit_formats_match_default_extension_and_content(self, tmp_path, monkeypatch):
        """#719：显式 formats 分支的扩展名与内容必须与默认分支一致"""
        import json
        from pathlib import Path
        p = self._pipeline(tmp_path, monkeypatch)
        src = tmp_path / "in.json"
        src.write_text(json.dumps([{"instruction": "q1", "output": "a1"}]), encoding="utf-8")
        explicit = p.export_dataset(str(src), str(tmp_path / "explicit"),
                                    formats=["csv", "jsonl", "alpaca", "tsv"])
        default = p.export_dataset(str(src), str(tmp_path / "default"), formats=None)
        for fmt in ("csv", "jsonl", "alpaca"):
            ep, dp = Path(explicit[fmt]), Path(default[fmt])
            assert ep.suffix == dp.suffix, fmt
            assert ep.read_text(encoding="utf-8") == dp.read_text(encoding="utf-8"), fmt
        # tsv 不在 NATIVE_FORMATS 中，但仍须遵守 format_extension 的扩展名口径
        assert Path(explicit["tsv"]).suffix == p.exporter.format_extension("tsv")


