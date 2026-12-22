# 导出 `formats` 清单封顶（T409）

- 日期：2026-12-19
- 任务：t409（augmentor 服务端下一项可证伪缺陷；候选池去重后选定）
- 改动面：`augmentor/api/routes/export.py`（常量 + 一处共用判据）+ `augmentor/tests/unit/test_request_and_receipt_bounds_l309.py`（三条守卫）
- 边界：不改导出格式与落盘语义；不碰 t404 的状态机审计面、不碰 t385 的 quality.py。

## 1. 候选清单与筛除（每条给 file:line 与可证伪失败方式）

| # | 候选 | 定位 | 可证伪的失败方式 | 处置 |
|---|---|---|---|---|
| 1 | translate 同路径读-改-写（跨锁丢更新） | `augmentor/api/routes/language.py` 的 translate 端点 × `augmentor/multilingual.py` 的就地写 | 两个并发 translate 指向同一输出文件 ⇒ 后写者用旧快照覆盖前者（丢条目） | **只列不实施**：M 级、改的是并发写口径，需产品拍板 |
| 2 | 任务状态机 / 断点残留（failed 后 checkpoint 可复用） | `augmentor/augmentor/checkpoint.py`、`augmentor/augmentor/pipeline.py` | 任务失败后用残留断点恢复 ⇒ 跳过未完成条目，产物缺行 | **不做**：aug-oc2 的 t404 正在只读审计同一面，避免重叠（captain 确认） |
| 3 | 路由层：非法路径/查询参数、坏 JSON 的错误形态 | `augmentor/api/main.py` 的 `RequestValidationError` 处理器（中文一句） | 非法参数回 500 或英文堆栈 | **已收口，筛除**：实测 `POST /api/dataset/merge` 坏 JSON → 422「参数校验失败：请求体不是合法 JSON」；`page=abc` → 422「page 不是合法整数」；`threshold=abc` → 422「threshold 不是合法数字」 |
| 4 | 「列表长度」无上限：导出 `formats` 清单 | `augmentor/api/routes/export.py` 的 `ExportRequest.formats` / `BatchExportRequest.formats`，消费在 `Exporter.export_batch`（每个格式都把整份数据转换一遍） | 14 个重复的 `json` ⇒ 旧实现 200 并把同一份数据转换/写 14 次（请求体极小、CPU/IO 线性放大） | **选定并实施** |
| 5 | `read_json_file` 缓存把同一只 list 交给所有调用方 | `augmentor/api/deps.py` 的 `_read_items_cached` | 任一调用方原地改 ⇒ 后续请求读到被污染的数据 | **筛除并记档**：逐点探过下游 SDK（aggregator 四策略、splitter、profiler、feature detector、rag formatter），都不原地改入参 ⇒ 当前无产品症状 |
| 6 | chunked 请求体没有 Content-Length 时上传闸看不见尺寸 | `augmentor/api/middleware/upload_gate.py:130-156` | 声明不了长度的大 JSON 体照样整份进内存 | **不重开**：`augmentor/tests/unit/test_upload_gate_l90.py:213` 明确钉着「chunked 那一半边界必须放行，不许因为看不见就拒」 |

## 2. 选定项：`formats` 清单封顶

**缺陷机制**：`formats` 是「每个元素都要把整份数据转换一遍」的清单。请求体里一个字符串元素很便宜，但每个元素都会对每份数据集做一次完整转换 + 落盘。旧实现没有长度约束，重复写同一个格式 N 次就真的做 N 次（与 A402 收的 `datasets` / `inputs` 是同一「小请求体、大工作量」形态）。

**阈值依据（不是拍脑袋）**：`MAX_EXPORT_FORMATS = len(ExportFormat)` = 13，即**受支持格式总数**（`augmentor/augmentor/export_enhanced.py` 的 `ExportFormat`，全包唯一来源）。比它还长的清单只可能是重复项或拼错的格式名，没有额外语义；上界直接取枚举成员数，不手抄数字（A77）。

**修法**（`augmentor/api/routes/export.py`）：

- 常量 `MAX_EXPORT_FORMATS = len(ExportFormat)`（注释写明来源 t409 与「同一列表长度家族」）。
- 共用判据 `_require_formats_within_cap(formats)`：`len(formats) > MAX` ⇒ `HTTPException(400, "formats 最多 13 个，当前 N 个")`。
- 在 `/api/data/export` 与 `/api/export/batch` 的 `try` 第一行调用，**先于**路径解析与 `load_items`。

## 3. RED → GREEN 原文

