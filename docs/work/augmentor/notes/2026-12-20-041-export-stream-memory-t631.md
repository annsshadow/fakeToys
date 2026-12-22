# t631 导出/预览/上传/转换的内存峰值：读写不再随数据集体积增长

- 任务：t631（attempt 2，`2e46297f-d6c4-45ec-a902-d4a87397cd1d`）
- 日期：2026-12-20
- 结论：导出写边与 JSON 数组读边都已流式化；产物逐字节不变，错误类型不变。增强格式（xlsx/pandas 等）仍整份物化，见「未做」。

## 口径与实测

同一份 17.85MB 数据集（磁盘上的 JSONL / JSON 数组），`tracemalloc` 量进程峰值：

| 位置 | 改前 | 改后 |
| --- | --- | --- |
| JSONL 导出写边（额外峰值） | 47.71MB ≈ 2.67× 文件（行 list + `join` 整串 + 编码 bytes） | 33KB ≈ 0.0028× |
| 预览写边（额外峰值） | 约 0.02MB（本来就小，预览只取前 N 条） | 不变 |
| JSON 数组读边（`json.load`） | 71.40MB ≈ 4.00× | 1.26MB ≈ 0.11×（`_iter_json_array_items` 逐条产出） |

大输入用例（生成器 + `tracemalloc`，不把输入本身算进去）在
`tests/unit/test_export_stream_memory_t631.py`：写边 11.7MB 产物下峰值 < 2MB、
读边 12MB+ 数组文件下峰值 < 2MB。

## 改动

- `augmentor/streaming.py`：新增 `_iter_json_array_items(stream, read_size, strict=False)`。
  默认行为与旧 `read_chunks` 的 JSON 数组支一字不动（容忍截断、尾随逗号）；
  `strict=True` 时与 `json.load` 对齐：数组未闭合、元素间缺逗号、`]` 之后还有内容都抛
  `DataFormatError`。
- `augmentor/export.py`：
  - 新增 `export_stream(items, output_path, format)`：逐条转换、逐条写盘；JSONL/CSV 直接
    增量写，JSON 数组族逐条写元素；仍是「同目录临时件 + `atomic_replace`」，失败时目标
    文件保持原样。
  - `export()` 改为一条 `return self.export_stream(...)`（签名与产物不变）。
  - 新增 `format_extension()`；`_convert_json_item()` 保留 JSON 数组族的四臂分派，
    链尾 `else` 抛 `UnsupportedFormatError`。
  - 增强格式仍走 `EnhancedExporter`（它的接口按整份数据工作，见 `export_stream` 里的注释）。
- `augmentor/pipeline.py`：
  - 新增 `_iter_export_items(input_file)`：JSON 数组用 strict 流式读；strict 判据失败时
    回退 `json.load`，所以坏文件的错误类型仍是 `JSONDecodeError`。
  - `export_dataset()` 默认「每种原生格式一份」的路径改为逐格式流式写（文件名仍由
    `format_extension()` 决定）；`formats` 显式清单分支同样流式。多格式从并行改串行，
    峰值优先。

## 语义保持

- `test_export_stream_is_byte_identical`（原生六格式 × 空集/非空，独立 oracle 用转换函数
  拼预期）全绿；空集仍落零字节文件。
- `test_iter_export_items_keeps_json_load_error_for_broken_file`：坏文件仍是
  `JSONDecodeError`。
- `test_export_chain_tail_raises_when_the_native_tuple_grows`：原生清单多一项而不加分支时
  仍抛 `UnsupportedFormatError` 且不留半份产物。

## 注入反证（承重）

在 `export_stream` 开头临时插入 `items = list(items)`：

- `test_export_stream_peak_is_independent_of_dataset_size` 精确变红：
  `AssertionError: 写边峰值 9.2MB，产物 11.7MB`。
- 删除注入后 `augmentor/export.py` 的 SHA256 前后一致：
  `92003841E712873F88682011FFE197067F764E48C31D7BA409657EB49C8FC5D3`。

## 门禁读数

- `python -m pytest -q`（augmentor 全量，重钉之后）：**11019 passed, 2 skipped, 3 failed**；
  覆盖率 **99.33%**（99% 门限达到）。
- 3 条失败全是共享账本/普查棘轮或环境基线，不是产品行为：
  - `test_comment_refs_a184.py::TestHardZero::test_no_line_reference_lands_on_a_non_code_span`：
    `OPTIMIZATION_LOOP_2.md:273` 引用的 `augmentor/cli/parser.py:491` 随 t638 对 `parser.py`
    的并发改动失效（`parser.py` 不是本单改的）。
  - `test_line_ref_content_audit_l342.py::test_every_drift_cell_has_its_content_pinned`：
    内容名册随行号位移漂移；HEAD `cb299f69c` 干净 worktree 复跑时这一族本就红。
  - `test_parametrize_blind_face_l98.py::TestDynamicIdMakerFace::test_the_dynamic_face_sees_every_blind_site_by_name`：
    缺 `data/` 语料的基线 ERROR（HEAD 复跑同样 ERROR）。
- 期间 doc_line_refs 一族（死引用 / 棘轮 / 散文总数）也已修绿：把 `OPTIMIZATION_LOOP.md`
  的 `parser.py:440` 重钉到现量 `parser.py:444`。
- 我造成的普查漂移已按现量重钉：`test_parametrize_ids_l97.py`（CALLS 485 / READABLE 354 /
  BLIND 131）、`test_parametrize_blind_face_l98.py`（plain 68）、
  `test_export_census_sentinel_l177.py`（语料 (137, 510)）、
  `test_name_path_containment_l259.py`（总数 18）、`OPTIMIZATION_LOOP*.md` 与两支测试
  docstring 里的行号引用（pipeline/export/streaming 位移后重钉）。

## 未做 / 风险

- 增强格式（xlsx、pandas 边、convert 增强目标）仍整份物化：`EnhancedExporter` 的接口按
  整份数据工作，流式化它会改另一族的契约，留给后续单。
- `export_dataset` 的多格式并行改串行：吞吐换峰值，已在 note 与本单报告里写明。
- 未 `git add` / `commit` / `push`。
