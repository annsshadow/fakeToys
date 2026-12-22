# augmentor 任务状态机与数据血缘只读审计 + S 级修复（t404）

- 日期：2026-12-18
- 任务：t404（只读盘点 → 产可证伪候选 → 只实施 S 级一条）
- 方法：先只读盘点生命周期写入点/血缘字段/断点恢复语义 → 产 3 条候选（含排除项）→ 仓外临时目录只读探针复现 → 只对成立的一条做 RED→GREEN。
- 取证探针跑在仓外 `<TEMP>`，未入仓；未碰 git/真值；未改产品之外的文件。
- note 编号顺延 008（001-006 已存在）。

## 1. 只读盘点：状态机与血缘写入点

### 1.1 任务状态机（没有显式状态字段，靠两处文件隐式表达）

- `api/routes/augment.py`：`start_augmentation`（:174-222）起后台任务，task_id 由 `AugmentorPipeline.build_task_id(str(input_path))`（:216-217）算出，先 `p.augment_dataset(...)` 再 `_remember_report`；`_MAX_REPORTS=200` 的 LRU 报告缓存（:29-61）；`get_augment_report`（:230-240）；`delete_checkpoint`（:248-261）；`get_augment_progress`（:270-299）支持点名 task_id，peek 只读。
- 状态是**隐含**的：断点文件存在 = running/暂停，报告存在 = completed。没有 running→completed/failed/cancelled 的显式状态列，也没有失败态入口——后台任务抛异常只落日志，前端靠轮询报告是否出现判断。
- `augmentor/checkpoint.py`：`CheckpointData`（:21-33，10 字段，含 completed_indices/failed_indices）、`create_checkpoint`（:180-213）、`load_checkpoint`（:291-309，消费型：合并增量落盘 + 清增量）、`get_remaining_indices`（:659-688，`processed = set(completed + failed)`）、`delete_checkpoint`（:691-718）。
- 血缘语义：`get_remaining_indices` 把 failed 也当"已处理"排除，所以**失败条目在续传时不会被重试**，除非显式删断点。

### 1.2 数据血缘（augmented_output → 原始输入）

- `pipeline.py` `_filter_by_score`（:275-299）与 `augment_seed` 质量检查重建分支（:917-928）都把产物字典的 `"input": ""` **写死**，原始 `seed_item.get("input")` 未进产物；`_generate_variants` 同样以空 input 造变体。⇒ 增强产物只剩 `instruction`（生成文本）与 `output`，无法追溯到是哪一条原始样本生成的。
- `augment_dataset` 报告字段：`input_count=len(items)`、`output_count=len(all_results)`、`errors=list(errors)`、`progress=get_progress(ckpt)`（:833-857）。

### 1.3 断点恢复与重复运行

- `augment_dataset`（:514-857）：`task_id=build_task_id(input_file)`（:582）；`use_checkpoint` 时 `load_checkpoint`，`remaining_indices=get_remaining_indices(ckpt, actual_length=len(items))`，`skipped=len(items)-len(remaining)`（:589-594）；`skipped>0` 时载入 output_file 到 all_results，文件不存在则仅 warning（:612-629）；三分支（async/threadpool/串行）只处理 remaining_indices；末尾 `save_checkpoint` → dedup → `atomic_write_json(output_file, all_results)` → version snapshot / vector → 报告。
- `build_task_id(input_file)`（:169-183）：`md5(str(Path(input_file).resolve()))[:12]`，**只基于输入路径**，不含输出路径、输入内容哈希、配置参数（use_quality/use_dedup）。

## 2. 可证伪候选表

