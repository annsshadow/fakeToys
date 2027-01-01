# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""aug-data 任务开放 issue 回归测试集（逐条标注 issue 号）"""

import json
from pathlib import Path
from types import SimpleNamespace

import pytest

from augmentor import dedup as dedup_mod
from augmentor.dedup import Deduplicator
from augmentor.streaming import StreamProcessor
from augmentor.exceptions import DataValidationError


class _ChunkReader:
    """按固定块大小产出内存数据块，用于模拟流式读取"""

    def __init__(self, items, chunk_size):
        self._items = list(items)
        self._chunk_size = chunk_size
        self.total_count = len(self._items)

    def read_chunks(self):
        for i in range(0, len(self._items), self._chunk_size):
            yield list(self._items[i:i + self._chunk_size])


def _stream_dedup(items, chunk_size, monkeypatch, threshold=0.9):
    monkeypatch.setattr(dedup_mod.model_manager, "get_sentence_model", lambda: "fallback")
    d = Deduplicator(threshold=threshold)
    captured = []
    def collecting_processor(chunk):
        out = d.deduplicate_and_filter_stream(chunk)
        captured.extend(out)
        return out
    StreamProcessor(_ChunkReader(items, chunk_size), collecting_processor).process()
    return captured


@pytest.mark.parametrize("chunk_size", [1, 2, 3, 1000])
def test_issue666_cross_chunk_exact_duplicate(chunk_size, monkeypatch):
    """#666 相同记录跨块只保留首次出现，不随块大小变化"""
    a = {"instruction": "hello world", "output": "first"}
    b = {"instruction": "hello world", "output": "second"}
    out = _stream_dedup([a, b], chunk_size, monkeypatch)
    assert out == [a]


@pytest.mark.parametrize("chunk_size", [1, 2, 1000])
def test_issue666_separated_and_same_chunk_duplicates(chunk_size, monkeypatch):
    """#666 同块 / 相邻块 / 相隔多块重复与无重复对照，保留首次出现顺序"""
    items = [
        {"instruction": "alpha one", "output": "1"},
        {"instruction": "beta two", "output": "2"},
        {"instruction": "alpha one", "output": "dup-of-1"},
        {"instruction": "gamma three", "output": "3"},
        {"instruction": "beta two", "output": "dup-of-2"},
        {"instruction": "delta four", "output": "4"},
    ]
    out = _stream_dedup(items, chunk_size, monkeypatch)
    assert out == [items[0], items[1], items[3], items[5]]


@pytest.mark.parametrize("chunk_size", [1, 2, 1000])
def test_issue666_no_duplicates_unchanged(chunk_size, monkeypatch):
    """#666 无重复对照：块大小不应改变输出条数与次序"""
    items = [
        {"instruction": "cat food", "output": "1"},
        {"instruction": "dog food", "output": "2"},
        {"instruction": "bird seed", "output": "3"},
    ]
    assert _stream_dedup(items, chunk_size, monkeypatch) == items


@pytest.mark.parametrize("chunk_size", [1, 2, 1000])
def test_issue666_near_duplicate_across_chunks(chunk_size, monkeypatch):
    """#666 阈值内近似重复跨块也应被过滤"""
    items = [
        {"instruction": "how to bake an apple pie", "output": "1"},
        {"instruction": "unrelated topic", "output": "2"},
        {"instruction": "how to bake an apple pie", "output": "3"},
    ]
    out = _stream_dedup(items, chunk_size, monkeypatch, threshold=0.8)
    assert [i["output"] for i in out] == ["1", "2"]

# ============ #667 离线质量筛选不应自比较 ============

ISSUE667_ITEM = {"instruction": "小猫吃什么", "output": "太空海洋"}


def _issue667_config():
    from types import SimpleNamespace
    return SimpleNamespace(
        quality=SimpleNamespace(threshold=0.6, weights=None),
        dedup=SimpleNamespace(threshold=0.9),
    )


def _issue667_file(tmp_path):
    path = tmp_path / "issue667.json"
    path.write_text(json.dumps([ISSUE667_ITEM], ensure_ascii=False), encoding="utf-8")
    return path


def test_issue667_offline_scoring_helper_skips_semantic():
    """#667 离线评分只构造 generated/output，并按契约跳过语义维度"""
    from augmentor.quality import QualityScorer, build_offline_scoring_items, score_offline_items

    assert build_offline_scoring_items([ISSUE667_ITEM]) == [
        {"generated": "小猫吃什么", "output": "太空海洋"}
    ]
    scores = score_offline_items(QualityScorer(threshold=0.6), [ISSUE667_ITEM])
    assert len(scores) == 1
    assert scores[0].semantic_evaluated is False
    assert scores[0].total_score == pytest.approx(3 / 7, abs=1e-4)
    assert scores[0].passed is False


def test_issue667_cli_quality_rejects_self_comparison(tmp_path):
    """#667 CLI quality 过滤不把 instruction 当原始种子问题"""
    from types import SimpleNamespace
    from augmentor.cli.commands.quality import run_quality

    src = _issue667_file(tmp_path)
    out = tmp_path / "filtered.json"
    run_quality(SimpleNamespace(input=str(src), output=str(out), report=None), _issue667_config())
    assert json.loads(out.read_text(encoding="utf-8")) == []


def test_issue667_cli_stream_quality_rejects_self_comparison(tmp_path):
    """#667 CLI stream --operation quality 不把 instruction 当原始种子问题"""
    from types import SimpleNamespace
    from augmentor.cli.commands.pipeline import run_stream

    src = _issue667_file(tmp_path)
    out = tmp_path / "streamed.jsonl"
    run_stream(
        SimpleNamespace(operation="quality", input=str(src), output=str(out), chunk_size=1000),
        _issue667_config(),
    )
    assert out.read_text(encoding="utf-8").strip() == ""


def test_issue667_api_quality_evaluate_rejects_self_comparison(tmp_path):
    """#667 /api/quality/evaluate 不把 instruction 当原始种子问题"""
    import asyncio
    from api.routes import quality as quality_route

    src = _issue667_file(tmp_path)
    result = asyncio.run(quality_route.evaluate_quality(quality_route.QualityRequest(input_file=str(src))))
    assert result["passed_samples"] == 0
    assert result["filtered_samples"] == 1


