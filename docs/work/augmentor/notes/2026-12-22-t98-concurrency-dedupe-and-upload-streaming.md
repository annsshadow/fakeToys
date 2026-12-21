# t98 · augmentor 同输入并发去重 + JSONL 上传流式落盘

日期：2026-12-22 · 执行人：augmentor-dev · 范围：仅 `augmentor/`

## 来源（t90 实测，note `2026-12-22-t90-round2-real-paths.md`）

- ① 同一输入并发跑两次增强，模型被打了 **12 次而不是 6 次**：`task_id` 只由输入路径派生，两个请求共用断点却各自重跑。
- ② 30 MB JSONL 上传：服务端 RSS 从 120.8 MB 峰值到 **392.6 MB**（约 9×）。

## ① 并发去重（`api/routes/augment.py`）

`_InflightRun` + `_run_deduped(task_id, options, output_path, run)`：

- 先到者登记占位并真正执行；
- 同参数（`use_checkpoint/use_quality/use_dedup/use_async` 全同）的后到者**等待**先到者，完成后把先到者的产物复制到自己的输出路径（`path_lock` 内），报告里的 `output_file` 换成自己的；
- 参数不同、先到者抛错、先到者有失败条目或产物已不在：后到者自己正常跑一遍，不吃掉正确性；
- 不同 `task_id`（不同输入）之间没有任何共享，并发度不变（测试用执行时间窗重叠来钉）。

边界：与既有的 `_REPORTS` 报告缓存相同，只对**单进程**部署有效；多 worker 各有一份占位表。后到者会阻塞等待先到者跑完（可能是长时间任务）——这是为了不把「重复请求」变成「静默少写一个产物」。

## ② 内存（`api/routes/data.py`）

JSONL 上传不再「整份解析成 items 再整份写盘」，而是 `_write_jsonl_upload_locked`：逐行 `json.loads`、逐条写进临时件（紧凑 `separators=(",", ":")`、`allow_nan=False`，与 `atomic_write_json` 逐字节相同），写完在 `path_lock` 内 `atomic_replace`。坏行 / 形态错误时目标文件保持原样、临时件清理。

- 形态判据抽成 `api/deps.py` 的 `assert_dataset_item`，`assert_dataset_shape` 复用它 ⇒ 两条路的 400 文案不会漂移。
- `_reject_table_input_lies` / `_empty_records_error` 同样抽出来由两条上传边共用。
- 非流式那条路（JSON 数组、csv/tsv/xlsx）在写盘前 `content = b""` 放掉整份字节。

实测（tracemalloc，10 万条 JSONL，同一进程先流式再整份解析 + 整份写）：

| 路径 | 峰值 |
| --- | --- |
| 流式落盘 | 0.1 MB（增量；输入 13 MB 字节在测量窗口外） |
| 整份解析 + 写 | 71.7 MB |

两份产物逐字节一致。真实 30 MB 上传的 RSS 读数见 t90（392.6 MB）；本机没有稳定的绝对 MB 阈值，所以回归测试用**相对阈值**（流式 < 整份的一半）。

## 验证

- 新增 `tests/unit/test_augment_dedup_t98.py`（6 例）与 `tests/unit/test_upload_jsonl_stream_t98.py`（6 例）→ 12 passed。
- 受影响套件（upload 全套、augment 路由、data 路由、deps 形状判据、RMW、passthrough、尺子）→ **679 passed, 1 skipped**。
- `ruff check`：改动行 0 新增错误（`api/` 这些文件本来就有大量存量 UP006/UP045，未动）。
- 尺子维护：`tests/unit/test_http_exception_passthrough_l265.py` 的常量按新测量更新（`MEASURED_RAISERS` 118、`MEASURED_PRODUCERS` 76、`MEASURED_INDIRECT_RAISERS` 42、`MEASURED_PAIRED_CALL_ONLY` 43、`MEASURED_LOAD_ONLY_TRIES` 去掉 `upload_data` 共 12 项）。

## 没能做到的

- **覆盖率数字**：本机 `pytest-cov` / `coverage run` 都在收集阶段崩在 numpy `ImportError: cannot load module more than once per process`（`COVERAGE_CORE=sysmon` 也一样）⇒ 本轮拿不到覆盖率前后对比，只能给测试计数与内存 A/B。
- csv/tsv/xlsx/JSON 数组仍整份进内存（表格要 pandas、JSON 数组要整段解析）；JSONL 是实测最痛的那一格，本轮只解它。
- 模型响应缓存：顺序重跑时 0 次 HTTP 调用是缓存命中，不是跳过——同一输入换输出路径的语义已由 `_recover_missing_output` 兜住。

## 残留风险

- 后到者阻塞占线程（极端并发下有线程池饥饿的理论风险）。
- 多 worker 部署没有去重，需要跨进程锁（如文件锁）才能覆盖。
- 上传体的原始字节仍在内存（`file.read()` 一次读完）；要再降得改成分块读入临时文件。