| # | 级别 | 候选（代码证据） | 复现路径 | 期望行为 | 判定 |
|---|---|---|---|---|---|
| A | **S（已实施）** | `build_task_id` 只含输入路径（:169-183）；`skipped>0` 且 output_file 不存在时仅 warning（:612-629），remaining 已为空、三分支都不进循环 → all_results 保持 `[]`，末尾写出空数组，报告 output_count=0/errors=[]/progress=100% | 同输入首跑到 out1 得 2 条 → 换 out2（新路径）重跑。探针读数：`RUN1 out1_count=2`；`RUN2 out2_exists=True out2_count=0 report_output_count=0 report_errors=0 progress=100%` | 断点与产物脱节时应从头重跑全部条目，而不是静默写空成功 | **成立**：静默数据丢失，与 t56「无模型静默空成功」同族但触发路径不同（remaining=[] 时不进循环，`_require_model_backend` 根本不被调用），不重复报 |
| B | M（未实施，仅报告） | 产物 `"input": ""` 写死（:275-299 / :917-928），血缘断裂 | 任一增强条目生成后，产物字典无法回溯到原 seed 的 input 字段 | 产物应保留可追溯的来源下标或原始 input/指令 | **成立但 M**：影响血缘/可审计性，不直接丢数据；改动会触及产物 schema（既有测试与下游字段），超出本轮"只实施 S 级一条"边界，留待后续 |
| C | 排除 | 失败条目续传不重试（`get_remaining_indices` 排除 failed，:686） | 部分失败后重跑 | 需判断"部分失败重跑是否重复累加" | **非缺陷**：失败项被排除，不会重复累加；是否重试失败项是设计选择（删断点即可），无证据表明是缺陷 |
| D | 排除 | task_id 不含配置参数，改 use_quality/use_dedup 重跑复用旧断点 | 同输入改配置重跑 | 应按新配置重新生成 | **非缺陷/不入本轮**：与 A 同根（task_id 派生口径），A 的修复已覆盖"产物缺失从头跑"这一最危险表现；改配置但产物仍在时复用旧结果是既定口径，不在本轮证伪范围 |

## 3. 实施（S 级候选 A）

- **根因修复**：断点恢复后，若 `skipped>0` 且 output_file 不存在（断点与产物脱节），丢弃陈旧断点、重建一份、remaining 置为全部条目、skipped=0 —— 让本轮从头重跑，而非静默写空。选此方案而非改 `build_task_id`：后者是 staticmethod 且 API 层（A408）用它生成返回给前端的 task_id，签名变动破坏 API 契约；也不给 `CheckpointData` 加字段（既有测试直接构造 10 字段 dataclass，加字段破坏序列化/守卫）。
- **零行号漂移**（遵循本仓 A127/L180/L193 口径）：call site `pipeline.py:629` 压回单行 `ckpt, remaining_indices, skipped = self._recover_missing_output(task_id, ckpt, items, remaining_indices, skipped)`；实现放类末尾新方法 `_recover_missing_output`（:1146-1167）。原因：文档 `OPTIMIZATION_LOOP_2.md` 有 `pipeline.py:661/962/1024` 等活引用，若在 629 处插入多行会使其落到非代码行，触发 a184 行号守卫（实测初版插 14 行 → anchor_claims 35→34、dead_line 0→4 两个红）。新方法 docstring 不含 `file:line`，不污染 census。
- **收窄条件以保断点续传契约**：`_recover_missing_output` 只在 `remaining_indices` 为空（断点声称无待处理项）时兜底重跑；若 remaining 非空（部分进度续传、上一轮产物尚未写出）直接原样返回，保持只跑剩余条目的语义。这一收窄来自下面的回归修复——初版无条件重跑会破坏 R4 断点续传。
- **RED→GREEN**：
  - 测试 `augmentor/tests/unit/test_checkpoint_output_loss_t404.py::TestResumeWhenOutputMissing::test_completed_checkpoint_with_missing_output_reruns_full`（新文件，注入假 seed + 假后端，首跑 out1→2 条，换 out2 重跑断言非空）。
  - RED 原文：`assert 0 == 2`，伴随 log `pipeline.py:629 断点显示已处理 2 条，但输出文件不存在，仅能保留本轮结果`（1 failed，EXIT=1）。
  - GREEN：同测试 `1 passed in 20.58s`，EXIT=0。
- **回归发现与修复（全树 pytest）**：初版无条件重跑使既有集成测试 `tests/integration/test_pipeline.py::TestResumeAfterInterruption::test_partial_checkpoint_resumes_only_remaining_items` 由期望 6 变成 15——该用例预置断点完成 0/1/2、输出文件不存在、remaining=[3,4]，期望只处理剩余 2 条（共 6），无条件重跑把已完成条目重复生成。RED 原文：`assert 15 == 6`。修复：call site 多传 `remaining_indices`，`_recover_missing_output` 开头 `if remaining_indices: return ckpt, remaining_indices, skipped`。修复后该集成测试 + rerun_reuses + t404 单测 = 3 passed，EXIT=0。
- **回归确认**：定向 `test_checkpoint_output_loss_t404.py + test_comment_refs_a184.py` = 28 passed，EXIT=0（a184 全部行号守卫 + t404 单测，确认零漂移）。
- **语料守卫连带重钉**：新增 1 个测试文件（`test_checkpoint_output_loss_t404.py`）使 l177 测试面 500→501，产品面 137 不变（pipeline.py 只改内容）。`tests/unit/test_export_census_sentinel_l177.py` 的 `(137,500)` 断言与注释重钉为 `(137,501)`，附 t404 条目。这是本仓每次增测试文件的标准动作（改数不改判据）。

