# 向量索引读路径并发一致性：status 读到半份索引（T466）

- 日期：2026-12-19
- 任务：t466（读路径并发一致性）
- 性质：只修自然复现出来的那一处；其余 GET 数据端点逐条筛除（见 §2）。
- 改动面：`augmentor/augmentor/vector/faiss.py` + 新守卫
  `augmentor/tests/integration/test_vector_status_concurrent_persist_t466.py`。

## 1. GET 数据端点清单（步骤 1）

`augmentor/api/routes` 的 GET 面（脚本枚举，共 24 条）里会读磁盘数据的有：

| 端点 | 落盘读取点 |
|---|---|
| `GET /api/data/list`（`data.py:144`） | 数据根目录枚举 |
| `GET /api/data/load/{filename}`（`data.py:187`） | `read_json_file`（缓存＋重试） |
| `GET /api/analyze/{filename}`（`data.py:586`） | 数据集读取 |
| `GET /api/visualize/{filename}`（`data.py:606`） | 数据集读取 + 写图 |
| `GET /api/config`（`config.py:141`） | `config.yaml` |
| `GET /api/dataset/vector-status`（`vector.py:120`） | `semantic.index_status` → `FAISSDB.load()`（`faiss.py`） |
| `GET /api/system/backups`（`system_ops.py:648`） | 备份 `index.json` |
| `GET /api/system/backups/verify`（`system_ops.py:824`） | 备份文件逐个读 |
| `GET /api/versions` / `{id}` / `{id}/data`（`version.py:126/223/247`） | 版本索引 / 内容对象 |
| `GET /api/system/dependency/datasets` / `graph`（`system_ops.py:525/575`） | 依赖登记表 |
| `GET /api/status`（`status.py:82`） | 管道内存态（含响应缓存统计） |

## 2. 候选与筛除（每条给可证伪的失败方式）

| # | 候选 | 可证伪的失败方式 | 处置 |
|---|---|---|---|
| 1 | **vector-status 读 × FAISSDB.persist 写**（`augmentor/vector/faiss.py` 的 `persist`/`load`） | 另一进程持续 `persist` 时反复 GET：`np.load` 撞半份 npy → `EOFError: No data left in file`；或 `json.load` 撞半份 meta → `JSONDecodeError`；或新向量配旧 meta 的撕裂快照 | **真缺陷，已修**。仓外探针：1044 次读 / **141 次异常**（全部 `JSONDecodeError`）；pytest 里自然复现为 `EOFError` |
| 2 | `/api/data/list` 枚举 × 并发原子写 | 列表里出现临时件 / 锁文件，或读到半份名字 | **筛除**：原子写临时件以 `.` 开头（`atomic_write.py` 的 `.<name>.tmp-<hex>`），`list_data_files` 只收 `*.json`；`path_lock` 的锁文件集中在系统临时目录 `augmentor-path-locks/`（`atomic_write.py:155-159`），数据目录不会多出东西 |
| 3 | `/api/data/load`、`/api/analyze`、`/api/export/batch` 读 × `os.replace` | 读到半份 JSON ⇒ 400/500 | **筛除**：这些读都经 `read_json_file` → `_read_json_with_retry`（对 permission / missing / empty 三类重试），写侧是 `atomic_write_json` 的原子替换 ⇒ 读者只会看到旧或新完整文件 |
| 4 | `GET /api/config` × `POST /api/config` | 并发时读到半份 YAML ⇒ 500 | **筛除**：`save_config` 走 `atomic_write_text`（`augmentor/config.py` 函数内 import），写是原子替换 |
| 5 | `GET /api/versions/{id}/data` × 建版/删版 | 读到半份对象 | **筛除**：t366 已把内容对象改成原子写、manifest 原子写，读侧无 sha 时回落旧数据文件 |
| 6 | `GET /api/system/backups` × 建/删备份 | 幽灵行 / 缺行 | **筛除**：t181 起读侧 `_reload_index`，索引写是原子的 |
| 7 | `GET /api/status` 的响应缓存统计 | 半份 metadata | **筛除**：`DiskCache.stats` 只读实例账；跨实例账本问题已由 A376 拍板「维持现状」 |

## 3. 复现（自然复现，不是构造）

探针（仓外）：5000 条 64 维向量、一个线程循环 `persist()`，主线程反复调
`index_status(backend="faiss", ...)`：

```
reads 1044 errors 141
ERR ('JSONDecodeError', 'Expecting value: line 1 column 1 (char 0)')
```

pytest 版本（2000 条、150 次读）在旧实现上的失败原文：

```
E               EOFError: No data left in file
```

（同一窗口的另一种表现是 `JSONDecodeError`：meta 被截断 vs npy 被截断。）

## 4. 修法（最小）

`augmentor/augmentor/vector/faiss.py`：

- `persist()`：在 `path_lock(meta_path)` 内（跨进程锁，t453）
  ① 向量写临时文件（`np.save(handle, …)`）后 `os.replace` 原子替换；
  ② meta 用 `atomic_write_json` 原子替换。两文件在同一临界区内成对更新。
- `load()`：取**同一把** `path_lock(meta_path)`，在锁内一次读完「向量 + meta」。
  ⇒ 读者只会看到旧完整快照或新完整快照，既不会半读，也不会两文件错配。

没有改检索/评分语义，也没有改 API 回执。

## 5. 可证伪守卫与注入反证

新文件 `tests/integration/test_vector_status_concurrent_persist_t466.py`：

1. `test_status_never_sees_a_half_written_index`：持续 persist 的同时读 150 次，不许抛异常、
   条数只能是 0 或 2000。旧实现上必红（§3 原文），新实现恒绿。
2. `test_injection_without_the_read_lock_sees_a_half_file`：把读侧 `path_lock` 注入成
   `nullcontext`，并让写者在「meta 已截断、新内容未落」的窗口停住 ⇒ 读者当场
   `JSONDecodeError`。它证明锁**承重**，且半份 meta 不会被静默当成旧值。

旧代码上注入臂的红：

```
AttributeError: module 'augmentor.vector.faiss' has no attribute 'atomic_write_json'
```

新代码上：两支 **2 passed**（自然并发 + 注入臂）。

## 6. 门禁

- 定向：`python -m pytest tests/unit tests/integration -k "vector or semantic or faiss or index_status" -q --no-cov`
  → **417 passed**。
- 全量：`python -m pytest --cov=augmentor --cov-fail-under=99 -q` →
  **10979 passed, 2 skipped**；**Total coverage: 99.34%**（门槛 99%）；EXIT=0。
- 语料普查：新增一支测试文件 ⇒ `test_export_census_sentinel_l177.py` **505 → 506**
  （产品面 137 未动）。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT=0。

## 7. 未做 / 边界

- 其余 GET 端点按 §2 逐条筛除，没有为「以后可能坏」加锁（无谓 IO）。
- 没改 `/api/export/batch`（t393 已修）、没改 web、没碰 `.local.keys`、没 git 操作。