def test_issue667_api_system_stream_quality_rejects_self_comparison(tmp_path, monkeypatch):
    """#667 /api/system/stream quality 不把 instruction 当原始种子问题"""
    import asyncio
    from api.routes import system_ops

    src = _issue667_file(tmp_path)
    out = tmp_path / "sys_streamed.jsonl"
    monkeypatch.setattr(system_ops, "get_pipeline", lambda: SimpleNamespace(config=_issue667_config()))
    monkeypatch.setattr(system_ops, "resolve_data_path", lambda p, for_write=False: Path(p))
    report = asyncio.run(system_ops.system_stream(
        system_ops.StreamRequest(input_file=str(src), output_file=str(out), operation="quality")
    ))
    assert report["total_output"] == 0
    assert out.read_text(encoding="utf-8").strip() == ""


def test_issue667_comparison_and_benchmark_offline_scoring():
    """#667 对比指标与基准分数均不因自比较虚高"""
    from augmentor.comparison import DatasetComparator
    from augmentor.benchmark import QualityBenchmark

    metrics = DatasetComparator()._compute_quality_metrics([ISSUE667_ITEM])
    assert metrics["avg_score"] == pytest.approx(3 / 7, abs=1e-4)
    assert metrics["pass_rate"] == 0

    bench = QualityBenchmark(metrics=["avg_total_score", "pass_rate"])
    result = bench.run_benchmark([ISSUE667_ITEM])
    assert result["metrics"]["avg_total_score"] == pytest.approx(3 / 7, abs=1e-4)
    assert result["metrics"]["pass_rate"] == 0

# ============ #571-#575 聚合 / 泄漏 / 前端同名文件 ============

def test_issue571_multi_field_keys_preserve_boundaries():
    """#571 多字段键用元组保持字段边界，不因 || 拼接歧义误判重复"""
    from augmentor.aggregator import DataAggregator

    left = [{"a": "x||y", "b": "z"}]
    right = [{"a": "x", "b": "y||z"}]
    agg = DataAggregator(key_fields=["a", "b"])
    union = agg.aggregate_union({"L": left, "R": right})
    assert union.total_count == 2
    assert agg.aggregate_intersection({"L": left, "R": right}).total_count == 0
    consistent = DataAggregator(key_fields=["id"], value_fields=["a", "b"]).aggregate_consistent({
        "L": [{"id": 1, "a": "x||y", "b": "z"}],
        "R": [{"id": 1, "a": "x", "b": "y||z"}],
    })
    assert consistent.to_dict()["conflict_count"] > 0


@pytest.mark.parametrize("seed", [1, 8, 15])
def test_issue572_weighted_quota_backfill(seed):
    """#572 加权采样某源重复键耗尽时，缺额转给仍有候选的来源"""
    from augmentor.aggregator import DataAggregator

    datasets = {
        "A": [{"instruction": "A"}, {"instruction": "A"}],
        "B": [{"instruction": "B"}, {"instruction": "C"}, {"instruction": "D"}],
    }
    result = DataAggregator(random_state=seed).aggregate_weighted(datasets, target_size=4)
    assert result.total_count == 4
    assert {i["instruction"] for i in result.aggregated} == {"A", "B", "C", "D"}


def test_issue573_enhanced_comparator_multi_field_keys():
    """#573 多字段复合键保留字段边界，差异集不误报相同"""
    from augmentor.compare_enhanced import EnhancedComparator, diff_datasets

    a = [{"a": "x|y", "b": "z"}]
    b = [{"a": "x", "b": "y|z"}]
    result = EnhancedComparator().compare(a, b, key_fields=["a", "b"])
    assert result.metrics.common_items == 0
    assert result.metrics.similarity_score == 0
    diff = diff_datasets(a, b, key_fields=["a", "b"])
    assert len(diff["only_in_a"]) == 1
    assert len(diff["only_in_b"]) == 1


def test_issue574_blank_signatures_are_not_leaks():
    """#574 多字段全空白签名跳过，不凭分隔符报精确泄漏"""
    from augmentor.leakage import LeakageDetector

    train = [{"instruction": "", "output": "  ", "id": 1}]
    test = [{"instruction": "  ", "output": "", "id": 2}]
    report = LeakageDetector(fields=["instruction", "output"]).detect(train, test)
    assert report.exact_leaks == 0
    assert report.is_clean is True


def test_issue575_web_duplicate_filename_options_and_notice():
    """#575 数据管理页同名文件去重提示与唯一选项值（前端源码契约）"""
    src = Path(__file__).resolve().parents[2] / "web" / "src" / "pages" / "DataManagement.tsx"
    text = src.read_text(encoding="utf-8")
    assert "duplicateNameCounts" in text
    assert "selectableFiles" in text
    assert "多个数据目录下存在同名文件" in text


# ============ #603-#613 合并 / 采样 / 分层 / 搜索 / 高亮 ============

def test_issue603_merge_keeps_records_without_dedup_key():
    """#603 缺 instruction 的异构记录不构成重复，默认合并不误删"""
    from augmentor.dataset_ops import DatasetOperations

    a = [{"question": "Q1", "answer": "A1"}]
    b = [{"question": "Q2", "answer": "A2"}]
    merged, removed = DatasetOperations()._merge_and_count([a, b])
    assert merged == a + b
    assert removed == 0


@pytest.mark.parametrize("max_items,expected", [(None, 4), (0, 0), (2, 2), (99, 4)])
def test_issue604_merge_max_items_boundaries(max_items, expected):
    """#604 max_items 负数拒绝、0 一条不留、None 不截断"""
    from augmentor.dataset_ops import DatasetOperations, MergeConfig

    items = [{"instruction": str(i)} for i in range(4)]
    ops = DatasetOperations()
    assert len(ops.merge([items], MergeConfig(max_items=max_items))) == expected
    with pytest.raises(DataValidationError):
        ops.merge([items], MergeConfig(max_items=-1))


def test_issue605_split_file_rejects_bad_prefixes_before_writing(tmp_path):
    """#605 重复/缺失/过多前缀在首次写入前拒绝；正常三前缀总数守恒"""
    from augmentor.dataset_ops import DatasetOperations, SplitConfig

    src = tmp_path / "in.json"
    items = [{"instruction": str(i)} for i in range(9)]
    src.write_text(json.dumps(items), encoding="utf-8")
    ops = DatasetOperations()
    out_dir = tmp_path / "bad"
    for prefixes in [("train", "train", "test"), ("train", "val"), ("a", "b", "c", "d")]:
        with pytest.raises(DataValidationError):
            ops.split_file(str(src), str(out_dir), SplitConfig(shuffle=False), prefixes=prefixes)
    assert not out_dir.exists() or list(out_dir.iterdir()) == []
    good_dir = tmp_path / "good"
    receipt = ops.split_file(str(src), str(good_dir), SplitConfig(shuffle=False))
    assert len(receipt["splits"]) == 3
    assert sum(v["count"] for v in receipt["splits"].values()) == 9