## 4. 门禁结果说明（重要）

- 全树 `python -m pytest -q -o addopts=""`：这是 l98/l177 守卫要求的语境（采到 e2e/integration/unit 全部顶层目录）。本次全树 = 3 failed / 10944 passed / 2 skipped / 1 error，其中本任务改动相关的测试全部转绿：t404 单测、集成续传回归、l177 语料计数守卫（重钉 `(137,500)`→`(137,501)`）均 EXIT=0。余下 3 failed + 1 error 全部归因于并行任务 t409 对 `api/routes/export.py` 的未提交改动（详见下方逐条），本任务不越界修改。
- **l265 的两处漂移与本任务无关**：全树有两只 `test_http_exception_passthrough_l265.py` 用例报红（原文 `assert 113 == 112` / `assert 75 == 74`）。l265 守卫（:56 `API = ROOT / "api"`）扫描 `augmentor/api/` 下的 raiser 闭包与 producer；本任务全程只改 `augmentor/augmentor/pipeline.py` + tests，未碰 `api/`。根因是并行任务 t409（aug-oc，仍 in_progress）在 `api/routes/export.py` 新增 `_require_formats_within_cap`（含 `raise HTTPException`），使 MEASURED_RAISERS 112→113、MEASURED_PRODUCERS 74→75。该常数的重钉属 t409 连带工作，按团队边界约定本任务不碰。
- **a184 `dead_line` 的红同样来自 t409**：全树 `test_comment_refs_a184.py::TestHardZero::test_no_line_reference_lands_on_a_non_code_span` 报红（`assert 5 == 0`），5 条证据全部指向 `api/routes/export.py:35/41/56/160` 落到非代码行（`test_doc_line_refs_l79.py:218`、`test_name_path_containment_l259.py:4`、`full-schemas.ts:96/225/230`）。根因是 t409 在 export.py 的 `@@ -31,6 +32,22 @@` 处插入 16 行（新枚举上限 + 新函数），把上述行号引用的落点整段推移；没有一条指向本任务改的 `pipeline.py`。本任务的 `pipeline.py` 改为零行号漂移（call site 压单行 + 新方法置于类末尾），定向 a184 全绿（见 §3）。行号重钉属 t409 连带，本任务不碰。
- **l223 的 ERROR 是顺序污染、非本任务缺陷**：全树 `test_api_doc_field_hints_l223.py::test_no_unbound_tokens` 报 ERROR，单独重跑该节点 = PASSED（EXIT=0），即随全树其他测试残留状态而变，非静态失败；与 t404 改动无关。
- `python -m pytest tests/unit -q -o addopts=""`：会报 l98（`test_parametrize_blind_face_l98.py`）5 个 ERROR，原文 `RulerNotProven: 本次只采到子集：['e2e', 'integration'] 目录一条用例都没有`。原因：l98 的 `collected` fixture（:523-547）硬性要求采到 `tests/` 下**全部三个顶层目录**，unit-only 跑必然不满足。这是**门禁命令与守卫设计的固有 mismatch，与 t404 改动无关**（t393 收尾时的 10943 passed > unit-only 的 9319，历史"全量"实际是全树 pytest）。l177 在 unit-only 下也已随重钉转绿。

## 5. 边界与改动文件

- 只读阶段未改任何文件；实施阶段只改 `augmentor/augmentor/pipeline.py`（call site + 新方法）、新增 `augmentor/tests/unit/test_checkpoint_output_loss_t404.py`、重钉 `augmentor/tests/unit/test_export_census_sentinel_l177.py`（语料计数），加本 note。未碰 git/真值/其他子项目；未碰 aug-oc 的 t385 文件（quality.py 等）。
- 探针脚本 `<TEMP>\t404_probe.py` 在仓外临时目录，未入仓。
