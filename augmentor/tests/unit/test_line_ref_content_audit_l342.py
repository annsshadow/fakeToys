# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""L342 / A357：定位引用的「内容审计」从一次性探针升成每轮固定动作。

l79 的 `code_but_no_name_match` 档原先只说「落点是代码但不是符号定义行」，
不判那一行到底有没有被点名的构造 —— 三处历史引用早已平移出去而两把尺全绿。
本轮把该档每一格的 **被引行原文** 逐格钉成名册：行号平移、插行、内容改写
都会让原文对不上而当场红；新增一格漂移同样红。名册随文档变长的成本按题 7 接受。

零 parametrize（l97 / l98 把全仓 parametrize 三面钉成现量数）。
"""

import pathlib

from tests.unit.test_doc_line_refs_l79 import (
    DOCS, LINE_REF, ROOT, audit, build_index, name_bucket, source_dirs,
)

#: **t22 重钉**：100 → **102**。OPTIMIZATION_LOOP.md 中 10 处行号锚修复连带 drift 原文平移，按现量双向精确重钉，不放松断言。
#: **t375 重钉**：94 → **95**。quality.py 插入 judge 维度后两格漂移（见下 CONTENT_ROSTER 注）。
#: **t108 重钉**：94 → **97**。status.py / data.py / augment.py 的行号平移让 OPTIMIZATION_LOOP.md
#: 里三格原文漂移（status.py:60-67、test_api_security.py:420-456、tests/integration/test_api_security.py:510-528）。
#: **PR #453 follow-up 重钉**：98 → **100**。data.py 的注释压缩让卷一 A8 与 B2 两格原文重回活引用
#: （api/routes/data.py:176-194、data.py:262-269），按现量登记且不放松判据。
MEASURED_CONTENT_CELLS = 102

#: (文档名, 去引号的引用, 被引行原文前 70 字) —— 逐格点名，不是按档数总量
#: **t357/t362 重钉**：main.py 的 openapi_tags 由 status/vector/license 改为
#: audit/system/contact（t357 /metrics 路由上架连带重排），五格被引原文随之换名；
#: versioning.py 两行早已随 t366 在途行号平移重钉到 244/327，本轮未动。
CONTENT_ROSTER = frozenset({
    # **t375 逐格重钉**（quality.py 插 judge 维度致被引行漂移，文档不在 in-scope 故只动名册）：
    # :175-179 原 'Args:' → 今 ''（空行）；另 :347-359 现落 'original: 原始种子问题' 一格。
    # t13 在 retry.py 增分类注释使原日志字符串落到 :234，被引行现为 logger.warning(
    ('02-架构.md', 'augmentor/__init__.py:6-22', '命名说明（3.0 起）'),
    ('02-架构.md', 'main.py:36', 'language,'),
    ('OPTIMIZATION_LOOP.md', 'active_learning.py:98', 'self._scorer = QualityScorer(threshold=self.threshold)'),
    ('OPTIMIZATION_LOOP.md', 'api/main.py:118-124', '{"name": "status", "description": "服务综合状态与依赖诊断"},'),
    ('OPTIMIZATION_LOOP.md', 'api/main.py:120-121', ']'),
    ('OPTIMIZATION_LOOP.md', 'api/main.py:43', 'vector,'),
    ('OPTIMIZATION_LOOP.md', 'api/main.py:43-46', 'vector,'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/data.py:176-194', 'continue'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/dataset_tools.py:643-644', '"beneficial": evaluator.is_beneficial('),
    ('OPTIMIZATION_LOOP.md', 'api/routes/dataset_tools.py:855', 'return await run_in_thread(run)'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/quality.py:146', 'from augmentor.quality import QualityScorer'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/status.py:64-71', '（读后端时抛错，503）/ `timeout`（读后端超时，503）；健康时为 `None`。"""'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/system_ops.py:324', 'issue["message"] = message'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/system_ops.py:445', 'try:'),
    ('OPTIMIZATION_LOOP.md', 'api/routes/system_ops.py:544', 'request: RegisterDatasetRequest,'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/cli/commands/analysis.py:159', '旧基础实现只打印前者、旧增强实现只打印后者，任一单独保留都会丢一半结论。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/cli/commands/data_ops.py:44', 'from augmentor.dataset_ops import DatasetOperations, SplitConfig'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/cli/commands/data_ops.py:88', '_print(result)'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/cli/parser.py:275-281', 'help="数据集A的展示名（缺省取文件名 stem）")'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/comparison.py:205', '}'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/comparison.py:224', '}'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/config.py:21-28', 'from .export_enhanced import ExportFormat'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/config.py:249', 'require_seconds(f"{MODEL_ENTRY_PLACEHOLDER}.request_timeout",'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/config.py:835', '`file` 默认空串 = **不落文件**。相对路径按进程工作目录解释，父目录必须已存在。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/config_validator.py:138-143', '# 重试两旋钮自 L45 起真的被消费（经 create_model_backend 透传给模型后端），'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/dedup.py:104-116', 'self._model = None'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/dedup.py:242-290', '相似度是点积，对维度的任意排列不变。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/dedup.py:656-701', 'if hits.size == 0:'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/dedup.py:694', 'if kept_s.size > top_k:'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/indexer.py:213-242', '"""'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/logging_setup.py:122-124', '（Temp `l57/rec.txt` NONCE-L57-REC：单条构造 2.2~2.3 µs）。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/models/base.py:139-149', 'default_max_retry_wait 不在 0-300 秒内，'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/models/base.py:284-292', '1. **必须覆盖所有影响输出的输入**——provider / model / 采样参数 / prompt。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/models/base.py:304', 'repr(reasoning),'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/models/claude.py:78', '"top_p": self.config.top_p,'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/models/factory.py:83-94', '# 判「是 None」而不是判真假 —— `or` 会把用户显式写的 0 读成「没写」，'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/pipeline.py:125', 'self.model_backend = create_model_backend('),
    ('OPTIMIZATION_LOOP.md', 'augmentor/pipeline.py:213-218', '的症状是「异步档生成的变体风格不一样」，而那不是任何测试会红的东西。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/quality.py:257-261', '# 两份缓存**用独立的属性**，理由见 `__init__`。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/quality.py:546-557', '#   数组（约 12 KB）相对所保护的整批向量（float32×1500×模型维度，数 MB 级）可忽略。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/retry.py:233', 'logger.warning('),
    ('OPTIMIZATION_LOOP.md', 'augmentor/schema.py:38', 'return False'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/schema.py:90', 'return str(value)'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/search_enhanced.py:129-140', '字段名不是字符串，或过滤值的形状与该算子的要求不符'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/search_enhanced.py:160-166', 'if operator not in FILTER_OPERATORS:'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/search_enhanced.py:385-391', '# 不是参数校验，两者不能混（见 `normalize_filters` 的说明）。'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/tracker.py:114', '"""'),
    ('OPTIMIZATION_LOOP.md', 'augmentor/validation.py:217-222', 'minimum: 下界（含），默认 0.0'),
    ('OPTIMIZATION_LOOP.md', 'auto_test.py:402-403', 'f"通过: {suite.passed_tests}",'),
    ('OPTIMIZATION_LOOP.md', 'backup.py:96', 'atomic_write_json(self._index_file, self._index)'),
    ('OPTIMIZATION_LOOP.md', 'benchmark.py:69', 'self._scorer = QualityScorer(threshold=self.threshold)'),
    ('OPTIMIZATION_LOOP.md', 'claude.py:78', '"top_p": self.config.top_p,'),
    ('OPTIMIZATION_LOOP.md', 'cli.py:46', 'sys.exit(1)'),
    ('OPTIMIZATION_LOOP.md', 'cli.py:46-53', 'sys.exit(1)'),
    ('OPTIMIZATION_LOOP.md', 'cli.py:49-51', 'if handler is None:'),
    ('OPTIMIZATION_LOOP.md', 'cli/commands/data_ops.py:40-50', ''),
    ('OPTIMIZATION_LOOP.md', 'cli/commands/pipeline.py:33', 'if operation == "quality":'),
    ('OPTIMIZATION_LOOP.md', 'comparison.py:109', '"""'),
    ('OPTIMIZATION_LOOP.md', 'context.py:112-114', ''),
    ('OPTIMIZATION_LOOP.md', 'converter.py:205-209', 'Raises:'),
    ('OPTIMIZATION_LOOP.md', 'converter.py:213-215', 'f"实际是「{turns[-2].get(\'role\')} → {turns[-1].get(\'role\')}」"'),
    ('OPTIMIZATION_LOOP.md', 'converter.py:214-215', ')'),
    ('OPTIMIZATION_LOOP.md', 'converter.py:37-47', 'if role in ("user", "human"):'),
    ('OPTIMIZATION_LOOP.md', 'data.py:262-269', 'summary="更新单条数据",'),
    ('OPTIMIZATION_LOOP.md', 'data/image.py:158', 'with Image.open(path) as img:'),
    ('OPTIMIZATION_LOOP.md', 'data_ops.py:76-78', ''),
    ('OPTIMIZATION_LOOP.md', 'data_ops.py:78', 'verdict_exit(result.is_valid)'),
    ('OPTIMIZATION_LOOP.md', 'data_ops.py:88', '_print(result)'),
    ('OPTIMIZATION_LOOP.md', 'dataset_tools.py:578', '"""'),
    ('OPTIMIZATION_LOOP.md', 'factory.py:94', '"response_cache_max_bytes": response_cache_max_bytes,'),
    ('OPTIMIZATION_LOOP.md', 'gemini.py:79', '},'),
    ('OPTIMIZATION_LOOP.md', 'gemini.py:80', '}'),
    ('OPTIMIZATION_LOOP.md', 'logging_setup.py:226', 'if keys and not root.handlers:'),
    ('OPTIMIZATION_LOOP.md', 'logging_setup.py:95', '`Formatter("%(nope)s")` 构造期不报错，到发第一条日志才抛，而 `Handler.emit`'),
    ('OPTIMIZATION_LOOP.md', 'main.py:151', 'license_info={"name": "AGPL-3.0-or-later"},'),
    ('OPTIMIZATION_LOOP.md', 'models/base.py:284-292', '1. **必须覆盖所有影响输出的输入**——provider / model / 采样参数 / prompt。'),
    ('OPTIMIZATION_LOOP.md', 'models/base.py:309', '@staticmethod'),
    ('OPTIMIZATION_LOOP.md', 'ollama.py:71', '"options": {'),
    ('OPTIMIZATION_LOOP.md', 'openai_model.py:82', '"model": self.config.model,'),
    ('OPTIMIZATION_LOOP.md', 'ops.py:134', 'verdict_exit(not issues)'),
    ('OPTIMIZATION_LOOP.md', 'ops.py:31', 'verdict_exit(report.all_required_present, enforce=args.gate)'),
    ('OPTIMIZATION_LOOP.md', 'parser.py:275-281', 'help="数据集A的展示名（缺省取文件名 stem）")'),
    ('OPTIMIZATION_LOOP.md', 'parser.py:444', 'audit_parser.add_argument("--input", type=str, required=True, help="数据'),
    ('OPTIMIZATION_LOOP.md', 'sampler.py:296-299', 'raise DataValidationError('),
    ('OPTIMIZATION_LOOP.md', 'security.py:52', 'verdict_exit(report.is_clean, enforce=args.gate)'),
    ('OPTIMIZATION_LOOP.md', 'system_ops.py:295', 'from augmentor.diagnostics import check_dependencies'),
    ('OPTIMIZATION_LOOP.md', 'test_api_dataset_system_tools.py:1344', 'L41 才接上，而这个端点以前只发比例与种子 —— 于是 L41 修好的东西对 HTTP 调用方仍然'),
    ('OPTIMIZATION_LOOP.md', 'test_api_security.py:420-456', '"""空路径直接 400，不进入文件系统解析"""'),
    ('OPTIMIZATION_LOOP.md', 'test_backup_branches.py:92', 'assert clean_old_backups(bdir, max_backups=10) == 0'),
    ('OPTIMIZATION_LOOP.md', 'test_config_gates_l82.py:569', '@pytest.mark.parametrize("section", sorted(SECTIONS))'),
    ('OPTIMIZATION_LOOP.md', 'test_model_backend.py:133', '不是性能（实测差异在噪声内，见 docs/projects/augmentor/ARCHITECTURE.md §3.20）。'),
    ('OPTIMIZATION_LOOP.md', 'test_retry.py:455', '那句话说的是这一支管不到的事。口径见 docs/projects/augmentor/ARCHITECTURE.md §3.22。'),
    ('OPTIMIZATION_LOOP.md', 'test_versioning.py:478', '(broken_dir / "metadata.json").write_text("not-json", encoding="utf-8"'),
    ('OPTIMIZATION_LOOP.md', 'tests/integration/test_api_security.py:510-528', ''),
    ('OPTIMIZATION_LOOP.md', 'tests/integration/test_cli_validate_config.py:53', 'assert code is None'),
    ('OPTIMIZATION_LOOP.md', 'tests/unit/test_config.py:362', '"""'),
    ('OPTIMIZATION_LOOP.md', 'tests/unit/test_config_gates_l82.py:569', '@pytest.mark.parametrize("section", sorted(SECTIONS))'),
    ('OPTIMIZATION_LOOP.md', 'tests/unit/test_versioning.py:478', '(broken_dir / "metadata.json").write_text("not-json", encoding="utf-8"'),
    ('OPTIMIZATION_LOOP.md', 'validation.py:437-442', '函数入参设计的（「没传参数」由各调用点回落默认值），而配置对象的字段没有'),
    ('OPTIMIZATION_LOOP.md', 'version_control.py:228', 'with open(file_path, "rb") as f:'),
    ('OPTIMIZATION_LOOP.md', 'versioning.py:244', 'with path_lock(self.storage_dir):'),
    ('OPTIMIZATION_LOOP.md', 'versioning.py:327', 'Returns:'),
})


def _live_cells():
    index = build_index()
    src = source_dirs(index)
    out = set()
    for doc in DOCS:
        text = (ROOT / doc).read_text(encoding="utf-8")
        _counts, buckets = audit(text, index)
        for ref in buckets.get("code_but_no_name_match", []):
            m = LINE_REF.search(ref)
            if not m:
                continue
            bucket, rel = name_bucket(m.group(1), index, src)
            if bucket is not None:
                continue
            body = (ROOT / rel).read_text(encoding="utf-8").split("\n")
            n = int(m.group(2))
            content = body[n - 1].strip()[:70] if 1 <= n <= len(body) else "OUT_OF_RANGE"
            out.add((pathlib.Path(doc).name, ref.strip(chr(96)), content))
    return out


def test_every_drift_cell_has_its_content_pinned():
    """双向精确相等：内容平移 / 新增漂移 / 名册漏格都红"""
    got = _live_cells()
    assert got == CONTENT_ROSTER, (
        "新冒出来的", sorted(got - CONTENT_ROSTER),
        "消失的", sorted(CONTENT_ROSTER - got))


def test_the_roster_scale_is_pinned():
    assert len(CONTENT_ROSTER) == MEASURED_CONTENT_CELLS
    assert len(_live_cells()) == MEASURED_CONTENT_CELLS


def test_a_shifted_line_number_changes_the_pinned_content():
    """注入臂：把一处引用的行号 +1 ⇒ 被引行原文变了，名册当场对不上"""
    index = build_index()
    src = source_dirs(index)
    target = next(r for r in sorted(CONTENT_ROSTER)
                  if ":" in r[1] and r[1].rpartition(":")[2].isdigit())
    head, _, tail = target[1].rpartition(":")
    bucket, rel = name_bucket(head, index, src)
    assert bucket is None, head
    body = (ROOT / rel).read_text(encoding="utf-8").split("\n")
    nxt = body[int(tail)].strip()[:70]
    # 相邻两行内容不同 ⇒ 行号平移一格就会让名册里的原文对不上
    assert nxt != target[2], (target, nxt)
    assert (target[0], head + ":" + str(int(tail) + 1), nxt) not in CONTENT_ROSTER