def test_issue606_stratify_group_count_resets_between_samples(tmp_path):
    """#606 同实例先分层再随机采样，第二次分层组数回执归零"""
    from augmentor.dataset_ops import DatasetOperations, SampleConfig

    items = [{"instruction": str(i), "tag": i % 2} for i in range(8)]
    src = tmp_path / "in.json"
    src.write_text(json.dumps(items), encoding="utf-8")
    ops = DatasetOperations()
    first = ops.sample_file(str(src), str(tmp_path / "out1.json"),
                            SampleConfig(method="stratified", stratify_key="tag", size=4))
    assert first["stratify_group_count"] == 2
    second = ops.sample_file(str(src), str(tmp_path / "out2.json"),
                             SampleConfig(method="random", size=2))
    assert second["stratify_group_count"] == 0


@pytest.mark.parametrize("threshold,expected", [(0.79, 2), (0.8, 2), (0.81, 1)])
def test_issue607_fuzzy_threshold_boundary(threshold, expected):
    """#607 模糊阈值 0.8 恰为 4/5 相似度边界"""
    from augmentor.search_enhanced import EnhancedSearcher

    searcher = EnhancedSearcher([{"instruction": "abcde"}, {"instruction": "abcdf"}])
    res = searcher.search("abcde", method="fuzzy", fuzzy_threshold=threshold)
    assert res.total_matches == expected


def test_issue608_turkish_dotted_i_contains_and_fuzzy():
    """#608 土耳其语 İ 小写扩展后 contains 与 fuzzy 一致命中"""
    query = "İ"
    from augmentor.search_enhanced import EnhancedSearcher

    items = [{"instruction": "İ"}, {"instruction": "İabc"}]
    searcher = EnhancedSearcher(items)
    assert searcher.search(query, method="contains").total_matches == 2
    assert searcher.search(query, method="fuzzy", fuzzy_threshold=1.0).total_matches == 2
    assert searcher.search(query, method="fuzzy").total_matches == 2


def test_issue609_highlight_offsets_after_casefold_expansion():
    """#609 İ 的小写扩展不破坏高亮区间映射"""
    from augmentor.search_enhanced import EnhancedSearcher

    searcher = EnhancedSearcher([{"instruction": "İabc"}])
    res = searcher.search("abc", method="contains")
    assert res.highlights[0]["highlights"]["instruction"] == ("İ", "abc", "")


def test_issue610_stratified_groups_distinguish_zero_and_null():
    """#610 分层键区分 0 与 null（数值/字符串 'empty' 同理）"""
    from augmentor.dataset_ops import DatasetOperations, SampleConfig

    ops = DatasetOperations()
    items = [{"tag": 0}, {"tag": 0}, {"tag": 0}, {"tag": None}]
    out = ops.sample(items, SampleConfig(method="stratified", stratify_key="tag", size=2))
    assert ops._last_stratify_group_count == 2
    assert len(out) == 2
    strings = [{"tag": "empty"}, {"tag": "empty"}, {"tag": "empty"}, {"tag": ""}]
    ops.sample(strings, SampleConfig(method="stratified", stratify_key="tag", size=2))
    assert ops._last_stratify_group_count == 2


def test_issue611_splitter_keeps_empty_string_and_literal_empty_separate():
    """#611 分层划分中空串与字面 'empty' 各占一组"""
    from augmentor.data_splitter import DataSplitter

    items = [{"instruction": "", "tag": ""}, {"instruction": "a", "tag": "empty"},
             {"instruction": "b", "tag": ""}, {"instruction": "c", "tag": "empty"}]
    result = DataSplitter(0.5, 0.5, 0, seed=0, stratify_field="tag").split(items)
    assert len(result.train) == len(result.val) == 2
    for seg in (result.train, result.val):
        assert {i["tag"] for i in seg} == {"", "empty"}
    assert len(result.stratify_distribution) == 2


def test_issue612_non_scalar_stratify_key_reports_field_and_row(tmp_path):
    """#612 列表/对象分层键报字段与行号，API 400 而非 500"""
    from augmentor.dataset_ops import DatasetOperations, SampleConfig

    items = [{"tag": ["a"]}, {"tag": {"k": 1}}]
    with pytest.raises(DataValidationError) as exc:
        DatasetOperations().sample(items, SampleConfig(method="stratified", stratify_key="tag", size=1))
    assert "tag" in str(exc.value) and "0" in str(exc.value)


def test_issue613_invalid_sampling_config_rejected_even_for_zero_size():
    """#613 未知方法与空分层键即使 size=0 也报错；合法 random size=0 成功"""
    from augmentor.dataset_ops import DatasetOperations, SampleConfig

    ops = DatasetOperations()
    items = [{"instruction": "x"}]
    with pytest.raises(DataValidationError):
        ops.sample(items, SampleConfig(method="stratified", stratify_key="", ratio=0.1))
    with pytest.raises(DataValidationError):
        ops.sample(items, SampleConfig(method="unknown", size=0))
    assert ops.sample(items, SampleConfig(method="random", size=0)) == []


# ============ #637-#639 converter 大小写与 JSONL 解码 ============

@pytest.mark.parametrize("target_format", ["jsonl", "JSONL", "JsonL"])
def test_issue637_converter_format_names_case_insensitive(tmp_path, target_format):
    """#637 convert_file 对格式名大小写不敏感"""
    from augmentor.converter import convert_file

    src = tmp_path / "in.csv"
    src.write_text("instruction,output\nhello,world\n", encoding="utf-8")
    out = tmp_path / "out.jsonl"
    convert_file(str(src), str(out), source_format="csv", target_format=target_format)
    assert out.exists()
    assert [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()] == [{"instruction": "hello", "output": "world"}]


@pytest.mark.parametrize("source_format", ["csv", "CSV"])
def test_issue637_source_format_case_insensitive(tmp_path, source_format):
    """#637 source_format 大小写不敏感且 CSV 可读"""
    from augmentor.converter import convert_file

    src = tmp_path / "in.csv"
    src.write_text("instruction,output\nhello,world\n", encoding="utf-8")
    out = tmp_path / "out.jsonl"
    convert_file(str(src), str(out), source_format=source_format, target_format="jsonl")
    assert [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()] == [{"instruction": "hello", "output": "world"}]


