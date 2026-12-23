# t548 台账：非 UTF-8 数据集 UnicodeDecodeError 500 → 400（t538-F2）

## §1 任务与依据

- 任务：t548（captain 从 t538 只读巡检拆出），修 t538-F2：非 UTF-8 数据集（GBK / UTF-16）读接口回 500，应回点名编码的 400。
- 依据：t538 巡检探针实测 `GET /api/data/load/<gbk 文件>` → 500 `UnicodeDecodeError: 'utf-8' codec can't decode byte 0xd6 ...`；UTF-16 同类（0xff）。
- 范围：仅 `augmentor/`。

## §2 根因

- 读侧唯一咽喉 `api/deps.py::_read_json_with_retry`（`read_json_file` / `read_items` / `mutate_json_file` 都经过它）只接 `PermissionError` / `FileNotFoundError`；`read_items` 只接 `json.JSONDecodeError`。
- `open(..., encoding="utf-8").read()` 抛出的 `UnicodeDecodeError` 直穿到路由 `except Exception` → 500 + 固定文案。
- `augmentor/pipeline.py::analyze_dataset` 是同一读法（绕过共享读侧），SDK / CLI 直调同样崩；API 面虽在 t547 加了前置形状判决，但判决本身也走 `_read_json_with_retry` ⇒ 同根。

## §3 改动

- `api/deps.py::_read_json_with_retry`：新增 `except UnicodeDecodeError` → `HTTPException(400, f"数据文件不是 UTF-8 编码：{文件名}（第 N 字节起无法解码）")`。解码失败是确定性错误 ⇒ **不重试**（与「非空坏 JSON 绝不重试」同口径）；只回文件名，不回服务器绝对路径。
- `augmentor/pipeline.py::analyze_dataset`：读段包 `try/except UnicodeDecodeError` → `DataLoadError`（同一句中文），并补 import `DataLoadError`。
- `tests/unit/test_http_exception_passthrough_l265.py`：`MEASURED_RAISERS` 119 → **120**、`MEASURED_PRODUCERS` 77 → **78**（`_read_json_with_retry` 成为新的直接出声闸；间接面 120 − 78 = 42 未变），按该尺子「重量」注记惯例写明来源。
- 新增 `tests/integration/test_data_encoding_l548.py` 5 支：GBK / UTF-16 各 400 且 detail 含「UTF-8」「编码」与文件名；`/api/analyze` 同文件也 400；合法 UTF-8 中文文件仍 200；SDK 直调 `analyze_dataset` 抛 `DataLoadError` 而不是 `UnicodeDecodeError`。
- 行号维护：`pipeline.py` 读段 +9 行，`docs/ops/augmentor-t547-analyze-shape.md` 的 `augmentor/pipeline.py:1015-1022` → `:1015-1027`、`augmentor/pipeline.py:1019` → `:1027`。

## §4 验证

- RED（改前）：`python -m pytest tests/integration/test_data_encoding_l548.py -q --no-cov` → **5 failed**（加载 500、分析 500、SDK 直调抛 `UnicodeDecodeError: 'utf-8' codec can't decode byte 0xd6 in position 18`；合法文件那支是测试自己断言键写错，随后改对）。
- GREEN（改后）：`test_data_encoding_l548 + test_analyze_shape_l547 + test_api_data_500_branches` → **12 passed**。
- 出声尺子与重试：`test_http_exception_passthrough_l265 + test_read_retry_transient_window + test_split_retry_l337 + test_data_encoding_l548` → **47 passed**。
- 数据 / API 目标集（含 retry、lineage、boundary、openapi、security）→ **426 passed / 2 failed**（即上面那把尺子的两支常数，已按重量注记更新后转绿）。
- 文档守卫：`test_comment_refs_a184 / test_doc_line_refs_l79 / test_line_ref_content_audit_l342` → 62 passed / 4 failed；四支失败均与本轮无关且在改动前的 HEAD 已存在（t466 台账 `augmentor/web/src/pages/ExportDialog.tsx` dead_path、`runtime_ns` 431 vs 429、`scratch pair` 1486 vs 1474、注入臂 2 红 = t466 dead_path + 注入探针 dead_line）。本轮引入的 `pipeline.py:1019` dead_anchor 已随重钉消失。

## §5 遗留风险

- 本任务按 t538-F2 点名修两处；其他直接 `open(...)` 读数据集的地方（export 流式读、converter 等）遇非 UTF-8 各有归宿，未做全仓普查。
- `_read_items_cached` 只缓存成功结果，失败不缓存 ⇒ 400 不会被缓存；同一文件修好后重读即恢复。
- 解码失败的字节偏移来自 `UnicodeDecodeError.start`，只作提示，不是稳定契约。
