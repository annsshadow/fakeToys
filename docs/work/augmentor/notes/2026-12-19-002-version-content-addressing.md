# 版本内容寻址去重 + 版本 manifest（sha256 / parent / 来源）

- 日期：2026-12-18
- 来源：`docs/work/cross/research/2026-12-18-augmentor-online-benchmark.md` 候选 4（M）。
- 改动面：`augmentor/augmentor/versioning.py`（`VersionManager`）+ 新守卫
  `augmentor/tests/unit/test_version_content_addressing_t366.py`。

## 1. 改前 / 改后

改前：`VersionManager.create_version` 在每个版本目录里写一份**全量** `data.json`；
`VersionInfo` 只有 `label/description/created_at/item_count/metadata`。同一份数据建两版就占两份盘，
且版本之间没有血缘字段（`A409` 记过「N 次增强 = N 份全量副本」，靠 `max_versions` 封顶）。

改后：

- 数据落**内容寻址对象库**：`<storage_dir>/objects/<sha256>.json`，同内容多版共享一份文件。
  sha256 是对紧凑序列化（`ensure_ascii=False`、`separators=(',', ':')`，与旧 `data.json` 同口径）算的。
- `VersionInfo` 新增两格（带默认值，旧 manifest 可反序列化）：
  - `data_sha256`：数据身份；`None` 表示 T366 之前的存量版本。
  - `parent_version`：建版时的 current（血缘父指针；第一版为 `None`）。
  - 来源信息（prompt / 模型等）仍住在既有的 `metadata` 字段里，原样进 manifest。
- `metadata.json`（manifest）收成原子写：它现在是指向数据的**唯一指针**，半份 manifest 会让版本整个读不出来。
- `load_version`：有 `data_sha256` 读对象库，没有则回落版本目录的 `data.json`（存量兼容）。
- `delete_version` / `prune_versions` 之后回收**没有 manifest 引用**的对象
  （`_prune_unreferenced_objects`，在 `path_lock(self.storage_dir)` 内）：
  否则对象库只增不减，`max_versions` 就封不住磁盘占用（A409 回归）。

目录形状：

```
<storage_dir>/
  current -> v_...            # 符号链接或 current.txt
  history.jsonl
  objects/<sha256>.json       # 内容寻址，可被多版共享
  v_<timestamp>/metadata.json # manifest：version_id/label/.../data_sha256/parent_version
  # 存量版本：v_<旧>/data.json（没有 data_sha256 时读它）
```

## 2. RED → GREEN 原文

新增用例先写，旧实现上 6 failed / 1 passed。第一条失败的原文：

```
>       assert first.data_sha256 == second.data_sha256
E       AttributeError: 'VersionInfo' object has no attribute 'data_sha256'
tests\unit\test_version_content_addressing_t366.py:34: AttributeError
```

其余同族红读数：对象库 `assert 0 == 2`（`len(_object_files(manager)) == 2`）、
manifest 键缺失、存量版本 `data_sha256 is None` 失败等。

修复后：

```
cd augmentor && python -m pytest tests/unit/test_version_content_addressing_t366.py tests/unit/test_versioning.py -q --no-cov
66 passed
```

验收点逐条对应（都在新守卫里）：

| 验收 | 用例 |
|---|---|
| 同内容两版 ⇒ 磁盘只多一份数据文件 | `test_same_content_shares_one_object_and_parent_is_recorded`（objects 恰 1 份） |
| 两版 manifest sha256 相同、parent 正确 | 同上 + `test_manifest_persists_sha_parent_and_source_metadata` |
| 不同内容各自一份对象 | `test_different_content_gets_its_own_object` |
| 旧版仍可读回 | `test_legacy_version_directory_without_manifest_still_loads`（手写旧目录：只有 data.json + 旧 metadata） |
| 并发建版 20 次不丢 | `test_concurrent_creates_keep_every_version`（20 线程 barrier 同时建，`max_versions=100`，逐版 `load_version` 对回） |
| 封顶/删除回收对象 | `test_prune_reclaims_unreferenced_objects` / `test_delete_reclaims_the_object_too` |

## 3. 边界与已知限制

- `path_lock` 是**进程内**锁（A355）：跨进程同时建版仍靠 `mkdir(exist_ok=False)` 的 id 申领与原子写保证不坏文件，
  但「列引用 → 删对象」这一段只在同进程内互斥。多 worker 下的对象回收属于既有边界，本轮不扩大。
- 进程在「写完对象、未写 manifest」之间崩溃会留下一个孤儿对象；它会在下一次 `prune_versions` /
  `delete_version` 时被回收（不是立即，但不会永久增长，封顶路径每次都会走）。
- 后台若手工删版本目录而不走 API，对象同样要等下一次封顶/删除才回收。
- 不改任何上限（`max_versions` 语义不变），不改 `version_control.py` 那一套独立版本管理。

## 4. 门禁与棘轮（共享工作树说明）

- 版本面定向：`tests/unit/test_version_content_addressing_t366.py` + `test_versioning.py` → 66 passed；
  版本邻面（含 l99 原子写、current 链接、历史封顶、落点、旋钮校验）→ 367 passed。
- 语料普查：新增一支测试文件 ⇒ `test_export_census_sentinel_l177.py` 的 `(137, 496)` → `(137, 497)`
  （产品面 137 未动，只加我自己那支测试；上一行 496 是并行子项 t362/metrics 的现量，保留未动）。
- `versioning.py` 插行使 4 处活引用平移，已按现量重钉（内容逐行核对）：
  `versioning.py:234 → 244`（create_version 的 `path_lock`）、`versioning.py:310 → 327`（prune_versions 的 `Returns:`）、
  `versioning.py:304-305 → 321-322`（prune_versions 的 docstring，两处文档）；同时同步了
  `test_line_ref_content_audit_l342.py` 的内容名册。
- **未重钉、留给在途成员**：`api/main.py:197/216/240` 一组失效引用（来自并行提交
  `174f53b48` 对 api/main.py 的改动），以及因此带动的 `anchor_claims` 下界、`ambiguous`、
  `scratch` 计数。这些不是本轮改动面，按任务要求只报告、不私自改常数。
