# t547 台账：`/api/analyze` 顶层对象 JSON 500 → 400（t538-F1）

## §1 任务与依据

- 任务：t547（captain 从 t538 只读巡检拆出），修 t538-F1：`GET /api/analyze/{filename}` 对顶层对象 JSON 回 500，应回 400。
- 依据：t538 巡检探针（临时数据根）实测 500，链路 `api/routes/data.py` → `augmentor/pipeline.py` → `augmentor/sampler.py`；同一份文件喂 `/api/data/load` 回 400。
- 范围：仅 `augmentor/`。

## §2 根因

- `api/routes/data.py::analyze_data` 直接把文件路径交给 `pipeline.analyze_dataset`。
- `augmentor/pipeline.py:1015-1022` 自己 `open` + `json.load`，绕过共享读侧 `api.deps.read_json_file` / `read_items` / `assert_dataset_shape`。
- 顶层是对象时，dict 被当条目迭代出键字符串；`augmentor/sampler.py:174` → `augmentor/validation.py:1209` 抛 `TypeError: string indices must be integers, not 'str'`。
- 路由 `except Exception` → `raise_boundary_error` 不认它 → 500 + 固定文案。
- 反证：加载端点对同一份 obj.json 文件是 400「数据文件的顶层必须是 JSON 数组，当前是对象」。

## §3 改动

- `api/routes/data.py::analyze_data`：在 pipeline 调用前加 `await read_json_file(file_path)`——与 `:219` 的 `load_data` 同一份共享读侧（UTF-8 解码、JSON 解析、顶层数组 + 元素对象形状判决）。原 `try/except` 与 500 降级保持不变：pipeline 内部错误仍 500（`tests/integration/test_api_data_500_branches.py:125-128` 未动且仍绿）。
- 新增 `tests/integration/test_analyze_shape_l547.py`：先断言加载端点对 obj.json 是 400，再断言分析端点对同一份文件是 400 且 `detail` 与加载端点逐字相同。
- 行号重钉（本改动让 `data.py` 667 之后整体 +4 行）：
  - `OPTIMIZATION_LOOP_2.md:455`：`api/routes/data.py:686` → `:690`（`visualize_data`）；同格陈旧子引用 `:699` → `:707`（`p.visualize_dataset` 调用点，非本轮造成，顺手改正）。
  - `docs/ops/augmentor-t108-contract-medium-fixes.md:35`：`681-686` → `684-689`（visualize 装饰器那段）。

## §4 验证

- RED（改前）：`python -m pytest tests/integration/test_analyze_shape_l547.py -q --no-cov` → **1 failed**；traceback 落在 `augmentor/pipeline.py:1019` → `augmentor/sampler.py:173` → `augmentor/validation.py:1209`（`TypeError: string indices must be integers, not 'str'`），响应 500。
- GREEN（改后）：同命令 + `test_api_data_500_branches.py` → **7 passed**。
- 相邻回归：`test_api_data_extended / test_api_data_500_branches / test_data_load_cache_l53 / test_data_list_resolve_l27 / test_data_page_slice_l277 / test_lineage_wiring_l232 / test_boundary_narrowing_l314 / test_data_list_all_files_l251 / test_api_openapi_contract / test_api_security` → **380 passed**。
- 文档守卫：`test_comment_refs_a184 / test_doc_line_refs_l79 / test_line_ref_content_audit_l342` → 62 passed / 4 failed；四支失败均与本轮无关且在改动前的 HEAD 已存在：t466 台账 `augmentor/web/src/pages/ExportDialog.tsx` dead_path、`runtime_ns` 431 vs 429、`scratch pair` 1486 vs 1474（语料增长）、注入臂 2 红 = t466 dead_path + 注入探针 dead_line。本轮引入的 `api/routes/data.py:686` dead_anchor 已随重钉消失。

## §5 遗留风险

- `analyze_dataset` 本身仍绕过共享读侧：非 UTF-8 编码文件（GBK / UTF-16）仍会在 `api/deps.py` 读侧之外抛 `UnicodeDecodeError` → 500（t538-F2，未在本任务范围）。本修复只在 API 入口做形状/编码判决。
- 形状校验会让文件被读两次（route + pipeline），为最小改动取舍；文件小，且 analyze 路径不经过 mtime 缓存。
