# t646 — augmentor 审计遗留盘点（只读）与下一项判定

- 日期：2026-12-20
- 任务：t646（attempt 2 `d1b86832-03cf-45e0-89d8-62db5146a90c`；attempt 1 被改派）
- 范围：`docs/work/augmentor/audits/`、`docs/work/augmentor/notes/` 的未修项、`OPTIMIZATION_LOOP_2.md` 的 Backlog 终局标记，以及任务点名的 t29/t33/t39/t43/t50/t55/t599/t609/t627 系列
- 结论：**盘点后没有满足「确定性缺陷 + 不依赖产品拍板 + 可验证 + S/M」的候选 ⇒ 零产品代码改动，如实交表。**

## 1. 账本 Backlog 现量

`augmentor/OPTIMIZATION_LOOP_2.md` 的 Backlog A（第 218 行起）与 B（第 459 行起）逐表行解析（脚本按行首 `|` 取数据行，排除表头与分隔行）：

- A 区 **151** 个数据行、B 区 **29** 个数据行；
- 含终局标记（`已修` / `已收口` / `已关闭` / `~~…~~` / `不做` / `维持现状` 等）的行 = **全部**；无标记行 **0**。

⇒ 与 `docs/work/augmentor/audits/2026-12-16-001-augmentor-remaining-inventory.md` 的结论一致：账本上没有开着的待办。该盘点当时已把余项归为「需产品口径」与「不建议做」，本轮复查未变。

## 2. 候选清单（来源 → 现状取证 → 为何没修 / 是否仍有价值）

| # | 候选 | 来源 | 现状（本轮取证） | 为何没修 / 是否仍有价值 |
| --- | --- | --- | --- | --- |
| 1 | A355 跨进程写锁 / 部署形态 | 账本 A355；`augmentor/augmentor/atomic_write.py:162 path_lock` | 仍是进程内 `RLock` | 需部署形态拍板（文件锁 / 单写者队列 / 乐观并发）；生产单进程下已够用。**仍需产品/运维拍板，不做** |
| 2 | A376 DiskCache 跨实例互抹 | 账本 A376；`augmentor/augmentor/cache.py` | 维持现状 | 同上；增量索引还涉存量 `_metadata.json` 迁移。**不做** |
| 3 | A384 配置跨进程并发 + YAML 注释 round-trip | 账本 A384；`config.save_config`、`api/routes/config.py` | 维持现状 | 同上；注释 round-trip 需 `ruamel.yaml` 依赖决策。**不做** |
| 4 | A271 五节「无消费者可关」 | 账本 A271；`api/stage_gate.py STAGE_ENDPOINTS` | 无动作 | 真接出消费者时补映射即可，不是缺陷。**不做** |
| 5 | 质量闸 fallback 判据偏差 | `audits/2026-12-17-001-quality-gate-fallback-audit.md` | `relevance` 在 cross-encoder 缺失时拿 n-gram 值硬比 0.6；审计给了修法 A（加 `relevance_evaluated` 重归一化）与 B（回执诚实暴露退化） | 两者都要产品拍板，且修法 A 需真模型环境验证。**不做** |
| 6 | 版本聚合页：删除「当前版本」探针未覆盖；9 处 `rowKey=index` 弃用告警 | `audits/2026-12-17-001-augmentor-web-versions-aggregate-deep-dive.md` §4 | 删除当前版本须先回滚；antd 弃用告警仍在 | 前者是测试面缺口，后者是弃用告警，都不是可用性缺陷。**不做** |
| 7 | web 可用性审计 10 项 | `audits/2026-12-16-003-augmentor-web-usability-audit.md` | 抽查已修：回滚 `Popconfirm`+忙态（`VersionTimeline.tsx:4,29-44`）、Versions 表 loading（`Versions.tsx:96,156,184`）、Analysis 失败提示（t501/t616）、批量导出候选（`Export.tsx:54`）、删除二次确认（`DataManagement.tsx:699-718`）、`default_model` 空串不落盘（`Settings.tsx:198-199`）、API key trim（`Settings.tsx:235-237`） | 共用 loading 一项已由 t488/t492/t495/t501/t510 按动作键拆分；#10 余项（System 用 `window.prompt`、Augmentation 刷新断点无 loading 等）是风格/微 UX。**不是缺陷，不做** |
| 8 | 目录名被当数据文件（load/update/delete 503、analyze 500） | `audits/2026-12-16-002-augmentor-cache-data-audit.md` | 已修：`api/routes/data.py:137-139` 先 `exists()` 再 `is_file()` → 400「不是数据文件」 | 已闭环 |
| 9 | round6 A：`/api/export/batch` 的 datasets 无数量上限 | `audits/2026-12-19-004-round6-server-audit.md` §2 | 已修：`MAX_BATCH_EXPORT_DATASETS = 100`（`api/routes/export.py:33`，校验 :143，前置读文件之前） | 已闭环 |
| 10 | round6 B：translate 就地翻译跨锁 RMW 丢更新 | 同上 §3 | 已修：`mutate_json_file` 锁内合并（`api/routes/language.py:93-104,246`） | 已闭环 |
| 11 | round6 低项：`export_batch` 部分成功后抛错、已落盘文件不回滚 | 同上 §5 | 仍未改 | 权衡题（部分产物常可复用），审计本身不建议立项；要动先定「导出是否承诺原子」。**不做** |
| 12 | 血缘 B：增强产物 `"input"` 写死空串 | `notes/2026-12-19-008-augmentor-task-state-lineage-audit.md` 候选 B | 已修：`pipeline.py:239/320/946` 用 `seed_input` / `item.get("input")` | 已闭环 |
| 13 | t631：增强格式（xlsx/pandas 等）导出仍整份物化 | `notes/2026-12-20-041-export-stream-memory-t631.md`「未做 / 风险」 | 未改 | 流式化要改另一族的写接口契约（openpyxl/pandas），是 L 级，**留给后续单** |
| 14 | 两处 skip | `tests/unit/test_config_gates_l82.py:573`（export 节没有开关）、`tests/unit/test_upload_ceiling_l87.py:580`（工作目录没有真实数据集） | 都在作者工作树条件下跳过 | 不是「跳过失败」，是环境相关，干净 CI 下语义不变。**不做** |
| 15 | t599 / t609 / t627（任务点名） | 对应 notes | t599 格式清单失败重试已修；t609 键盘可达性零缺陷；t627 大列表渲染窗口已修 | 三份 note 均无遗留待修项 |

## 3. 为什么本轮零改动

判据要求「确定性缺陷或可量化改进、不依赖产品拍板、有现成测试面」。上表里：

- 已闭环（#8–#10、#12、#15）：无需再做；
- 需产品/部署拍板（#1–#3、#5、#11、#13）：无口径就不能改；
- 设计如此或非缺陷（#4、#6、#7 余项、#14）：改了才是越界。

没有一项能同时满足「先红后绿」与「注入反证」两件事。按任务第 3 条，**不凑数**。

## 4. 门禁

- `cd augmentor && python -m pytest -q`（含 `--cov-fail-under=99` 覆盖率门槛）：EXIT=0，**11022 passed / 2 skipped**，总覆盖率 **99.33%**（门槛 99%），497s；两处 skip 为环境相关（见上表 #14）。
- `node scripts/check-docs-integrity.mjs`：EXIT=0，58 份 solutions、失效 0、tracked 7337。

## 5. 变更文件

- 仅新增本 note；产品代码、测试、账本零改动。未 `git add` / `commit` / `push`，未碰 `.local.keys`。
