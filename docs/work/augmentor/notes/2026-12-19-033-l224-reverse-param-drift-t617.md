# l224 反向与参数漂移：路径参数名 / 契约新增无人调用 / 未声明 query（T617）

- 日期：2026-12-19
- 任务：t617
- 性质：只改判据（`augmentor/tests/unit/test_api_endpoint_consumption_l224.py`），产品代码零改动。
- 前置：t600（语料集合判据）、t607（匹配尺子收紧）。

## 1. 现状（读源码）

- 正向：`ghosts()` = 前端调用绑不到任何契约操作（t607 已收紧提取面）。
- 反向：`unconsumed_operations()` = 契约操作 − 已消费；三张名单 `UNCONSUMED` / `CLI_ENTRY` /
  `NO_ENTRY` 声明「有意未消费」，`roster_partition_problems()` 对账漏分类/双分类/名单过期。
- 路径参数：`match_operation(template, actual)` **逐段按位置**比较，契约段是 `{param}` 时接受任意
  非空实段，**不比较名字**。
- query：`undeclared_queries()` 把前端 `params:` / `?k=` 的键与契约该操作的 `in=query` 参数名相减。

## 2. 三场景判定

| 场景 | 现在会红吗 | 判定与证据 |
|---|---|---|
| a) 前端路径参数名与契约不同（`${workId}` vs `{work_id}`） | **不会** | **不应红**。HTTP 路径参数按位置匹配，名字只是文档。反证：把「名字必须相同」注入 `match_operation` ⇒ 真实树 82 条绑定掉到 **68**，模块级 `assert 68 == 82` 当场红 —— 名字严格会在真实语料上大面积误红。 |
| b) 契约新增操作但无人调用 | **会** | `unconsumed_operations()` 非空 ⇒ `test_unconsumed_matches_the_roster` 红；`len(consumed) != len(operations)` ⇒ 规模钉子也红。若确属有意，必须写进 `CLI_ENTRY` / `NO_ENTRY` / `UNCONSUMED` 名单（这就是「区分」判据）。新用例 `test_b_…` 用 monkeypatch 注入一条假操作，断言它进缺口账且分区判据点名。 |
| c) 前端带 query 键但契约没声明 | **会** | `test_every_query_key_is_declared` 读 `undeclared_queries()`。新用例 `test_c_…` monkeypatch `call_shapes()` 注入 `__drifted__` 键，断言被点名。 |

## 3. 收紧

**没有收紧**：a 是「不该红」，b/c 已经会红。本轮只补三支钉子（`TestTheReverseDirectionAndParameters`），
把「会红 / 不该红」两种结论都钉住，防止将来有人把位置匹配改成名字匹配（a 的反证会当场红）。

## 4. 注入反证（每条场景一条，还原 SHA 一致）

| 场景 | 注入 | 定向读数 |
|---|---|---|
| a | `match_operation` 加「契约是 `{param}` 且前端是 `{}` 就判不匹配」 | `AssertionError: assert 68 == 82`（模块级：真实树 82 条绑定被误伤 14 条） |
| b | `unconsumed_operations()` 直接 `return set()` | `AssertionError: assert 'GET /api/__new_unconsumed__' in set()` |
| c | `undeclared_queries()` 的 `if extra:` 改成 `if False and extra:` | `AssertionError: [] / assert False` |

还原后 `test_api_endpoint_consumption_l224.py` SHA256 基线（三次往返一致）：

```
BA18FB7CABAF7F4A426ACE092A903A3FF9CF42A2555369C485174D4800969921
```

## 5. 门禁

- `python -m pytest tests/unit/test_api_endpoint_consumption_l224.py -q --no-cov` → **42 passed**。
- 全量 `python -m pytest -q` 连跑 **2 次**：
  - run1：**10995 passed / 2 skipped**，覆盖率 **99.33%**，EXIT=0
  - run2：**10995 passed / 2 skipped**，覆盖率 **99.33%**，EXIT=0
- `node scripts/check-docs-integrity.mjs`：失效 0，EXIT=0。

## 6. 未做 / 边界

- 没有为了「让 a 也红」去改位置匹配（反证据证明那是错的）。
- 没有新增契约操作或改后端。
- 未碰 `.local.keys`，未 git add/commit/push。
