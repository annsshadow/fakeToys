# augmentor 缓存与数据路由只读审计（第二轮）

- 日期：2026-12-16
- 范围：`augmentor/cache.py`、`augmentor/api/routes/data.py`（关联实现 `augmentor/api/deps.py`、`augmentor/models/base.py` 只读核对）
- 方式：只读通读 + 仓外临时目录探针（`TestClient`，未改任何仓库文件、未 git 操作）
- 结论：**2 条缺陷**（1 中、1 低）；`cache.py` 未发现新缺陷（探针复现的三项都落在已拍板条目上）

## 基线（全量 pytest）

```
cd augmentor && python -m pytest -q
```

实测：**3 failed / 10801 passed / 2 skipped / 6 warnings，506.64 s**，覆盖率 **99.36%**（TOTAL 16261 stmts / 80 miss / 4518 branch / 54 partial）。

3 支红全部是 `tests/unit/test_ledger_hash_reachability_l270.py::TestTheRulerHasTeeth` 的三格（`test_dropping_an_ancestor_moves_its_cited_sites_into_the_dangling_tier`、`test_an_unrostered_cross_branch_citation_still_goes_red`、`test_the_roster_is_not_a_blanket_tolerance`）。随后单跑该文件：**25 passed / 36.13 s** ⇒ 是并行改账本（`OPTIMIZATION_LOOP_2.md` 正被另一子代理编辑）造成的瞬时红，不是产品缺陷。

> 注意：基线命令带了 `| tail -40`，管道把 pytest 的失败退出码换成了 tail 的 0，不能拿退出码当门禁读数。

## 缺陷 1（中）：上传与单条读改写并发时，上传内容被整份吞掉

**位置**
- `augmentor/api/routes/data.py:555`：上传落盘 `await write_json_file(save_path, items)`——**裸写，不参与按路径的锁**。
- `augmentor/api/deps.py:983-989`：`mutate_json_file` 在 `path_lock(file_path)` 内完成 `read_items → transform → atomic_write_json`；`update`（`data.py:254`）与 `delete`（`data.py:283`）都走它。

**触发条件**：同一个数据文件上，一条 `PUT /api/data/update`（或 `DELETE`）与一次 `POST /api/data/upload` 并发；上传在更新「读回旧内容之后、整份写回之前」完成。

**最小复现**（仓外临时目录，100000 条数据集，无任何替身/钩子）：

```python
big = [{"instruction": f"instruction-{k}", "output": f"output-{k}"} for k in range(100000)]
Path("data/big.json").write_text(json.dumps(big))
t = threading.Thread(target=lambda: TestClient(app).put(
    "/api/data/update/big.json?index=0", json={"instruction": "UPDATED", "output": "u"}))
t.start(); time.sleep(0.05)
TestClient(app).post("/api/data/upload",
    files={"file": ("big.json", json.dumps([{"instruction": "UPLOADED", "output": "x"}]).encode(),
                    "application/json")})
t.join()
```

**实测结果**：连跑 5 次，**5/5 丢失**。每次两个请求都返回 **200**（`{"success": true}` / `{"success": true, "path": ...}`），盘上终态是「旧内容 + 更新那一格」（`len=100000`、首条 `UPDATED`、无 `UPLOADED`），上传的整份数据集凭空消失。

另用确定性钩子（`deps.read_items` 读出后阻塞到上传完成）复现同一终态，证明窗口就是「读回之后、写回之前」，与文件大小无关。

**为什么是缺陷而不是「后写者赢」**：上传在更新写盘**之前**就已经返回成功；更新用的是旧快照，把上传结果覆盖掉。与 L273 收口的「两次原子不等于一次原子」是同一族（`deps.py:964-968` 的 docstring 自己写了这条判据），只是上传这一支没被串进锁。A355 记的是「多进程锁跨不出去」，本条是**单进程内**就成立。

**建议动作**：让上传的写段也走 `path_lock(save_path)`（在写线程内罩住 `atomic_write_json`，不要在 `await` 上持线程锁），或复用 `mutate_json_file` 的写段；同轮补一支「上传 vs 更新」的并发守卫（照 `tests/integration/test_rmw_serialization_l273.py` 的结构）。

