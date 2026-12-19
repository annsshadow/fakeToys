# 后端质量巡检：配置写面的失败批次回滚（T546）

- 日期：2026-12-19
- 任务：t546（全量 pytest + 覆盖率 + 修一个真实缺陷）
- 性质：先跑基线，再只读审计一个子系统；找到真缺陷后 RED→GREEN。
- 改动面：`augmentor/api/routes/config.py`、`augmentor/tests/integration/test_config_write_lock_l289.py`、
  `augmentor/tests/integration/test_converter_output_atomic_t479.py`（测试稳定性）。

## 1. 基线（第一步）

`cd augmentor && python -m pytest -q`：

```
1 failed, 10982 passed, 2 skipped, 6 warnings
Total coverage: 99.34%
FAILED tests/integration/test_converter_output_atomic_t479.py::test_reader_never_sees_half_written_conversion_output
```

失败原因不是半读，而是**写方在满载下被饿死**：读线程紧循环占着目标文件，Windows 上 `os.replace` 的有界重试
（5 次 × 20ms）耗尽 → `PermissionError`。真实读者是 HTTP 轮询，不是紧循环；给读者加 1ms 缝隙后连跑
**10/10 通过**。判据（不许半读）一字未改。

## 2. 审计的子系统：配置写面（`POST /api/config`）

选它的理由：t427/t445 收的是「读-改-写」落盘竞态，t289 收的是锁；但**失败批次的内存状态**没被覆盖过。
`api/routes/config.py` 的 `update_config` 在 `p.config` 上边校验边改：

- 多节请求里后一节非法（400）时，前面已处理的节**已经改在内存里**；
- `save_config` 抛错（500）时，内存已改、盘未写。

两者都让运行中的进程与磁盘不一致，直到重启。

### RED 原文（新用例在旧实现上）

```
>       assert deps.get_pipeline().config.quality.threshold == before_q, (
E       AssertionError: 后一段被判非法，前一段却已经改在内存里（半应用）
E       assert 0.333 == 0.6
```

（落盘失败那一支同样红：500 之后 `quality.threshold` 已经是 0.333。）

### 修法（最小）

- `with path_lock(config_file_path()):` 里先 `snapshot = copy.deepcopy(p.config)`，再用 `try/finally` 罩住既有
  「判决 + 改 + 落盘」：只有 `committed = True`（落盘成功）才不回滚；任何异常都在**锁内**调
  `_restore_config(p.config, snapshot)` 按字段写回（`p.config` 对象身份不变，既有读者仍读同一只）。
- 成功路径与既有语义一字未改（既有编排/结构用例全绿）。

### GREEN

`python -m pytest tests/integration/test_config_write_lock_l289.py tests/integration/test_api_config_consumption_l214.py tests/integration/test_api_config_extended.py -q --no-cov`
→ **40 passed**。

### 注入反证（还原 SHA 一致）

把 `_restore_config` 注入成立刻 `return` ⇒ 同一支精确变红（`assert 0.333 == 0.6`）。
还原后 `api/routes/config.py` SHA256 前后一致：

```
64A69386553E9E3A43AA2B56E19430AF6D76FE5BF036C89A09622308830E7370
```

## 3. 审计过、判定不是缺陷的点

| 点 | 判据 |
|---|---|
| `verify_api_key`（`api/deps.py:45-62`） | 用 `secrets.compare_digest` 比较 UTF-8 字节，不是 `==` |
| 上传尺寸闸 `int(Content-Length)`（`middleware/upload_gate.py:60-108`） | `TypeError/ValueError` 都折成「看不见就放行」，由路由侧再判 |
| 上传 JSON 解码（`api/routes/data.py:560-570`） | `UnicodeDecodeError` 显式折成 400，不是 500 |
| 路由非法参数 / 坏 JSON | 此前实探：统一 422 + 中文一句（`main.py` 的 `RequestValidationError` 处理器） |

## 4. 连带重钉（只改计数/行号，不放松判据）

- `api/routes/config.py` 顶部 +2 行 import 与新增 helper 把活引用顶移：
  `web/src/schemas/full-schemas.ts` 的 `config.py:28/57/86` → `30/59/88`；
  `OPTIMIZATION_LOOP_2.md` 的 `109/245/116` → `111/264/118`；
  `tests/unit/test_name_path_containment_l259.py` 的 `109` → `111`。
- `tests/unit/test_api_endpoint_consumption_l224.py`：被排除的 web 测试替身 48 → **50**（此后又有两支已入库）。
- 删掉了我自己误重复追加的一份测试块（同名函数两份，`test_test_hygiene` 当场点名）。

## 5. 门禁

```
cd augmentor && python -m pytest -q
10984 passed, 2 skipped, 1 failed
Total coverage: 99.34%   （门槛 99%）
FAILED tests/unit/test_api_endpoint_consumption_l224.py::TestRulerSeesTheRealSurface::test_corpus_excludes_test_files
```

那一支失败**不是本任务的回归**：它数「被排除的 web 测试替身」，而并行成员此刻正在
`augmentor/web` 新增测试文件（工作树里有两支未跟踪的 `Export*.flow.test.tsx`，计数
48 → 50 → 52 连续跑动）。按「不重钉他人在途常数」的纪律只报告、不追着改。

其余门禁：

- 定向配置面：`test_config_write_lock_l289.py` + `test_api_config_consumption_l214.py`
  + `test_api_config_extended.py` → **40 passed**。
- `node scripts/check-docs-integrity.mjs` → EXIT=0（失效 0）。

## 6. 未做 / 边界

- 只改了配置写面这一处产品代码；没有扩大成「所有端点都包快照」。
- 没有改路由状态码语义、没有改 `save_config` 本身。
- 未碰 `.local.keys`，未 git add/commit/push。

## 7. t566 收尾（2026-12-20）

- 并行 web 工作落定后，l224 的「被排除的 web 测试替身」按**当前真实值**重钉：
  50 → 52 → **53**（t559 的 Export 两支 + t569 的 labelAssociation 一支）。
  **只改计数，判据一字未动。**
- 连带重钉复核一致：`test_name_path_containment` 的 `api/routes/config.py:111`、
  `full-schemas.ts` 的 `config.py:30/59/88`、`OPTIMIZATION_LOOP_2.md` 的 `111/264/118`
  都与实际落点一致（六份守卫合计 **151 passed**）。
- 全量：`cd augmentor && python -m pytest -q` → **10985 passed / 2 skipped**；
  覆盖率 **99.34%**（门槛 99%）；**EXIT=0**。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT=0。