@pytest.mark.parametrize("raw,expected", [
    ('"123"', ["123"]),
    ('"true"', ["true"]),
    ('"null"', ["null"]),
    ('"hello"', ["hello"]),
])
def test_issue638_jsonl_string_rows_decode_once(tmp_path, raw, expected):
    """#638 JSONL 字符串行只解码一次，不被二次 json.loads 拆字"""
    from augmentor.converter import convert_file

    src = tmp_path / "in.jsonl"
    src.write_text(raw + "\n", encoding="utf-8")
    out = tmp_path / "out.json"
    convert_file(str(src), str(out), source_format="jsonl", target_format="json")
    assert json.loads(out.read_text(encoding="utf-8")) == expected


def test_issue639_single_object_wrapped_as_one_record(tmp_path):
    """#639 单对象输入导出为含完整对象的一条 JSONL，而非键名"""
    from augmentor.converter import convert_file

    src = tmp_path / "in.json"
    src.write_text(json.dumps({"id": 1, "name": "A"}), encoding="utf-8")
    out = tmp_path / "out.jsonl"
    convert_file(str(src), str(out), source_format="json", target_format="jsonl")
    assert [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()] == [{"id": 1, "name": "A"}]


# ============ #658-#664 流式处理器契约 ============

def test_issue658_missing_input_preserves_existing_output(tmp_path):
    """#658 输入缺失时增强失败，已有输出文件内容逐字节保留"""
    from augmentor.streaming import StreamAugmentor

    out = tmp_path / "out.jsonl"
    out.write_text('{"id":1}\n', encoding="utf-8")
    before = out.read_bytes()
    aug = StreamAugmentor(str(tmp_path / "missing.jsonl"), str(out), lambda x: x)
    with pytest.raises(FileNotFoundError):
        aug.augment()
    assert out.read_bytes() == before


def test_issue659_repeated_json_stream_augment_is_valid_json(tmp_path):
    """#659 同一 JSON 输出增强器连续两次运行，第二次仍为合法 JSON"""
    import json as _json

    from augmentor.streaming import StreamAugmentor

    src = tmp_path / "in.json"
    src.write_text(_json.dumps([{"id": 1}, {"id": 2}]), encoding="utf-8")
    out = tmp_path / "out.json"
    aug = StreamAugmentor(str(src), str(out), lambda x: x, output_format="json")
    aug.augment()
    first = _json.loads(out.read_text(encoding="utf-8"))
    aug.augment()
    second = _json.loads(out.read_text(encoding="utf-8"))
    assert first == second == [{"id": 1}, {"id": 2}]


def test_issue660_append_jsonl_inserts_newline(tmp_path):
    """#660 追加模式写入无末尾换行的 JSONL 文件时自动补换行"""
    from augmentor.streaming import StreamReader, StreamWriter

    out = tmp_path / "out.jsonl"
    out.write_text('{"id":1}', encoding="utf-8")
    with StreamWriter(str(out), mode="a", format="jsonl") as w:
        w.write_chunk([{"id": 2}])
    chunks = list(StreamReader(str(out), chunk_size=10).read_chunks())
    assert chunks == [[{"id": 1}, {"id": 2}]]


def test_issue661_number_spanning_buffer_stays_intact(tmp_path):
    """#661 跨缓冲边界的数字不会被劈开"""
    from augmentor.streaming import StreamReader
    import os

    path = tmp_path / "big.json"
    path.write_text("[" + " " * 65534 + "12]", encoding="utf-8")
    r = StreamReader(str(path), chunk_size=1)
    assert list(r.read_chunks()) == [[12]]


def test_issue662_jsonl_read_all_returns_list(tmp_path):
    """#662 两行 JSONL read_chunks 与 read_all 一致，单行 read_all 为 list"""
    from augmentor.streaming import StreamReader

    out = tmp_path / "in.jsonl"
    out.write_text('{"id":1}\n{"id":2}\n', encoding="utf-8")
    r = StreamReader(str(out), chunk_size=10)
    assert list(r.read_chunks()) == [[{"id": 1}, {"id": 2}]]
    assert r.read_all() == [{"id": 1}, {"id": 2}]

    single = tmp_path / "single.jsonl"
    single.write_text('{"id":1}\n', encoding="utf-8")
    assert StreamReader(str(single), chunk_size=10).read_all() == [{"id": 1}]


def test_issue663_failed_json_stream_stays_unclosed(tmp_path):
    """#663 JSON 流写入中途失败后产物不闭合，空块不清除失败态"""
    from augmentor.streaming import StreamWriter

    out = tmp_path / "out.json"
    with StreamWriter(str(out), format="json") as w:
        w.write_chunk([{"x": 1}])
        with pytest.raises(TypeError):
            w.write_chunk([{"x": set()}])
        w.write_chunk([{"x": 3}])
        w.write_chunk([])
    text = out.read_text(encoding="utf-8")
    assert '"x": 3' not in text
    assert not text.rstrip().endswith("]")


def test_issue664_inplace_pop_counts_input_not_remaining():
    """#664 处理器原地 pop 时 processed 计输入条数、total_output 计剩余"""
    from augmentor.streaming import StreamProcessor

    reader = _ChunkReader([{"id": 1}, {"id": 2}], 10)
    def processor(chunk):
        chunk.pop()
        return chunk
    report = StreamProcessor(reader, processor).process()
    assert report["processed"] == 2
    assert report["total_output"] == 1


def test_issue782_unicode_line_separators_stay_inside_json_strings(tmp_path):
    """#782 U+2028/U+2029/U+0085 在 JSON 字符串中不被当成行界"""
    from augmentor.converter import convert_file

    text = "line1\u2028line2\u2029line3\u0085end"
    src = tmp_path / "in.json"
    src.write_text(json.dumps({"instruction": text}), encoding="utf-8")
    out = tmp_path / "out.jsonl"
    convert_file(str(src), str(out), source_format="json", target_format="jsonl")
    raw = out.read_text(encoding="utf-8")
    # U+2028/U+2029/U+0085 在 JSON 字符串中不应被当成行界；写出保持单行
    assert raw.count("\n") == 1
    obj = json.loads(raw.strip())
    assert obj["instruction"] == text


# ============ #720 异常值过滤非有限数值 ============

def test_issue720_outlier_ignores_non_finite_values():
    """#720 非有限数值按缺失处理，不影响有限值检测"""
    from augmentor.outlier import OutlierDetector

    items = [{'value': v} for v in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 1000.0]]
    items[0]['value'] = float('nan')
    items[1]['value'] = float('inf')
    detector = OutlierDetector(field='value', threshold=2.0)
    report = detector.detect(items)
    # 1000 应被检出为离群值（非有限值不应污染均值/标准差）
    outlier_values = [o['value'] for o in report.outliers]
    assert 1000.0 in outlier_values, f'1000 应被检出，outliers={outlier_values}'


