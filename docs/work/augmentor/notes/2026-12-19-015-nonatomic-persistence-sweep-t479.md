# 全仓非原子持久化点排查（T479）：转换产物半读

- 日期：2026-12-19
- 任务：t479（t466 同类风险的收尾）
- 性质：先枚举并判定全部持久化写点，只修能自然复现的那一处；其余逐条给例外理由。
- 门禁：`cd augmentor && python -m pytest -q`（全量，覆盖率门槛 99%）、`node scripts/check-docs-integrity.mjs`。

## 1. 枚举（AST 扫 `augmentor/**` + `api/**`）

判据：`open(..., 'w'/'wb'/'a'/<表达式>)`、`json.dump`、`np.save`、`pickle.dump`、`Path.write_text/write_bytes`、
`shutil.copy/copy2`、DataFrame 的 `to_csv/to_excel/to_parquet/to_json`，以及磁盘缓存（response cache、vector、
embeddings、导出、上传落点）。共 30 处（见下表分族）。

## 2. 逐点判定（原子？读写互斥？→ 处置）

| 写点 | 原子 | 读写互斥 | 处置 |
|---|---|---|---|
| `augmentor/atomic_write.py:107,128`（`atomic_write_json/text` 内部临时件） | 是（临时件 + `os.replace` 重试） | 调用方决定 | **权威 helper**，本轮新增 `atomic_replace()` 供非 JSON 写边复用同一重试 |
| `augmentor/vector/faiss.py`（向量 + meta） | 是（t466） | 是（`path_lock`） | 已修（t466），不重开 |
| `versioning.py` / `version_control.py`：索引、manifest、内容对象 | 是（t366 等） | 是 | 已修 |
| `versioning.py:133` / `version_control.py:133`（历史封顶重写） | 是（临时件 + replace） | 写侧持锁 | 已修 |
| `versioning.py:108` / `version_control.py:109` / `checkpoint.py:418` / `quality.py:397`（历史/增量/审计 JSONL 追加） | 否（追加） | 追加语义 | **例外**：只追加的日志/增量；读侧要么按行解析并跳过坏尾行（checkpoint 的 `_read_delta`、`get_history`），要么是人类/外部工具读取。不改成原子重写（会失去 O(1) 增量）。 |
| `cache.py:328`（DiskCache 值写） | 否 | 实例锁 | **既有例外**（L160 / A376 已拍板）：读侧把坏 JSON 当未命中重算。 |
| `version_control.py:261,281`（data/version 快照） | 否 | 锁内 | **既有例外**（L161 拍板）：读侧响亮抛异常，属可恢复代价。 |
| `streaming.py:526`（StreamWriter） | 否 | 无 | **既有流式语义**：写入期间目标必然是半份（这正是「流式」的定义）；L201/L202 已拍板崩时保留明确的截断形态，读侧 `StreamReader` 跳过坏尾行。重开等于推翻 L201/L202，不做。 |
| CLI 报告输出：`cli/commands/{analysis,data_ops,ops,quality}.py`、`cli/io.py` | 否 | 无 | **例外**：一次性命令，写完即退出，无并发读者（既有口径）。 |
| `quality_report.py:452,455`（报告落盘） | 否 | 无 | 同上（报告面，无仓内并发读者）。 |
| `profiling.py:260`（画像保存，API 可达） | 否 | 无 | **同类残留**：窗口是毫秒级单次写；本轮未改（见 §4）。 |
| `indexer.py:547`（索引导出） | 否 | 无 | **同类残留**：SDK 一次性导出，无仓内并发读者。 |
| `export.py:276` / `export_enhanced.py:195,204,214`（CSV/TSV/JSONL 导出） | 否 | 无 | **同类残留**：产物是给外部工具/下载的格式，API 的 `read_items` 只读 JSON 数组；仍是同一类风险，列在 §4。 |
| `comparison.py:322`、`visualize_enhanced.py:224,239`、`benchmark.py:164` | 否 | 无 | **例外**：报告/图表/基准文件，SDK 或 CLI 一次性写，无仓内并发读者。 |
| `converter.py:1001`（转换产物，API `/api/dataset/convert` 可达） | **否（改前）** | 无 | **真缺陷，本轮修**（§3） |
| `auto_test.py:175`、`dataset_ops.py:447,546`、`dedup.py:253`、`migration.py:221`、`pipeline.py:1023`、`validation.py:928`、`export_enhanced.py:160`（`copy` 族） | 取决于用途 | — | 逐个读过：都是把临时/中间件搬进最终落点或原子写的一部分，不是「对共享数据文件的半份写」 |

