# POST /api/config 多节半应用缺陷：复验结论（T628）

- 日期：2026-12-19
- 任务：t628（t546 遗留的复验与闭环）
- 性质：**只读复验**。缺陷已被 t546 那轮的修复闭环，本轮不改代码，只给证据。

## 1. 取证：当前实现

`augmentor/api/routes/config.py::update_config`：

- `:261` 在 `path_lock(config_file_path())` 内先取 `snapshot = copy.deepcopy(p.config)`；
- `:262` `committed = False`，随后用 `try/finally` 罩住既有的「判决 → 改内存 → 落盘」；
- `:325` `save_config(p.config, …)`；
- `:336` `committed = True`（只在落盘成功后）；
- `:338-339` `finally` 里 `if not committed: _restore_config(p.config, snapshot)`；
- `:216-223` `_restore_config` 按字段把快照写回（对象身份不变）。

即：任何异常（后一节校验失败 400、落盘失败 500）都会在**锁内**把 live config 还原。

## 2. 证据：行为实测（同一多节请求）

守卫 `augmentor/tests/integration/test_config_write_lock_l289.py`：

| 用例 | 场景 | 断言 |
|---|---|---|
| `test_invalid_later_section_does_not_leave_earlier_ones_applied`（`:524`） | 提交 `quality.threshold=0.333`（合法）+ `dedup.threshold=5.0`（非法） | 回 400；`quality.threshold` 仍是 0.6；`dedup.threshold` 仍是 0.9 |
| `test_save_failure_rolls_back_the_in_memory_change`（`:542`） | `save_config` 注入抛 `OSError` | 回 500；`quality.threshold` 仍是 0.6 |

实测：整份文件 **12 passed**（含既有 10 支编排/结构用例）。

## 3. 注入反证（来自原修复轮，还原 SHA 一致）

把 `_restore_config` 注入成立刻 `return` ⇒ 上面两支精确变红：

```
AssertionError: 后一段被判非法，前一段却已经改在内存里（半应用）
assert 0.333 == 0.6
```

还原后 `api/routes/config.py` SHA256 前后一致：

```
64A69386553E9E3A43AA2B56E19430AF6D76FE5BF036C89A09622308830E7370
```

（该修复已入仓：`git status` 对 `api/routes/config.py` 与 `test_config_write_lock_l289.py` 均无改动。）

## 4. 结论

**已修复，证据 = 上面两支用例 + 整份 12 passed。** 本轮不需要再改代码；也没有不确证项。

## 5. 门禁

- 全量 `cd augmentor && python -m pytest -q`：
  **10994 passed / 2 skipped / 1 failed**，覆盖率 **99.33%**（门槛 99%）。
  唯一失败是 `test_api_endpoint_consumption_l224::test_corpus_excludes_test_files`
  的**产品语料 ratchet**：现钉 27 只，实得 28 只（并行 web 工作新增了前端源码；
  工作树里还有在途的 `T627.largeListWindow.test.tsx` 与 `DataManagement.tsx` 改动）。
  这只 ratchet 的设计就是「新增产品文件必须有人看一眼再改数」，**不是本任务的回归**，
  按纪律不替他人在途工作重钉。
- `node scripts/check-docs-integrity.mjs`：失效 0，EXIT=0。

## 6. 边界

- 未改任何产品代码或测试；未碰 `.local.keys`；未 git add/commit/push。