def test_issue720_outlier_normal_detection_unaffected():
    """#720 正常离群检测不受非有限值影响"""
    from augmentor.outlier import OutlierDetector

    items = [{'value': float(v)} for v in [1, 2, 3, 4, 5, 6, 7, 8, 9, 1000]]
    items[2]['value'] = 'not-a-number'  # 非数字按缺失处理
    detector = OutlierDetector(field='value', threshold=2.0)
    report = detector.detect(items)
    assert any(o['value'] == 1000.0 for o in report.outliers)


def test_issue720_filter_removes_outliers():
    """#720 filter() 移除被标记的离群记录"""
    from augmentor.outlier import OutlierDetector

    items = [{'value': float(v)} for v in [1, 2, 3, 4, 5, 6, 7, 8, 9, 1000]]
    detector = OutlierDetector(field='value', threshold=2.0)
    kept = detector.filter(items)
    # 离群值 1000 被移除（filter 移除离群）
    assert not any(i.get('value') == 1000.0 for i in kept), f'1000 应被移除，kept={kept}'


# ============ #731 schema 布尔值类型校验 ============

def test_issue731_bool_rejected_for_numeric_types():
    """#731 数值类型规格拒绝 bool"""
    from augmentor.schema import DatasetSchema

    for type_spec in [int, float, (int, float)]:
        schema = DatasetSchema.from_spec({'value': {'type': type_spec}})
        errs_true = schema.validate_item({'value': True})
        errs_false = schema.validate_item({'value': False})
        assert len(errs_true) > 0, f'True 应被拒绝 for {type_spec}'
        assert len(errs_false) > 0, f'False 应被拒绝 for {type_spec}'


def test_issue731_bool_accepted_when_explicit():
    """#731 显式包含 bool 的规格接受布尔值"""
    from augmentor.schema import DatasetSchema

    schema = DatasetSchema.from_spec({'value': {'type': (int, bool)}})
    assert schema.validate_item({'value': True}) == []
    assert schema.validate_item({'value': False}) == []


def test_issue731_min_value_bool_not_range_checked():
    """#731 bool 值不参与 min_value 范围检查"""
    from augmentor.schema import DatasetSchema

    schema = DatasetSchema.from_spec({'value': {'type': int, 'min_value': 5}})
    # True (=1) 应被类型拒绝而非范围拒绝
    errs = schema.validate_item({'value': True})
    assert any('类型' in e for e in errs), f'True 应报类型错误，got {errs}'
    # 6 通过
    assert schema.validate_item({'value': 6}) == []
    # 1 范围不足
    errs = schema.validate_item({'value': 1})
    assert any('小于' in e for e in errs)


# ============ #735 JSON 列表提取 ============

def test_issue735_extract_json_list_from_text():
    """#735 从带说明文字中提取 JSON 列表"""
    from augmentor.json_extract import extract_json

    text = '结果：[{"a": 1}, {"b": 2}] 以上'
    res = extract_json(text, expected='list')
    assert res.ok is True
    assert res.value == [{'a': 1}, {'b': 2}]


def test_issue735_extract_json_list_object_only_fails():
    """#735 只有对象没有数组时 not_list"""
    from augmentor.json_extract import extract_json

    res = extract_json('{"a": 1}', expected='list')
    assert res.ok is False
    assert res.method == 'not_list'


def test_issue735_extract_json_list_fenced_block():
    """#735 代码围栏中的 JSON 列表"""
    from augmentor.json_extract import extract_json

    fence = chr(96) * 3
    text = fence + 'json\n[{"key": "v"}]\n' + fence
    res = extract_json(text, expected='list')
    assert res.ok is True
    assert res.value == [{'key': 'v'}]


# ============ #736 依赖环检测大深度 ============

def test_issue736_deep_cycle_detection():
    """#736 1500 节点链尾部成环不爆栈"""
    from augmentor.dependency import DependencyManager

    import tempfile, os
    tmp_dir = tempfile.mkdtemp()
    reg_path = os.path.join(tmp_dir, 'deps')
    dm = DependencyManager(registry_path=reg_path)
    for i in range(1500):
        dm.register_dataset(f'n{i}', f'path/{i}', 1)
    for i in range(1499):
        dm.add_dependency(f'n{i}', f'n{i+1}', 'derived')
    dm.add_dependency('n1499', 'n0', 'derived')
    issues = dm.validate_dependencies()
    assert any(i.get('type') == 'cycle' for i in issues), '应检测到环'


def test_issue736_self_loop_detected():
    """#736 自环被检测"""
    from augmentor.dependency import DependencyManager

    import tempfile, os
    tmp_dir = tempfile.mkdtemp()
    reg_path = os.path.join(tmp_dir, 'deps')
    dm = DependencyManager(registry_path=reg_path)
    dm.register_dataset('a', 'path/a', 1)
    dm.add_dependency('a', 'a', 'derived')
    issues = dm.validate_dependencies()
    assert any(i.get('type') == 'cycle' for i in issues)


def test_issue736_dag_no_cycle():
    """#736 DAG 无环不报 cycle"""
    from augmentor.dependency import DependencyManager

    import tempfile, os
    tmp_dir = tempfile.mkdtemp()
    reg_path = os.path.join(tmp_dir, 'deps')
    dm = DependencyManager(registry_path=reg_path)
    dm.register_dataset('a', 'path/a', 1)
    dm.register_dataset('b', 'path/b', 1)
    dm.register_dataset('c', 'path/c', 1)
    dm.add_dependency('a', 'b', 'derived')
    dm.add_dependency('b', 'c', 'derived')
    issues = dm.validate_dependencies()
    assert not any(i.get('type') == 'cycle' for i in issues)


# ============ #738 中位数计算 ============

def test_issue738_median_even_two():
    """#738 [1,9] 中位数 5.0"""
    from augmentor.profiling import DataProfiler

    items = [{'instruction': 'x' * 1}, {'instruction': 'x' * 9}]
    report = DataProfiler().profile(items)
    assert report['length_stats']['median'] == 5.0


def test_issue738_median_even_four():
    """#738 [1,2,3,4] 中位数 2.5"""
    from augmentor.profiling import DataProfiler

    items = [{'instruction': 'x' * L} for L in [1, 2, 3, 4]]
    report = DataProfiler().profile(items)
    assert report['length_stats']['median'] == 2.5