## 3. 真缺陷：`converter._write_file` 直接截断目标文件

- **机制**：`/api/dataset/convert` → `converter.convert_file` → `_write_file`。旧实现 `open(path, 'w')` 先截断再逐条写；
  同一路径是数据根里的数据集，`/api/data/load`、导出、二次转换都可能同时打开它。
- **自然复现**（无钩子、无线程时序技巧：写线程跑完整次转换，读线程反复 `json.loads` 同一路径）：
  旧实现实测红，原文：

```
AssertionError: ["JSONDecodeError('Expecting value: line 1 column 1 (char 0)')",
 'JSONDecodeError("Expecting \\',\\' delimiter: line 35976 column 33 (char 655448)")']
```

- **修法（最小、复用既有 helper）**：`_write_file` 写到同目录临时件（保留扩展名，`_infer_format` 口径不变），
  完成后调 `atomic_write.atomic_replace()`（新公开包装，复用既有的 `_replace_with_retry`，含 Windows 占用重试）。
  失败时目标保持原样、临时件清掉。
- **GREEN**：`tests/integration/test_converter_output_atomic_t479.py` → **2 passed**（自然并发 + 注入反证）。
- **注入反证**：把 `_replace_with_retry` 注入成抛 `OSError` ⇒ 转换失败、旧快照原样还在、临时件清空。

## 4. 同类残留（本轮不改，理由）

`export.py` / `export_enhanced.py` 的 CSV/TSV/JSONL、`indexer.export`、`profiling.save_profile`、
`quality_report.save_quality_report` 仍是「整份写」。它们与本轮修的是同一形状，但：
(a) 写窗口是毫秒级单次写，仓内没有并发读者（API 的数据读只收 JSON 数组，CSV/TSV/JSONL 是外部消费）；
(b) 逐处改成原子替换要连带各自的门禁与测试，属另一轮的量。
记在这里，等有真实并发读者或统一写边时一起收。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `python -m pytest tests/integration/test_converter_output_atomic_t479.py tests/unit/test_converter.py tests/unit/test_atomic_json_write_l99.py -q --no-cov` | EXIT=0：**205 passed** |
| 语料/行号/内容名册/出声面守卫复跑 | EXIT=0：**311 passed** |
| `python -m pytest --cov=augmentor --cov-fail-under=99 -q`（全量） | EXIT=0：**10981 passed / 2 skipped**；**Total coverage: 99.34%**（门槛 99%） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

连带重钉（只重钉，不改判据）：`api/routes/export.py` 无关；本轮是 `converter.py` 顶部 +2 行 import 与 `_write_file` 拆分造成的活引用平移
（`OPTIMIZATION_LOOP.md` 的 203-207/211-213/212-213/35-45 → 205-209/213-215/214-215/37-47、
`OPTIMIZATION_LOOP_2.md` 的 56/91 → 58/93、`web/src/types/api.ts` 与 `tests/unit/test_transform_wiring_l229.py` 同步），
语料普查 `(137, 506)` → **`(137, 507)`**（新增本任务的集成测试文件，产品面 137 未动）。

## 6. 未做 / 边界

- 没有重开 L160 / L161 / L201-L202 / A376 的既有拍板。
- 没有改 streaming 的流式语义、没有改日志/历史的追加语义。
- 未碰 `.local.keys`，未 git add/commit/push。
