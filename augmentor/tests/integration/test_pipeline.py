# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""管道集成测试

验证增强、导出、分析等主流程在真实组件协作下的行为。
"""

import json
from pathlib import Path

import pytest

from augmentor import AugmentorPipeline, load_config
from augmentor.checkpoint import CheckpointManager
from augmentor.config import ModelConfig
from augmentor.exceptions import DataValidationError
from augmentor.models.base import ModelBackend
from augmentor.versioning import VersionManager

AI_DIR = Path(__file__).resolve().parent.parent.parent


class FakeModelBackend(ModelBackend):
    """返回固定 JSON 变体的假模型后端"""

    def __init__(self, variants: int = 3, raw_response=None):
        """初始化

        Args:
            variants: 生成的变体数量
            raw_response: 直接指定响应文本（用于测试异常响应）
        """
                # `type` 自 A115 起是封闭清单（构造期就拒），替身因此要填一个真类型；
        # 它覆写了 `_call_api`，填哪一个都不影响行为。
        super().__init__(ModelConfig(type="ollama"))
        self.variants = variants
        self.raw_response = raw_response

    def _call_api(self, prompt: str) -> str:
        """返回变体 JSON

        Args:
            prompt: 提示词

        Returns:
            响应文本
        """
        if self.raw_response is not None:
            return self.raw_response
        return json.dumps(
            [{"instruction": f"变体问题 {i}"} for i in range(self.variants)],
            ensure_ascii=False
        )


@pytest.fixture
def pipeline(tmp_path, monkeypatch):
    """构造使用临时目录与假模型的管道

    Args:
        tmp_path: 临时目录
        monkeypatch: pytest fixture

    Returns:
        AugmentorPipeline 实例
    """
    config = load_config(str(AI_DIR / "config.yaml"))
    config.versioning.storage_dir = str(tmp_path / "versions")
    # t14 起默认开启向量索引：增强结束会落盘，定向到 tmp_path 免得在受盯 data/ 留残留
    config.vector.storage_dir = str(tmp_path / "vectors")
    config.augmentation.auto_save_interval = 1
    config.augmentation.num_threads = 2

    instance = AugmentorPipeline(config)
    instance.version_manager = VersionManager(storage_dir=str(tmp_path / "versions"))
    instance.checkpoint_manager = CheckpointManager(
        checkpoint_dir=str(tmp_path / "checkpoints"),
        auto_save_interval=1
    )

    backend = FakeModelBackend()
    instance.model_backend = backend
    # L341/A273：管道已不构造扩展器，这一臂的后端注入随之撤除
    return instance


@pytest.fixture
def seed_file(tmp_path, sample_items):
    """写入种子数据文件

    Args:
        tmp_path: 临时目录
        sample_items: 样本数据

    Returns:
        文件路径字符串
    """
    path = tmp_path / "train_data_seed.json"
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(sample_items, f, ensure_ascii=False)
    return str(path)


class TestAugmentSeed:
    """单条增强"""

    def test_context_bounds_both_prompt_and_output(self, pipeline):
        seed = {"instruction": "续租呢？", "output": "可办理", "history": [["旧问题", "旧回答"], ["租房", "可以"]]}
        pipeline.config.context.num_turns = 1
        prompt = pipeline._variants_prompt(seed)
        assert "旧问题" not in prompt and "租房" in prompt
        assert pipeline.augment_seed(seed, False)[0]["history"] == seed["history"][-1:]
        seed["history"] = [{"role": role, "content": role} for role in ["user", "assistant"] * 2]
        assert pipeline._seed_context(seed)["history"] == seed["history"][-2:]
        pipeline.config.context.enabled = False
        assert "history" not in pipeline._variants_prompt(seed)
        assert "history" not in pipeline.augment_seed(seed, False)[0]

    def test_generates_variants(self, pipeline):
        """增强应产出配置数量的变体，并保留原回答"""
        variants = pipeline.augment_seed(
            {"instruction": "原始问题", "output": "原始回答"},
            use_quality_check=False
        )

        assert len(variants) == 3
        assert all(v["output"] == "原始回答" for v in variants)
        assert all(v["instruction"].startswith("变体问题") for v in variants)

    def test_respects_variants_per_seed_limit(self, pipeline):
        """超出 variants_per_seed 的变体应被截断，避免数据量失控"""
        pipeline.model_backend = FakeModelBackend(variants=10)
        variants = pipeline.augment_seed(
            {"instruction": "原始问题", "output": "原始回答"},
            use_quality_check=False
        )

        assert len(variants) == pipeline.config.augmentation.variants_per_seed

    def test_malformed_response_returns_empty(self, pipeline):
        """模型返回非 JSON 时应返回空列表而不是抛异常"""
        pipeline.model_backend = FakeModelBackend(raw_response="这不是 JSON")
        variants = pipeline.augment_seed(
            {"instruction": "原始问题", "output": "原始回答"},
            use_quality_check=False
        )

        assert variants == []

    def test_quality_check_filters_dissimilar(self, pipeline, monkeypatch):
        """开启质量检查时被闸挡下的变体一条都不许留下

        旧断言是 ``len(variants) <= 3``：而 `_parse_variants` 本来就按
        `variants_per_seed=3` 截断，过滤逻辑完全失效时它也成立 ⇒ 这条断言
        不可能因质量逻辑变化而失败（项目硬规则 8）。这里注入判决，钉住
        「全被挡下 ⇒ 空」这一可区分的结果。
        """
        from augmentor.quality import QualityScore

        monkeypatch.setattr(
            pipeline.quality_scorer, "batch_score",
            lambda items, existing_generated=None, include_semantic=True: [
                QualityScore(0.0, 0.0, 0.0, 0.0, False) for _ in items
            ],
        )
        variants = pipeline.augment_seed(
            {"instruction": "如何申请入住安居乐寓？", "output": "通过 App 申请"},
            use_quality_check=True
        )

        assert variants == []


class TestAugmentDataset:
    """数据集增强"""

    def test_serial_run_writes_output(self, pipeline, seed_file, tmp_path):
        """串行增强需产出结果文件并返回统计报告"""
        output = tmp_path / "out_serial.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )

        assert output.exists()
        assert report["input_count"] == 5
        assert report["output_count"] == 15
        assert report["parallel"] is False

        with open(output, 'r', encoding='utf-8') as f:
            assert len(json.load(f)) == 15

    def test_parallel_run_matches_serial_count(self, pipeline, seed_file, tmp_path):
        """并行与串行在相同输入下应产出相同数量，验证并发正确性"""
        output = tmp_path / "out_parallel.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=True
        )

        assert report["output_count"] == 15

    def test_dedup_reduces_output(self, pipeline, seed_file, tmp_path):
        """开启去重后重复变体应被合并，输出量不高于关闭时"""
        pipeline.model_backend = FakeModelBackend(variants=1)

        output = tmp_path / "out_dedup.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=True, use_parallel=False
        )

        # 每条种子只生成同一个变体，去重后应只剩 1 条
        assert report["output_count"] == 1

    def test_checkpoint_records_progress(self, pipeline, seed_file, tmp_path):
        """开启断点续传后进度需被记录"""
        output = tmp_path / "out_checkpoint.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )

        assert report["progress"] is not None
        assert report["progress"]["processed_items"] == 5

    def test_auto_snapshot_creates_version(self, pipeline, seed_file, tmp_path):
        """开启自动快照后应生成版本记录，保证数据可回溯"""
        pipeline.config.versioning.auto_snapshot = True
        output = tmp_path / "out_snapshot.json"

        pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )

        assert len(pipeline.version_manager.list_versions()) == 1


class TestResumeAfterInterruption:
    """R4：断点续传

    验证任务 ID 跨进程稳定、中断后可跳过已完成条目，且不会丢失上一轮输出。
    """

    def test_task_id_is_stable_for_same_file(self, seed_file):
        """任务 ID 必须只由输入文件路径决定，否则无法识别同一次任务"""
        first = AugmentorPipeline.build_task_id(seed_file)
        second = AugmentorPipeline.build_task_id(seed_file)

        assert first == second
        assert first.startswith("augment_")

    def test_task_id_differs_across_files(self, tmp_path, seed_file):
        """不同输入文件应视为不同任务，避免互相干扰断点"""
        other = tmp_path / "other_seed.json"
        other.write_text("[]", encoding="utf-8")

        assert AugmentorPipeline.build_task_id(seed_file) != AugmentorPipeline.build_task_id(
            str(other)
        )

    def test_partial_checkpoint_resumes_only_remaining_items(self, pipeline, seed_file, tmp_path):
        """预置部分进度后，只应处理剩余条目"""
        task_id = AugmentorPipeline.build_task_id(seed_file)
        checkpoint = pipeline.checkpoint_manager.create_checkpoint(task_id, 5)
        for index in (0, 1, 2):
            pipeline.checkpoint_manager.update_progress(index, True)
        pipeline.checkpoint_manager.save_checkpoint()
        assert checkpoint.total_items == 5

        output = tmp_path / "out_resume.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )

        # 仅处理索引 3、4，各生成 3 个变体
        assert report["output_count"] == 6
        assert report["progress"]["processed_items"] == 5

    def test_rerun_reuses_previous_output_without_data_loss(self, pipeline, seed_file, tmp_path):
        """重复运行不应把上一轮结果覆盖为空"""
        output = tmp_path / "out_rerun.json"
        first = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert first["output_count"] == 15

        second = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )

        assert second["output_count"] == 15
        with open(output, 'r', encoding='utf-8') as f:
            assert len(json.load(f)) == 15


class TestExportAndAnalyze:
    """导出与分析"""

    def test_export_selected_formats(self, pipeline, seed_file, tmp_path):
        """指定格式导出需只产出对应文件"""
        output_dir = tmp_path / "exports"
        results = pipeline.export_dataset(seed_file, str(output_dir), ["jsonl", "alpaca"])

        assert set(results.keys()) == {"jsonl", "alpaca"}
        for path in results.values():
            assert Path(path).exists()

    def test_export_all_formats(self, pipeline, seed_file, tmp_path):
        """未指定格式时导出全部格式"""
        results = pipeline.export_dataset(seed_file, str(tmp_path / "all"))

        assert len(results) >= 5

    def test_export_accepts_public_enum_members(self, pipeline, seed_file, tmp_path):
        """公开的 ExportFormat 成员必须能直接传入，且文件名不得带类名

        修复前 `augmentor.ExportFormat` 的成员会被 `Exporter` 以
        `ValueError: ... is not a valid ExportFormat` 拒绝（值相同也拒）。
        归一化之后还要保证文件名是 `train_data_chatml.json`，而不是 f-string
        渲染枚举成员得到的 `train_data_ExportFormat.CHATML.json`。
        """
        import augmentor

        results = pipeline.export_dataset(
            seed_file, str(tmp_path / "enum"), [augmentor.ExportFormat.CHATML]
        )

        assert set(results.keys()) == {"chatml"}
        path = Path(results["chatml"])
        assert path.is_file()
        assert path.name == "train_data_chatml.json"

    def test_analyze_dataset(self, pipeline, seed_file):
        """分析需返回覆盖分析、统计与去重报告三部分"""
        result = pipeline.analyze_dataset(seed_file)

        assert "coverage_analysis" in result
        assert "statistics" in result
        assert "dedup_report" in result
        assert result["coverage_analysis"]["total_items"] == 5


class TestVisualizeDataset:
    """可视化测试"""

    def test_visualize_returns_dict(self, pipeline, seed_file, tmp_path, monkeypatch):
        """可视化应返回路径字典，并把配置里的出图清单传下去"""
        recorder = _RecordingVisualizer()
        monkeypatch.setattr(pipeline, "visualizer", recorder)
        output_dir = tmp_path / "viz"
        result = pipeline.visualize_dataset(seed_file, str(output_dir))
        assert isinstance(result, dict)
        assert result == {"wordcloud": str(output_dir / "wordcloud.png")}
        assert recorder.calls[0]["types"] == pipeline.config.visualization.types
        assert len(recorder.calls[0]["items"]) == 5

    def test_visualize_creates_output_dir(self, pipeline, seed_file, tmp_path, monkeypatch):
        """可视化落点目录按调用参数交给可视化器（首次写图时才建目录）"""
        recorder = _RecordingVisualizer()
        monkeypatch.setattr(pipeline, "visualizer", recorder)
        output_dir = tmp_path / "viz_new"
        pipeline.visualize_dataset(seed_file, str(output_dir))
        assert recorder.calls[0]["output_dir"] == output_dir

    def test_visualize_with_empty_dataset(self, pipeline, tmp_path, monkeypatch):
        """空数据集可视化不应报错"""
        recorder = _RecordingVisualizer()
        monkeypatch.setattr(pipeline, "visualizer", recorder)
        empty_file = tmp_path / "empty.json"
        empty_file.write_text("[]", encoding="utf-8")
        result = pipeline.visualize_dataset(str(empty_file), str(tmp_path / "viz"))
        assert isinstance(result, dict)
        assert recorder.calls[0]["items"] == []


class _RecordingVisualizer:
    """记录 visualize_dataset 传下来的目录/条目/出图清单（不依赖可选绘图库）"""

    def __init__(self):
        self.output_dir = Path(".")
        self.calls = []

    def generate_all_visualizations(self, items, **kwargs):
        self.calls.append({
            "items": list(items),
            "types": kwargs.get("types"),
            "output_dir": self.output_dir,
        })
        return {"wordcloud": str(self.output_dir / "wordcloud.png")}


class TestModelBackendNone:
    """模型后端不可用降级测试"""

    def test_augment_seed_without_backend(self, pipeline):
        """无模型后端时增强应返回空列表"""
        pipeline.model_backend = None
        variants = pipeline.augment_seed(
            {"instruction": "问题", "output": "回答"},
            use_quality_check=False
        )
        assert variants == []

    def test_augment_dataset_without_backend(self, pipeline, seed_file, tmp_path):
        """无模型后端时数据集增强应正常完成"""
        pipeline.model_backend = None
        output = tmp_path / "out_no_backend.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert report["output_count"] == 0

    def test_process_single_item_without_backend_is_a_failure(self, pipeline):
        """无模型后端时单条结果必须记失败，而不是空成功

        改前 `_generate_variants` 回空列表、调用方原样记成功 ⇒ 断点 3/3、
        failed_items 0、产物 []，报告里连一条错误都没有。
        """
        from queue import Queue

        pipeline.model_backend = None
        mailbox = Queue()
        errors = []
        pipeline._process_single_item(
            2, {"instruction": "问题", "output": "回答"},
            use_quality_check=False, result_queue=mailbox, errors=errors,
        )
        assert mailbox.get() == (2, False, [])
        assert [e["error_type"] for e in errors] == ["ModelNotConfiguredError"]

    def test_augment_dataset_without_backend_marks_each_item_failed(
            self, pipeline, seed_file, tmp_path):
        """无模型后端时每条种子都进错误明细（改前 errors 恒为空）"""
        pipeline.model_backend = None
        output = tmp_path / "out_no_backend_errors.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert report["output_count"] == 0
        assert len(report["errors"]) == 5
        assert {e["error_type"] for e in report["errors"]} == {
            "ModelNotConfiguredError"}
        if Path(output).exists():
            assert json.loads(Path(output).read_text(encoding="utf-8")) == []


class TestExportAndAnalyzeExtended:
    """导出与分析扩展测试"""

    def test_export_to_custom_dir(self, pipeline, seed_file, tmp_path):
        """导出到自定义目录"""
        custom_dir = tmp_path / "custom_exports"
        results = pipeline.export_dataset(seed_file, str(custom_dir), ["jsonl"])
        assert Path(results["jsonl"]).parent == custom_dir

    def test_analyze_returns_complete_stats(self, pipeline, seed_file):
        """分析应返回完整的统计信息"""
        result = pipeline.analyze_dataset(seed_file)
        stats = result["statistics"]
        assert "total_items" in stats
        assert "avg_length" in stats
        assert stats["total_items"] == 5


class TestPipelineInitFailure:
    """管道初始化失败测试"""

    def test_model_backend_init_failure(self, tmp_path, monkeypatch):
        """模型后端初始化失败时应降级"""
        config = load_config(str(AI_DIR / "config.yaml"))
        config.versioning.storage_dir = str(tmp_path / "versions")
        
        def fail_create(*args, **kwargs):
            raise RuntimeError("API key missing")
        
        monkeypatch.setattr("augmentor.pipeline.create_model_backend", fail_create)
        instance = AugmentorPipeline(config)
        assert instance.model_backend is None
        assert not hasattr(instance, "context_augmentor")
        assert not hasattr(instance, "expander")  # L341/A273：公开属性面已缩


class TestRetryKnobWiring:
    """配置文件的重试旋钮 → 模型后端（A64 接线）

    `augmentation.max_retries` / `retry_delay` 曾长期是死旋钮：字段在、默认值在、
    配置文件里改得动，但没有任何消费者。这两个测试分别钉住「接上了」和
    「接上的同时不越界」。
    """

    @staticmethod
    def _capture_backend_factory(monkeypatch):
        captured = {}

        def fake_create(model_config, **kwargs):
            captured.update(kwargs)
            return None

        monkeypatch.setattr("augmentor.pipeline.create_model_backend", fake_create)
        return captured

    def test_augmentation_retry_knobs_reach_the_factory(self, tmp_path, monkeypatch):
        captured = self._capture_backend_factory(monkeypatch)
        config = load_config(str(AI_DIR / "config.yaml"))
        config.augmentation.max_retries = 7
        config.augmentation.retry_delay = 3.5
        config.versioning.storage_dir = str(tmp_path / "versions")

        AugmentorPipeline(config)

        assert captured["default_attempts"] == 7
        assert captured["default_retry_delay"] == 3.5

    def test_zero_knobs_are_forwarded_as_zero(self, tmp_path, monkeypatch):
        """0 必须原样送到后端：它是「只调用一次」，不是「没配」"""
        captured = self._capture_backend_factory(monkeypatch)
        config = load_config(str(AI_DIR / "config.yaml"))
        config.augmentation.max_retries = 0
        config.augmentation.retry_delay = 0
        config.versioning.storage_dir = str(tmp_path / "versions")

        AugmentorPipeline(config)

        assert captured["default_attempts"] == 0
        assert captured["default_retry_delay"] == 0

    @pytest.mark.parametrize("field,bad", [
        ("max_retries", -1),
        ("max_retries", 1.5),
        ("retry_delay", -2.0),
        ("retry_delay", float("nan")),
        ("retry_delay", "1s"),
    ])
    def test_out_of_range_knobs_fail_loud_instead_of_disabling_the_backend(
        self, tmp_path, field, bad
    ):
        """越界旋钮不能被「后端不可用」的降级掩盖：报错必须指名是哪个字段

        `create_model_backend` 外面那层 try/except 的既定语义是「模型没配好就
        降级」，判据若放在 try 里面，用户写坏的 `max_retries` 会表现为整个模型
        能力凭空消失。
        """
        config = load_config(str(AI_DIR / "config.yaml"))
        setattr(config.augmentation, field, bad)
        config.versioning.storage_dir = str(tmp_path / "versions")

        with pytest.raises(DataValidationError, match=f"augmentation.{field}"):
            AugmentorPipeline(config)


    def test_wait_budget_knobs_reach_the_factory(self, tmp_path, monkeypatch):
        """A73 + A75：两副封顶的配置面必须一路送到后端

        接线前实测（Temp `l49_probe.py`）：`retry.MAX_RETRY_AFTER` 是写死的常数，
        429 + `Retry-After: 3000` 一律睡 300 s，配置里写了也不听；`jitter` 更是只有
        `compute_delay` 的形参、没有任何调用方传它。
        """
        captured = self._capture_backend_factory(monkeypatch)
        config = load_config(str(AI_DIR / "config.yaml"))
        config.augmentation.max_retry_wait = 45.0
        config.augmentation.retry_jitter = 0.5
        config.versioning.storage_dir = str(tmp_path / "versions")

        AugmentorPipeline(config)

        assert captured["default_max_retry_wait"] == 45.0
        assert captured["default_retry_jitter"] == 0.5

    def test_untouched_config_keeps_the_promised_pair(self, tmp_path, monkeypatch):
        """出厂 `config.yaml` 的档位 = 文档承诺：300 s / 不抖 ⇒ 老配置零行为变化"""
        from augmentor import MAX_RETRY_AFTER

        captured = self._capture_backend_factory(monkeypatch)
        config = load_config(str(AI_DIR / "config.yaml"))
        config.versioning.storage_dir = str(tmp_path / "versions")

        AugmentorPipeline(config)

        assert captured["default_max_retry_wait"] == MAX_RETRY_AFTER
        assert captured["default_retry_jitter"] == 0.0

    @pytest.mark.parametrize("field,bad", [
        ("max_retry_wait", -1.0),
        ("max_retry_wait", 301.0),
        ("max_retry_wait", float("inf")),
        ("max_retry_wait", True),
        ("retry_jitter", 1.5),
        ("retry_jitter", -0.1),
        ("retry_jitter", "0.5"),
    ])
    def test_wait_budget_knobs_fail_at_construction_not_as_a_degradation(
        self, tmp_path, field, bad
    ):
        """放大 300 s 承诺 / 坏抖动必须建管道时就响

        与 `test_out_of_range_knobs_fail_loud_instead_of_disabling_the_backend` 同一条
        理由：判据若在 `create_model_backend` 那层 try 里面，写坏的档位会表现为整个模型
        能力凭空消失；这里要的是指名字段的报错。
        """
        config = load_config(str(AI_DIR / "config.yaml"))
        setattr(config.augmentation, field, bad)
        config.versioning.storage_dir = str(tmp_path / "versions")

        with pytest.raises(DataValidationError, match=f"augmentation.{field}"):
            AugmentorPipeline(config)


class TestGenerateVariantsException:
    """_generate_variants 异常测试"""

    def test_generate_variants_returns_empty_on_exception(self, pipeline):
        """_generate_variants 异常时应返回空列表"""
        pipeline.model_backend = None
        result = pipeline._generate_variants({"instruction": "q", "output": "a"})
        assert result == []


class TestProcessSingleItem:
    """_process_single_item 测试"""

    def test_process_single_item_success(self, pipeline, tmp_path):
        """成功处理单条数据"""
        from queue import Queue
        queue = Queue()
        item = {"instruction": "如何申请入住", "output": "通过App申请"}
        pipeline._process_single_item(0, item, use_quality_check=False, result_queue=queue)
        idx, success, variants = queue.get()
        assert success is True
        assert isinstance(variants, list)

    def test_process_single_item_with_quality_check(self, pipeline, tmp_path):
        """质量检查模式处理单条数据"""
        from queue import Queue
        queue = Queue()
        item = {"instruction": "如何申请入住", "output": "通过App申请"}
        pipeline._process_single_item(0, item, use_quality_check=True, result_queue=queue)
        idx, success, variants = queue.get()
        assert success is True

    def test_process_single_item_exception(self, pipeline, tmp_path):
        """处理单条数据异常时应记录失败"""
        from queue import Queue
        queue = Queue()
        pipeline.model_backend = None
        # Force an exception by making _generate_variants fail
        pipeline._generate_variants = lambda x: 1/0
        pipeline._process_single_item(0, {"instruction": "q"}, False, queue)
        idx, success, variants = queue.get()
        assert success is False
        assert variants == []


class TestAugmentDatasetExtended:
    """数据集增强扩展测试"""

    def test_augment_dataset_parallel_with_checkpoint(self, pipeline, seed_file, tmp_path):
        """并行模式 + 断点续传"""
        output = tmp_path / "out_parallel_ckpt.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=True
        )
        assert report["output_count"] == 15
        assert report["progress"] is not None

    def test_augment_dataset_serial_exception_handling(self, pipeline, seed_file, tmp_path):
        """串行模式异常处理"""
        call_count = [0]
        original_augment = pipeline.augment_seed
        def failing_augment(*args, **kwargs):
            call_count[0] += 1
            if call_count[0] == 2:
                raise RuntimeError("Simulated failure")
            return original_augment(*args, **kwargs)
        pipeline.augment_seed = failing_augment
        
        output = tmp_path / "out_serial_exc.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        # Should still complete despite one failure
        assert report["input_count"] == 5

    def test_augment_dataset_with_quality_check(self, pipeline, seed_file, tmp_path):
        """质量检查模式"""
        output = tmp_path / "out_quality.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=False
        )
        assert report["quality_check"] is True

    def test_augment_seed_quality_check_filters(self, pipeline, monkeypatch):
        """质量检查只留通过的变体，且三条候选都过了闸（不是「原样返回」）"""
        from augmentor.quality import QualityScore

        seen = []

        def fake_batch_score(items, existing_generated=None, include_semantic=True):
            seen.append(len(items))
            return [
                QualityScore(0.0, 0.0, 0.0, 1.0 if i == 0 else 0.0, i == 0)
                for i in range(len(items))
            ]

        monkeypatch.setattr(pipeline.quality_scorer, "batch_score", fake_batch_score)
        variants = pipeline.augment_seed(
            {"instruction": "如何申请入住安居乐寓？", "output": "通过App申请"},
            use_quality_check=True
        )

        assert seen == [3], "假模型给三条候选，质量闸应当对三条都打分"
        assert [v["instruction"] for v in variants] == ["变体问题 0"]


class TestPipelineExtended:
    """AugmentorPipeline 扩展测试"""

    def test_augment_seed_returns_variants(self, pipeline):
        """增强种子返回变体"""
        variants = pipeline.augment_seed(
            {"instruction": "测试问题", "output": "测试回答"}
        )
        assert isinstance(variants, list)

    def test_augment_seed_empty_response(self, pipeline):
        """空响应增强种子"""
        pipeline.model_backend.raw_response = "[]"
        variants = pipeline.augment_seed(
            {"instruction": "测试问题", "output": "测试回答"}
        )
        assert variants == []

    def test_augment_seed_invalid_json(self, pipeline):
        """无效 JSON 响应增强种子"""
        pipeline.model_backend.raw_response = "not json"
        variants = pipeline.augment_seed(
            {"instruction": "测试问题", "output": "测试回答"}
        )
        assert variants == []

    def test_generate_variants_single(self, pipeline):
        """生成单个变体"""
        pipeline.model_backend.raw_response = json.dumps(
            [{"instruction": "变体问题", "output": "变体回答"}],
            ensure_ascii=False
        )
        from queue import Queue
        queue = Queue()
        pipeline._process_single_item(
            0, {"instruction": "问题", "output": "回答"},
            use_quality_check=False, result_queue=queue
        )
        idx, success, variants = queue.get()
        assert success is True
        assert len(variants) == 1


class TestPipelineExtended2:
    """AugmentorPipeline 扩展测试 - 第二轮"""

    def test_augment_dataset_full_pipeline(self, pipeline, seed_file, tmp_path):
        """完整流水线测试"""
        output = tmp_path / "full.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=True,
            use_dedup=True, use_parallel=True
        )
        assert "input_count" in report
        assert "output_count" in report
        assert "dedup" in report
        assert "parallel" in report
        assert report.get("dedup") is True
        assert report.get("parallel") is True

    def test_augment_seed_quality_check_disabled(self, pipeline):
        """禁用质量检查"""
        variants = pipeline.augment_seed(
            {"instruction": "测试问题", "output": "测试回答"},
            use_quality_check=False
        )
        assert isinstance(variants, list)

    def test_augment_dataset_parallel_only(self, pipeline, seed_file, tmp_path):
        """仅并行模式"""
        output = tmp_path / "parallel_only.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=True
        )
        assert report.get("parallel") is True

    def test_augment_dataset_serial_only(self, pipeline, seed_file, tmp_path):
        """仅串行模式"""
        output = tmp_path / "serial_only.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert report.get("parallel") is False

    def test_augment_dataset_dedup_only(self, pipeline, seed_file, tmp_path):
        """仅去重模式"""
        output = tmp_path / "dedup_only.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=True, use_parallel=False
        )
        assert report.get("dedup") is True

    def test_process_single_item_model_failure(self, pipeline, monkeypatch):
        """_generate_variants 失败时应向队列推送失败结果而不是崩溃"""
        from queue import Queue

        def boom(item):
            raise RuntimeError("model down")

        monkeypatch.setattr(pipeline, "_generate_variants", boom)
        queue = Queue()
        pipeline._process_single_item(0, {"instruction": "q", "output": "a"},
                                      use_quality_check=False, result_queue=queue)
        idx, success, variants = queue.get()
        assert idx == 0
        assert success is False
        assert variants == []

    def test_process_single_item_quality_filters(self, pipeline, monkeypatch):
        """质量检查应过滤掉 passed=False 的变体"""
        from queue import Queue
        pipeline.model_backend.raw_response = json.dumps(
            [{"instruction": "变体", "output": "回答"}], ensure_ascii=False
        )

        class FailScorer:
            def score(self, original, generated, output):
                return type("S", (), {
                    "passed": False,
                    "total_score": 0.1,
                    "to_dict": lambda self: {}
                })()

        pipeline.quality_scorer = FailScorer()
        queue = Queue()
        pipeline._process_single_item(0, {"instruction": "q", "output": "a"},
                                      use_quality_check=True, result_queue=queue)
        idx, success, variants = queue.get()
        assert success is True
        assert variants == []

    def test_augment_seed_quality_filter_rebuilds_items(self, pipeline):
        """augment_seed 质量过滤后应重建 instruction/input/output 结构"""
        pipeline.model_backend.raw_response = json.dumps(
            [{"instruction": "保留的变体", "output": "回答"}], ensure_ascii=False
        )
        variants = pipeline.augment_seed(
            {"instruction": "保留的变体", "output": "回答"},
            use_quality_check=True
        )
        for v in variants:
            assert set(v.keys()) == {"instruction", "input", "output"}

    def test_generate_variants_exception_returns_empty(self, pipeline):
        """_generate_variants 异常时应返回空列表"""
        pipeline.model_backend.raw_response = "invalid-json"
        assert pipeline._generate_variants({"instruction": "q", "output": "a"}) == []

    def test_augment_dataset_serial_mode(self, pipeline, seed_file, tmp_path):
        """串行模式增强"""
        output = tmp_path / "out_serial.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert report["output_count"] == 15

    def test_augment_dataset_with_dedup(self, pipeline, seed_file, tmp_path):
        """去重模式增强"""
        output = tmp_path / "out_dedup.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=True, use_parallel=False
        )
        assert report["output_count"] >= 0

    def test_augment_dataset_checkpoint_resume(self, pipeline, seed_file, tmp_path):
        """断点续传"""
        output = tmp_path / "out_resume.json"
        report1 = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        report2 = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert report2["output_count"] == report1["output_count"]

    def test_augment_seed_with_existing_generated(self, pipeline):
        """带已有生成的增强"""
        variants = pipeline.augment_seed(
            {"instruction": "测试问题", "output": "测试回答"},
            existing_generated=["已有问题1", "已有问题2"]
        )
        assert isinstance(variants, list)

    def test_augment_dataset_report_fields(self, pipeline, seed_file, tmp_path):
        """报告字段完整性"""
        output = tmp_path / "out_fields.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False
        )
        assert "input_count" in report
        assert "output_count" in report
        assert "task_id" in report


class _RecordingScorer:
    """记录调用的替身 scorer：把多样性过滤还原为它的唯一语义

    真实 scorer 的多样性分依赖嵌入模型、数值随环境漂；替身把
    「与 existing_generated 重复/过近的变体被丢」还原成可确定性
    观测的形状——本处要钉的是「过滤发不发生」，不是分数多少。
    """

    def __init__(self):
        self.score_existing_args = []   # 并行路 score() 收到的 existing
        self.filter_existing_args = []  # 串行路 filter_by_quality() 收到的 existing

    def score(self, original, generated, output, existing_generated=None):
        from types import SimpleNamespace
        self.score_existing_args.append(existing_generated)
        return SimpleNamespace(passed=generated not in (existing_generated or []))

    def filter_by_quality(self, items, existing_generated=None):
        self.filter_existing_args.append(existing_generated)
        existing = set(existing_generated or [])
        return [i for i in items if i["generated"] not in existing]


class TestParallelSerialDivergencePin:
    """2026-10-24 登记：并行/串行两条路径的多样性过滤口径分歧，钉住现状

    # 分歧本体

    同一配置、同一条种子、同一个 `existing_generated`：

    - **串行路**（`augment_seed` → `filter_by_quality`）：多样性过滤生效，
      与已生成集合重复的变体被丢；
    - **并行路**（`_process_single_item` → `score`）：**不传** existing，
      多样性过滤整支缺席，重复变体原样进产物。

    `use_parallel=True/False` 因此产出不同口径的数据集。是否对齐是产品
    决策（并行路要跨线程共享 existing 集合并加锁），本类只钉住差异本身，
    防止它在无人决定的情况下静默漂移；对齐时请连同本类一起改。
    """

    def test_parallel_path_drops_diversity_filter_serial_keeps_it(self, pipeline, monkeypatch):
        scorer = _RecordingScorer()
        monkeypatch.setattr(pipeline, "quality_scorer", scorer)

        seed = {"instruction": "原始问题", "input": "", "output": "原始回答"}
        existing = ["变体问题 0"]  # FakeModelBackend 固定产出的第一条变体

        # 并行路：_process_single_item 的形态（邮箱取结果）
        import queue as _queue
        q = _queue.Queue()
        pipeline._process_single_item(0, seed, True, q, None)
        _, ok, parallel_out = q.get()
        assert ok, "并行路处理应成功"

        # 串行路：augment_seed 的形态
        serial_out = pipeline.augment_seed(
            seed, use_quality_check=True, existing_generated=existing
        )

        parallel_texts = [v["instruction"] for v in parallel_out]
        serial_texts = [v["instruction"] for v in serial_out]

        # 分歧本体：existing 里的变体，串行路丢、并行路留
        assert "变体问题 0" not in serial_texts, "串行路应过滤 existing 里的重复变体"
        assert "变体问题 0" in parallel_texts, "并行路不过多样性过滤，应原样保留"
        # call 级证据：并行路根本没把 existing 传给 scorer
        assert scorer.filter_existing_args == [existing], "串行路应收到 existing"
        assert scorer.score_existing_args, "并行路应调过 score()"
        assert all(a is None for a in scorer.score_existing_args), \
            "并行路调 score() 时未传 existing_generated——分歧的根"


class TestProgressQualityScore:
    """质量检查启用时，断点进度应写入真实平均质量分，而不是恒为 0。"""

    def test_parallel_progress_records_average_quality_score(
        self, pipeline, seed_file, tmp_path, monkeypatch
    ):
        """并行路径逐条打分后，进度均值应等于各候选总分的平均。"""
        from augmentor.quality import QualityScore

        totals = {"变体问题 0": 0.9, "变体问题 1": 0.3, "变体问题 2": 0.6}
        threshold = pipeline.quality_scorer.threshold

        def fake_score(original, generated, output, existing_generated=None,
                       include_semantic=True):
            total = totals[generated]
            return QualityScore(0.0, 0.0, 0.0, total, total >= threshold)

        monkeypatch.setattr(pipeline.quality_scorer, "score", fake_score)
        output = tmp_path / "parallel_quality.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=True,
            use_dedup=False, use_parallel=True
        )

        assert report["output_count"] == 10
        assert report["progress"]["avg_quality_score"] == pytest.approx(0.6)

    def test_serial_progress_records_average_quality_score(
        self, pipeline, seed_file, tmp_path, monkeypatch
    ):
        """串行路径批量打分后，进度均值应等于各候选总分的平均。"""
        from augmentor.quality import QualityScore

        threshold = pipeline.quality_scorer.threshold

        def fake_batch_score(items, existing_generated=None,
                             include_semantic=True):
            totals = [0.9, 0.3, 0.6][:len(items)]
            return [
                QualityScore(0.0, 0.0, 0.0, total, total >= threshold)
                for total in totals
            ]

        monkeypatch.setattr(
            pipeline.quality_scorer, "batch_score", fake_batch_score
        )
        output = tmp_path / "serial_quality.json"
        report = pipeline.augment_dataset(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=True,
            use_dedup=False, use_parallel=False
        )

        assert report["output_count"] == 10
        assert report["progress"]["avg_quality_score"] == pytest.approx(0.6)

    def test_async_progress_records_average_quality_score(
        self, pipeline, seed_file, tmp_path, monkeypatch
    ):
        """异步路径同样应把候选平均质量分写入断点进度。"""
        import asyncio

        from augmentor.quality import QualityScore

        threshold = pipeline.quality_scorer.threshold

        def fake_score(original, generated, output, existing_generated=None,
                       include_semantic=True):
            total = 0.75
            return QualityScore(0.0, 0.0, 0.0, total, total >= threshold)

        monkeypatch.setattr(pipeline.quality_scorer, "score", fake_score)
        output = tmp_path / "async_quality.json"
        report = asyncio.run(pipeline.augment_async(
            seed_file, str(output),
            use_checkpoint=True, use_quality_check=True,
            use_dedup=False, max_workers=2
        ))

        task_id = pipeline.build_task_id(seed_file)
        progress = pipeline.checkpoint_manager.get_progress(
            pipeline.checkpoint_manager.load_checkpoint(task_id)
        )
        assert report["output_count"] == 15
        assert progress["avg_quality_score"] == pytest.approx(0.75)