def test_issue738_median_odd_three():
    """#738 [2,4,6] 中位数 4.0"""
    from augmentor.profiling import DataProfiler

    items = [{'instruction': 'x' * L} for L in [2, 4, 6]]
    report = DataProfiler().profile(items)
    assert report['length_stats']['median'] == 4.0


def test_issue738_median_single():
    """#738 单条数据中位数"""
    from augmentor.profiling import DataProfiler

    items = [{'instruction': 'x' * 5}]
    report = DataProfiler().profile(items)
    assert report['length_stats']['median'] == 5.0


# ============ #739 文本字段 None 处理 ============

def test_issue739_none_instruction_reduces_completeness():
    """#739 None 按缺失处理，降低完整率"""
    from augmentor.profiling import DataProfiler

    items = [
        {'instruction': None, 'output': '有输出'},
        {'instruction': '正常文本', 'output': '正常'},
    ]
    report = DataProfiler().profile(items)
    assert report['field_completeness']['instruction'] < 1.0


def test_issue739_real_none_string_is_text():
    """#739 字符串 'None' 仍算有效文本"""
    from augmentor.profiling import DataProfiler

    items = [{'instruction': 'None', 'output': 'x'}]
    report = DataProfiler().profile(items)
    assert report['field_completeness']['instruction'] == 1.0


def test_issue739_blank_string_is_missing():
    """#739 空串/纯空白按缺失处理"""
    from augmentor.profiling import DataProfiler

    items = [
        {'instruction': '', 'output': 'a'},
        {'instruction': '   ', 'output': 'b'},
        {'instruction': '有效', 'output': 'c'},
    ]
    report = DataProfiler().profile(items)
    assert report['field_completeness']['instruction'] == 1.0 / 3.0


# ============ #750 索引大小写不敏感 ============

@pytest.mark.parametrize('query', ['alpha', 'ALPHA', 'Alpha', 'aLpHa'])
def test_issue750_exact_search_case_insensitive(query):
    """#750 精确索引大小写不敏感"""
    from augmentor.indexer import DatasetIndexer

    items = [
        {'instruction': 'Alpha'},
        {'instruction': 'alpha'},
        {'instruction': 'ALPHA'},
        {'instruction': 'other'},
    ]
    indexer = DatasetIndexer(items)
    result = indexer.search(query, method='exact')
    assert result.total_matches == 3, f'query={query!r} 应匹配 3 条'


def test_issue750_no_duplicate_indices():
    """#750 大小写变体不产生重复索引"""
    from augmentor.indexer import DatasetIndexer

    items = [
        {'instruction': 'test'},
        {'instruction': 'TEST'},
        {'instruction': 'Test'},
    ]
    indexer = DatasetIndexer(items)
    result = indexer.search('test', method='exact')
    assert result.total_matches == 3


# ============ #751 CSV/Excel 单元格文本保留 ============

def test_issue751_csv_cells_preserved(tmp_path):
    """#751 CSV 导入保留 '00123'、空、'NA' 原文"""
    from augmentor.csv_excel_import import import_from_csv

    p = tmp_path / 'test.csv'
    p.write_text('instruction,output\n00123,a\n,b\nNA,c\nnan,d\n', encoding='utf-8')
    items = import_from_csv(str(p))
    assert len(items) == 4
    assert items[0]['instruction'] == '00123'
    assert items[1]['instruction'] == ''
    assert items[2]['instruction'] == 'NA'
    assert items[3]['instruction'] == 'nan'


def test_issue751_custom_columns(tmp_path):
    """#751 自定义列名映射"""
    from augmentor.csv_excel_import import import_from_csv

    p = tmp_path / 'custom.csv'
    p.write_text('question,answer\nQ1,A1\nQ2,A2\n', encoding='utf-8')
    items = import_from_csv(str(p), text_column='question', output_column='answer')
    assert items[0]['instruction'] == 'Q1'
    assert items[0]['output'] == 'A1'


def test_issue751_excel_cells_preserved(tmp_path):
    """#751 Excel 导入保留文本格式"""
    from augmentor.csv_excel_import import import_from_excel

    import pandas as pd
    df = pd.DataFrame({'instruction': ['00123', '', 'NA', 'nan'], 'output': ['a', 'b', 'c', 'd']})
    p = tmp_path / 'test.xlsx'
    df.to_excel(p, index=False)
    items = import_from_excel(str(p))
    assert items[0]['instruction'] == '00123'
    assert items[1]['instruction'] == ''
    assert items[2]['instruction'] == 'NA'


# ============ #758 质量趋势方向映射 ============

def test_issue758_duplication_rate_declining():
    """#758 duplication_rate 升高 → declining"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds', {'duplication_rate': 0.1})
    t.record_quality_metrics('ds', {'duplication_rate': 0.4})
    assert t.calculate_trend_direction('duplication_rate', 'ds') == 'declining'


def test_issue758_duplication_rate_improving():
    """#758 duplication_rate 降低 → improving"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds', {'duplication_rate': 0.4})
    t.record_quality_metrics('ds', {'duplication_rate': 0.1})
    assert t.calculate_trend_direction('duplication_rate', 'ds') == 'improving'


def test_issue758_pass_rate_improving():
    """#758 pass_rate 升高 → improving"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds', {'pass_rate': 0.4})
    t.record_quality_metrics('ds', {'pass_rate': 0.6})
    assert t.calculate_trend_direction('pass_rate', 'ds') == 'improving'


def test_issue758_pass_rate_declining():
    """#758 pass_rate 降低 → declining"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds', {'pass_rate': 0.6})
    t.record_quality_metrics('ds', {'pass_rate': 0.4})
    assert t.calculate_trend_direction('pass_rate', 'ds') == 'declining'


def test_issue758_stable_within_5_percent():
    """#758 ±5% 内 → stable"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds', {'pass_rate': 0.5})
    t.record_quality_metrics('ds', {'pass_rate': 0.52})
    assert t.calculate_trend_direction('pass_rate', 'ds') == 'stable'


def test_issue758_report_filters_by_dataset():
    """#758 趋势报告按数据集过滤"""
    from augmentor.quality_trend import QualityTrendTracker

    t = QualityTrendTracker()
    t.record_quality_metrics('ds1', {'pass_rate': 0.5})
    t.record_quality_metrics('ds1', {'pass_rate': 0.8})
    t.record_quality_metrics('ds2', {'pass_rate': 0.2})
    report = t.generate_trend_report('ds1')
    assert report.get('total_entries') == 2
    assert report.get('dataset_filter') == 'ds1'