## 缺陷 2（低）：目录当数据文件 ⇒ 谎报「数据集正被写入」（503），analyze 面 500

**位置**：`augmentor/api/routes/data.py:189`（load）、`:244`（update）、`:273`（delete）、`:574`（analyze）、`:602`（visualize）都只判 `exists()`，不判是不是文件；`augmentor/api/deps.py:1025-1055` 把读侧的 `PermissionError` 一律当成写侧替换窗口。

**触发条件**：数据根目录下有一个与请求名同名的**目录**（如 `data/subdir/`）。

**最小复现**：临时 cwd 下建 `data/subdir/`，`TestClient(app)` 直接请求。

**实测结果（Windows）**
- `GET /api/data/load/subdir` → **503** `{"detail":"数据集正被写入，请稍后重试"}`（实际没有人在写）
- `PUT /api/data/update/subdir?index=0` → **503**（同上）
- `DELETE /api/data/delete/subdir?index=0` → **503**（同上）
- `GET /api/analyze/subdir` → **500** `{"detail":"服务器内部错误，详情见服务端日志"}`（pipeline 直接 `open()`，`PermissionError` 未被分类）

**根因**：Windows 上 `open(目录)` 抛 `PermissionError [Errno 13]`，正好落进 `_read_json_with_retry` 为 `os.replace` 窗口加的启发式重试（3 次 × 10 ms），耗尽后统一回 503；analyze/visualize 绕开读侧封装，`raise_boundary_error` 把它归为 500。POSIX 上是 `IsADirectoryError`，按代码推断会是 500（未在 POSIX 实测）。

**建议动作**：`data.py` 这五处把 `exists()` 换成 `is_file()`（或先判目录回 400「不是数据文件」）；读侧的 `PermissionError` 重试可加一条「目标是目录就不重试」。

## cache.py：未发现新缺陷

通读全篇（596 行）并用仓外探针实测了三面，**全部落在已拍板条目上，不重复上报**：

| 探针实测 | 对应已拍板条目 |
| --- | --- |
| 两实例同目录：A `set(k1, ttl=0.05)`、B `set(k2)` ⇒ 盘上元数据只剩 `k2`；新实例 C 在 TTL 过后仍返回 k1，`stats.entries=1` 而目录里两份文件 | **A376**（L331，维持现状：跨实例锁/增量索引/构造器身份都动对外语义或存量数据） |
| `set` 失败（值不可 JSON 序列化）先 truncate 旧文件 ⇒ 旧值被毁 | B230 的既有豁免：值文件写边故意不原子，读侧把坏 JSON 当未命中重算 |
| `delete("never-existed")` 返回 `True`（docstring 说「是否成功删除」） | 同一格 A376 |

`MemoryCache` 七入口都在实例 `RLock` 下（A373 已收口）；`CachedProcessor._make_key` 的 `_stable_value` 归一化与 `models/base.py:294-302` 的缓存键（覆盖 provider/model/温度/top_p/max_output_tokens/prompt）都核对过，没有跨模型串键。

## 已排查但不成立的候选

- **`_DATA_READ_CACHE` 键 `(path, mtime_ns, size)` 的串页**：需要「同 mtime_ns 且同 size 但内容不同」，常规文件系统上无法实证，只能停留在理论面，不报。
- **`resolve_within_roots` 的路径穿越**：`..`、绝对路径、空名都有 400/403 分支（`deps.py:408-453`），未找到绕过。
- **搜索支的 `indices` 与整份文件下标错位**：`validation.py:1154` 的 `require_item_text` 只校验、原样返回入参，enumerate 的下标就是整份文件的下标，不是缺陷。
- **`load_data` 分页越界/`page_size` 非法**：`page_size` 走 `require_count(1..1000)`（`data.py:184`），其余切片不崩。
- **上传解析**：json/jsonl/csv/tsv/xlsx 各支的 400 归类核对过，坏 UTF-8、坏 JSON、坏表格都是 400。

## 边界

- 只写本文件；未改任何仓库文件，未 `git add/commit/push`。
- 探针都在仓外临时目录（`tempfile.mkdtemp()`）里跑，`TestClient` 起的是仓内应用本体。
- 并发读数只在**单进程**内取证；多 worker/多实例那一档仍归 A355。