守卫写在 A402 的既有判据文件里（`tests/unit/test_request_and_receipt_bounds_l309.py`，新类 `TestTheExportFormatListIsBounded`），先跑红：

```
E       AssertionError: {"success":true,"files":{"json":"...\\out1\\train_data_json.json"}}
E       assert 200 == 400
E        +  where 200 = <Response [200 OK]>.status_code
tests/unit/test_request_and_receipt_bounds_l309.py
```

批量导出那一支同形（旧实现同样 200 并开始写产物，而不是 400）。

修后：

```
cd augmentor && python -m pytest tests/unit/test_request_and_receipt_bounds_l309.py -q --no-cov -k "ExportFormatList"
3 passed
```

三条守卫：`MAX+1` ⇒ 400 且 `output_dir` 一个文件都没落；`/api/data/export` 同一条上限；恰好 `MAX` ⇒ 照旧 200 并落产物（上限不是把端点关掉）。

**注入反证**：上面那段 RED 本身就是去掉判据后的读数（旧实现接受 14 个格式并真的转换/落盘，`assert 200 == 400` 当场红）⇒ 判据被删掉时用例必红，不是恒真。

## 4. 连带重钉（只重钉，不改判据）

产品文件插行 17 行（import 1 + 常量与 helper 16），把在册活引用顶移：

- `augmentor/web/src/schemas/full-schemas.ts`：`api/routes/export.py` 的 35/41/47/56 → **52/58/64/73**（ExportResponse / BatchExportResponse / PreviewResponse / ExportFormatsResponse）。
- `augmentor/tests/unit/test_name_path_containment_l259.py`：`api/routes/export.py:56` → **:73**。
- `augmentor/tests/unit/test_http_exception_passthrough_l265.py`：`MEASURED_RAISERS` 112 → **113**、`MEASURED_PRODUCERS` 74 → **75**（新 helper 是闭包里一只直接 `raise HTTPException` 的出声函数；间接面 = 113 − 75 = 38，未变）。
- `augmentor/tests/unit/test_doc_line_refs_l79.py`：A143 那条**历史**引用（`api/routes/export.py` 的原 160 行）从行号断言降成散文点名 —— 它记的是当年初稿的坏引用，不是对今天文件的断言；继续用 `file:line` 断言语法只会随每次插行腐坏（A148 / A357 的既有处置口径）。
- 语料普查：本任务没有新增文件，常数未动（t404 现量 137/501）；全量跑完的读数见下节。

## 5. 门禁（attempt 2，并行改动落定后复跑）

- 定向（本任务面）：`python -m pytest tests/unit/test_request_and_receipt_bounds_l309.py -q --no-cov -k "ExportFormatList"` → **3 passed**。
- 语料普查（按实测最终值重钉，只改数不改判据）：`(137, 501)` → **`(137, 502)`**，
  `+1` 来自并行子项 t416 的 `tests/unit/test_pipeline_input_lineage_l215.py`；产品面 137 未动。
- 连带哨兵（只重钉）：`test_http_exception_passthrough_l265` 的 `MEASURED_RAISERS` 112 → **113**、
  `MEASURED_PRODUCERS` 74 → **75**（新 helper 是直接 `raise HTTPException(400)` 的一只出声函数，
  间接面 113 − 75 = 38 未变）。六份哨兵文件复跑 **111 passed**。
- 全量（任务 Verify 原样）：`cd augmentor && python -m pytest -q` →
  **10952 passed, 2 skipped**，`Total coverage: 99.33%`（门槛 99%），**EXIT=0**。
- 说明：captain 的变体命令 `python -m pytest -q --cov --cov-fail-under=99`（裸 `--cov`）在同一棵树上
  是 **0 failed / 10952 passed**，但覆盖率读到 **98.42%**、EXIT=1。差别来自裸 `--cov` 把
  **测试模块自己**也纳入统计（表里出现 `test_backup_contract_error_codes_l252.py` 等），
  不是产品覆盖回退；仓库配置的 `--cov=...` 口径（上面那一行）是 99.33%。
- docs 门禁：`node scripts/check-docs-integrity.mjs` → 失效 0，EXIT=0。

## 6. 未做 / 理由

- translate 的跨锁 RMW：M 级，需产品拍板（候选 1，只列）。
- 任务状态机 / 断点残留：t404 正在只读审计（候选 2），本轮不重叠。
- chunked 无长度请求体：既有测试明确钉为放行（候选 6），不重开。
- 关于跑法：captain 指出 unit-only 下的 l98 mismatch 与 l223 顺序污染属测试跑法问题、不是本任务回归；本轮门禁只用全量读数为准，未改那两处。