# ============ #687 预览告警基于全量数据 ============

def test_issue687_preview_warnings_cover_all_items():
    """#687 preview_size=1 时第二条空字段仍告警"""
    from augmentor.preview import PreviewGenerator

    items = [
        {'instruction': 'Q1', 'output': 'A1'},
        {'instruction': 'Q2', 'output': ''},
    ]
    gen = PreviewGenerator()
    result = gen.preview(items, 'jsonl', preview_size=1)
    # warnings 基于全量 2 条检查
    assert any('output' in w for w in result.warnings), f'应告警 output 缺失，got {result.warnings}'


def test_issue687_preview_zero_size_no_empty_warning():
    """#687 preview_size=0 非空数据不报数据集为空"""
    from augmentor.preview import PreviewGenerator

    items = [{'instruction': 'Q', 'output': 'A'}]
    gen = PreviewGenerator()
    result = gen.preview(items, 'jsonl', preview_size=0)
    assert not any('为空' in w for w in result.warnings), f'非空不应报空，got {result.warnings}'


def test_issue687_new_instance_consistent():
    """#687 新实例预览与旧实例结果一致"""
    from augmentor.preview import PreviewGenerator

    items = [{'instruction': 'Q1', 'output': 'A1'}]
    r1 = PreviewGenerator().preview(items, 'jsonl', preview_size=1)
    r2 = PreviewGenerator().preview(items, 'jsonl', preview_size=1)
    assert r1.warnings == r2.warnings
    assert r1.converted_data == r2.converted_data


# ============ #688 预览缓存深拷贝 ============

def test_issue688_preview_deep_copy_on_cache_hit():
    """#688 修改返回数据不影响缓存"""
    from augmentor.preview import PreviewGenerator

    items = [
        {'instruction': 'Q1', 'output': 'A1'},
        {'instruction': 'Q2', 'output': 'A2'},
    ]
    gen = PreviewGenerator()
    r1 = gen.preview(items, 'jsonl', preview_size=1)
    # 修改返回的数据
    r1.converted_data[0]['instruction'] = 'MUTATED'
    r1.original_data[0]['instruction'] = 'MUTATED'
    # 再次预览（命中缓存）
    r2 = gen.preview(items, 'jsonl', preview_size=1)
    assert r2.converted_data[0]['instruction'] == 'Q1', '缓存必须返回深拷贝'
    assert r2.original_data[0]['instruction'] == 'Q1'


def test_issue688_new_instance_unaffected():
    """#688 新实例不受旧实例修改影响"""
    from augmentor.preview import PreviewGenerator

    items = [{'instruction': 'Q1', 'output': 'A1'}]
    gen1 = PreviewGenerator()
    r1 = gen1.preview(items, 'jsonl', preview_size=1)
    r1.converted_data[0]['instruction'] = 'MUTATED'
    r1.warnings.append('injected')
    gen2 = PreviewGenerator()
    r2 = gen2.preview(items, 'jsonl', preview_size=1)
    assert r2.converted_data[0]['instruction'] == 'Q1'
    assert 'injected' not in r2.warnings


# ============ #789 对比严格 JSON 与 size_ratio ============

def test_issue789_size_ratio_empty_b_no_infinity(tmp_path):
    """#789 B 为空时 size_ratio 不产生 Infinity 字面量"""
    from augmentor.compare_enhanced import EnhancedComparator
    from augmentor.cli.commands.analysis import _write_json

    result = EnhancedComparator().compare([{'id': '1'}], [])
    out = tmp_path / 'out.json'
    payload = {'size_ratio': result.metrics.size_ratio}
    _write_json(payload, str(out), 'size_ratio')
    content = out.read_text(encoding='utf-8')
    assert 'Infinity' not in content, f'不应有 Infinity 字面量: {content}'
    assert 'NaN' not in content, f'不应有 NaN 字面量: {content}'
    # 可被严格 JSON 解析
    json.loads(content)


def test_issue789_size_ratio_values():
    """#789 size_ratio 数值正确"""
    from augmentor.compare_enhanced import EnhancedComparator

    comp = EnhancedComparator()
    # 0/1 = 0.0
    assert comp.compare([], [{'instruction': '1'}]).metrics.size_ratio == 0.0
    # 1/1 = 1.0
    assert comp.compare([{'instruction': '1'}], [{'instruction': '1'}]).metrics.size_ratio == 1.0
    # 3/1 = 3.0
    assert comp.compare([{'instruction': 'a'}, {'instruction': 'b'}, {'instruction': 'c'}], [{'instruction': '1'}]).metrics.size_ratio == 3.0


# ============ #790 统计字段类型校验 ============

def test_issue790_statistics_rejects_non_text():
    """#790 非文本值报 DataValidationError 并定位"""
    from augmentor.statistics import DatasetStatisticsCalculator

    items = [
        {'instruction': '正常1'},
        {'instruction': '正常2'},
        {'instruction': 0},  # 第 3 条（索引 2）
    ]
    calc = DatasetStatisticsCalculator(items)
    with pytest.raises(Exception) as exc_info:
        calc.calculate(fields=['instruction'])
    assert '第 2' in str(exc_info.value) or '索引 2' in str(exc_info.value) or '第 3' in str(exc_info.value), \
        f'应定位到第 3 条（索引 2），got: {exc_info.value}'


def test_issue790_numeric_string_ok():
    """#790 数字字符串 '0' 和空串合法"""
    from augmentor.statistics import DatasetStatisticsCalculator

    items = [
        {'instruction': '0'},
        {'instruction': ''},
        {'instruction': '正常'},
    ]
    calc = DatasetStatisticsCalculator(items)
    result = calc.calculate(fields=['instruction'])
    assert result is not None


def test_issue790_get_field_summary_same_validation():
    """#790 get_field_summary 与 calculate_statistics 校验一致"""
    from augmentor.statistics import DatasetStatisticsCalculator

    items = [
        {'instruction': '正常1'},
        {'instruction': '正常2'},
        {'instruction': 7},
    ]
    calc = DatasetStatisticsCalculator(items)
    with pytest.raises(Exception):
        calc.get_field_summary('instruction')

# ============ #760/#761/#779 无 Pillow 文件头解析 ============

def _stdlib_image_info(tmp_path, name, data):
    from unittest.mock import patch
    from augmentor.data.image import ImageProcessor

    p = tmp_path / name
    p.write_bytes(data)
    with patch.object(ImageProcessor, '_parse_with_pillow', side_effect=ImportError('Pillow absent')):
        return ImageProcessor().process_image(str(p))


