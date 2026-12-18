# augmentor 其余路由同类 RMW 丢更新排查（t427）

- 日期：2026-12-19
- 范围：`augmentor/api/routes/**` 及被调用的 service / atomic 工具（`augmentor/dataset_ops.py`、`augmentor/converter.py`、`augmentor/aggregator.py`、`augmentor/rag.py`、`augmentor/atomic_write.py`、`augmentor/api/deps.py`）
- 背景：t419 只修了 `language.translate` 的就地读-改-写；本单查同类模式。
- 未提交：按要求不动 git。

## 清单

判定口径：只有「同一文件的读与整份写之间可以被另一个请求插入一次持锁写」才算；
输出与输入不同文件时，写的是单写者目标，不算。

| 位置 | 模式 | 判定 |
| --- | --- | --- |
| `augmentor/api/routes/dataset_tools.py:412-416` `_dump` → `atomic_write_json` | 整份写，无锁；由调用方决定 | 本身不是 RMW |
| `augmentor/api/routes/dataset_tools.py:774` convert（输入==输出） | 读输入 → `DatasetConverter.convert_file` 变换 → `_dump` 写回 | **真缺陷**（已修） |
| `augmentor/api/routes/dataset_tools.py:816` merge（输出∈输入） | `DatasetOperations.merge_files` 读 :206 → 合并 → 写 :234 | **真缺陷**（已修） |
| `augmentor/api/routes/dataset_tools.py:854` sample（输入==输出） | `DatasetOperations.sample_file` 读 :403 → 抽样 → 写 :411 | **真缺陷**（已修） |
| `augmentor/api/routes/dataset_tools.py:895` split（输入∈分片产物） | `DatasetOperations.split_file` 读 :507 → 切分 → 写 :520 | **真缺陷**（已修） |
| `augmentor/api/routes/dataset_tools.py:944` aggregate（输出∈输入） | 逐文件读 → `DataAggregator.aggregate` → `_dump` 写回 | **真缺陷**（已修） |
| `augmentor/api/routes/dataset_tools.py:991` rag（输入==输出） | 读输入 → `RAGFormatter.format` → `_dump` 写回 | **真缺陷**（已修） |
| `augmentor/api/routes/language.py` translate 就地 | t419 已修为锁内重读按内容键合并 | 已修 |
| `augmentor/api/routes/data.py:253-307` update / delete | `mutate_json_file`：锁内读-改-写 | 不算 |
| `augmentor/api/routes/data.py` upload | `write_json_file_locked` | 不算 |
| `augmentor/api/deps.py:908` `save_items` | 整份写；只被测试调用，无并发请求路径 | 不算 |
| 六个端点的非就地分支（输出≠输入） | 读一个文件、写另一个文件 | 不算（单写者目标） |

## 触发序列（修复前）

1. 请求 A（如 `POST /api/dataset/sample`，`input_file == output_file`）在锁外读入旧快照并开始变换。
2. 请求 B `PUT /api/data/update/{file}?index=0`（`mutate_json_file`，持锁）完成落盘。
3. A 变换结束，把 1 里的旧快照整份写回 ⇒ B 的修改丢失；B 若是 `DELETE`，被删条目复活。
4. 两个请求都回 200。

## 修复（M）

- `augmentor/api/deps.py` 新增 `run_in_thread_locked(file_path, func, *args)`：在 `asyncio.to_thread` 里持 `path_lock(file_path)` 执行，与 `mutate_json_file` 共用同一把锁。
- `augmentor/api/routes/dataset_tools.py` 六个端点在「输出与输入同一文件」时改走 `run_in_thread_locked`；就地分支里用锁内重读（`read_items`）再变换，锁覆盖「读 → 变换 → 写」整段。
- 非就地分支保持原样（`run_in_thread`）。

## 证据

- 新增 `augmentor/tests/integration/test_transform_inplace_rmw_t427.py`（两请求真交错：用闸把变换停在「读完、还没写」，再发持锁写）。
- RED：对修复前的 `dataset_tools.py`（`git checkout --` 原版）运行 → `7 failed`，失败点都是「并发修改不在落盘内容里」/「已删条目复活」，不是 500。
- GREEN：恢复修复版（SHA256 `8ED907FDC2B81A8B66F7F802ECC613FF2DA7748486886413C8ACEA5AC09136EF` 前后一致）→ `7 passed`。
- 定向合并套件（t427 + t419 + rmw census + dataset_tools/rag/aggregator/sampler/splitter/converter 相关）→ `491 passed`。
- 全量 `python -m pytest -q` → `10961 passed / 2 skipped`，覆盖率 99.33%（门槛 99%）。
- `node ../scripts/check-docs-integrity.mjs` → 失效 0、`.tmp-*` 临时产物 0。

## 随行口径修正（只动引用，不动判据）

- 新增 `run_in_thread_locked` 后 `deps.py` 的行号位移，以及 `dataset_tools.py` 六个端点的就地分支让该文件普遍 +2：`web/src/schemas/full-schemas.ts` 的 16 条类锚点按现量重钉；`OPTIMIZATION_LOOP.md` 的三处（`:576`→`:578`、`sample` 路由 `:769`→`:855`、A63 的 `:641-642`→`:643-644`）；`OPTIMIZATION_LOOP_2.md` 的三处（A290 的 `:802`→`:811`、`:280`→`:282`、校验端点 `:462`→`:464`）。`test_line_ref_content_audit_l342.py` 与 `test_comment_refs_a184.py` 的现量随之通过，判据阈值一格未改。
- `test_export_census_sentinel_l177.py` 的语料计数 503 → 504（新增一支零 parametrize 的测试文件，产品面 137 不变）。