def test_issue760_os2_bitmapcore_bmp_dimensions(tmp_path):
    """#760 OS/2 BITMAPCOREHEADER (DIB=12) 按 16 位宽高解析"""
    import struct
    w, h = 2, 3
    dib = struct.pack('<IHHHH', 12, w, h, 1, 24)
    pixels = b'\x00\x00\xff' * w * h * 4
    data = struct.pack('<2sIHHI', b'BM', 14 + len(dib) + len(pixels), 0, 0, 14 + len(dib)) + dib + pixels
    info = _stdlib_image_info(tmp_path, 'os2.bmp', data)
    assert info.valid is True, info.error
    assert (info.width, info.height) == (w, h)


def test_issue761_jpeg_large_app_segments_beyond_64k(tmp_path):
    """#761 多个 APP1 段令 SOF 落在 64KiB 之后仍能解析"""
    import struct
    app1 = b'\xff\xe1' + struct.pack('>H', 40002) + b'\x00' * 40000
    sof0 = b'\xff\xc0' + struct.pack('>H', 11) + b'\x08' + struct.pack('>HH', 3, 2) + b'\x03\x01\x11\x00'
    assert len(app1) * 2 > 65536
    data = b'\xff\xd8' + app1 * 2 + sof0 + b'\x00' * 8 + b'\xff\xd9'
    info = _stdlib_image_info(tmp_path, 'large_app.jpg', data)
    assert info.valid is True, info.error
    assert (info.width, info.height) == (2, 3)


@pytest.mark.parametrize('fill_count', [0, 1, 3])
@pytest.mark.parametrize('sof_marker', [b'\xff\xc0', b'\xff\xc2'])
def test_issue779_jpeg_fill_bytes_before_sof(tmp_path, fill_count, sof_marker):
    """#779 SOF 前的合法 FF 填充字节不改变尺寸解析"""
    import struct
    sof = sof_marker + struct.pack('>H', 11) + b'\x08' + struct.pack('>HH', 3, 2) + b'\x03\x01\x11\x00'
    data = b'\xff\xd8' + b'\xff' * fill_count + sof + b'\x00' * 16 + b'\xff\xd9'
    info = _stdlib_image_info(tmp_path, f'fill{fill_count}.jpg', data)
    assert info.valid is True, info.error
    assert (info.width, info.height) == (2, 3)


# ============ #717 导出保留 input ============

def test_issue717_sharegpt_keeps_input(tmp_path):
    """#717 ShareGPT 导出保留非空 input"""
    from augmentor.export import Exporter
    items = [{"instruction": "Return the value supplied as input.", "input": "INPUT_CONTEXT_729", "output": "729"}]
    p = tmp_path / "out.json"
    Exporter().export(items, str(p), "sharegpt")
    text = p.read_text(encoding="utf-8")
    assert "INPUT_CONTEXT_729" in text
    data = json.loads(text)
    assert data[0]["conversations"][-2]["value"].endswith("INPUT_CONTEXT_729")


def test_issue717_chatml_keeps_input(tmp_path):
    """#717 ChatML 导出保留非空 input"""
    from augmentor.export import Exporter
    items = [{"instruction": "Return the value supplied as input.", "input": "INPUT_CONTEXT_729", "output": "729"}]
    p = tmp_path / "out.json"
    Exporter().export(items, str(p), "chatml")
    text = p.read_text(encoding="utf-8")
    assert "INPUT_CONTEXT_729" in text


def test_issue717_alpaca_jsonl_still_keep_input(tmp_path):
    """#717 Alpaca/JSONL 仍保留 input"""
    from augmentor.export import Exporter
    items = [{"instruction": "Q", "input": "CTX", "output": "A"}]
    for fmt in ["alpaca", "jsonl"]:
        p = tmp_path / f"out.{fmt}.json"
        Exporter().export(items, str(p), fmt)
        assert "CTX" in p.read_text(encoding="utf-8")


# ============ #718 导出历史角色归一 ============

def test_issue718_sharegpt_history_roles_normalized(tmp_path):
    """#718 ShareGPT 历史角色统一为 human/gpt"""
    from augmentor.export import Exporter
    items = [{"instruction": "q", "input": "", "output": "a", "history": [{"role": "user", "content": "h1"}, {"role": "assistant", "content": "h2"}]}]
    p = tmp_path / "out.json"
    Exporter().export(items, str(p), "sharegpt")
    data = json.loads(p.read_text(encoding="utf-8"))
    roles = [c["from"] for c in data[0]["conversations"]]
    assert roles == ["human", "gpt", "human", "gpt"]


def test_issue718_chatml_history_roles_normalized(tmp_path):
    """#718 ChatML 历史角色统一为 user/assistant"""
    from augmentor.export import Exporter
    items = [{"instruction": "q", "input": "", "output": "a", "history": [{"role": "human", "content": "h1"}, {"role": "gpt", "content": "h2"}]}]
    p = tmp_path / "out.json"
    Exporter().export(items, str(p), "chatml")
    data = json.loads(p.read_text(encoding="utf-8"))
    roles = [m["role"] for m in data[0]["messages"]]
    assert roles == ["system", "user", "assistant", "user", "assistant"]


# ============ #500 读缓存失效 ============

def test_issue500_read_cache_invalidated_after_write(tmp_path):
    """#500 同 mtime/等长覆写后缓存失效"""
    from api.deps import read_json_file, invalidate_data_read_cache
    import asyncio

    async def run():
        p = tmp_path / "d.json"
        p.write_text('[{"a":1}]', encoding="utf-8")
        d1 = await read_json_file(p)
        assert d1 == [{"a": 1}]
        p.write_text('[{"a":2}]', encoding="utf-8")
        invalidate_data_read_cache(p)
        d2 = await read_json_file(p)
        assert d2 == [{"a": 2}]

    asyncio.run(run())


# ============ #501 JSONL 上传拒绝 NaN/Infinity ============

def test_issue501_upload_jsonl_rejects_nan(tmp_path, monkeypatch):
    """#501 JSONL 上传含 NaN 返回 400 而非 500"""
    from fastapi.testclient import TestClient
    from api.main import app
    import api.deps as deps
    monkeypatch.setattr(deps, "_pipeline", None)
    client = TestClient(app)
    files = {"file": ("bad.jsonl", b'{"a": NaN}\n', "application/octet-stream")}
    res = client.post("/api/data/upload", files=files)
    assert res.status_code == 400, res.text


