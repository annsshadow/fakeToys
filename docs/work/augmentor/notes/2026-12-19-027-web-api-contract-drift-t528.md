# 前后端接口契约漂移扫描：调用 ↔ 路由（T528）

- 日期：2026-12-19
- 范围：`augmentor/web/src/services/api.ts`（前端唯一 HTTP 层）↔ `augmentor/api/routes/*.py` + `augmentor/api/main.py`（后端路由）。
- 性质：确定性机器比对 + 人工核实；**0 条真断链 ⇒ 未改产品代码**。
- 可复用脚本：`augmentor/scripts/check_web_api_contract.py`（用法与判据见脚本 docstring 与 `augmentor/scripts/README.md`）。
- 门禁接线：`augmentor/tests/unit/test_web_api_contract_l528.py`。

## 1. 方法

1. 前端：正则提取 `api.<verb>('<路径>')`（含模板串），`${…}` 归一成 `:p`；同时记路径参数个数与查询参数名
   （`params: {…}` 对象 + 路径里的 `?k=`）。
2. 后端：`@router.<verb>("…")`（`api/routes/*.py`）与 `@app.<verb>("…")`（`api/main.py`）；去掉 `/api`
   前缀（前端 axios 的 baseURL 是 `/api`），`{…}` 归一成 `:p`，并从 handler 签名取客户端可传的查询参数名
   （排除路径参数、请求体模型、`Depends`、`pool/session/db`）。
3. 比对三类差异：前端调用无对应路由、同一路由路径参数个数不同、前端发后端不认的查询参数名。

## 2. 结果

| 类别 | 结果 | 核实 |
|---|---|---|
| 前端调用无对应路由 | **0** | 前端 82 个唯一调用 / 后端 83 个唯一路由。`GET /health` 对应 `api/main.py:199-207` 的 `@app.get("/api/health")`（脚本已把 app 级路由纳入比对，不是白名单豁免）。 |
| 路径参数个数不匹配 | **0** | 逐路由比较 `:p` 个数 |
| 查询参数名不匹配 | **0** | 前端 `params` 对象与路径查询键，全部是后端 handler 接受的参数名 |
| 后端有、前端未用（信息项） | **1**：`GET /metrics` | 由 Prometheus 抓取器消费（t357），不是前端断链 |

响应字段那一维（「前端读但后端不返回」）不重复实现：`web/src/schemas/main-schemas.conformance.test.ts`
已经从后端源码实推 `response_model` 并逐字段对账 zod schema（本轮复跑通过：105 passed）。

**结论：真断链 0 条，无需修复。**

## 3. 注入反证（还原 SHA 一致）

把脚本里 main.py 的路由正则注入坏（`patch)` → `patch)XX(`）：

```
E       AssertionError: [('GET', '/health')]
E       assert [('GET', '/health')] == []
tests/unit/test_web_api_contract_l528.py:38: AssertionError
E       AssertionError: assert 1 == 0        # --self-test 也必须红
```

即：少读一条真实路由，守卫立刻点名 `/health`，自测臂也失败。
还原后 `check_web_api_contract.py` SHA256 与改前一致：

```
3EAA619B0DFB83C7A46C18F2926CF8D46E43486EE98E7BCC496630155B92623B
```

## 4. 连带重钉（只改计数，不放松判据）

- 语料普查：`test_export_census_sentinel_l177.py` `(137, 507)` → **`(137, 508)`**
  （新增本任务的守卫文件；`scripts/*.py` 不在产品语料口径里，产品面 137 未动）。
- 前端产品/测试替身计数：`test_api_endpoint_consumption_l224.py` 的「被排除的测试替身」
  **45 → 48**（t495/t497 之后新增的三支 web 测试文件已入库，web 工作树干净，不是在途）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx tsc --noEmit` | EXIT=0 |
| `cd augmentor/web && npx vitest run` | EXIT=0 |
| `cd augmentor/web && npx eslint . --max-warnings 0` | EXIT=0 |
| `cd augmentor && python -m pytest --cov=augmentor --cov-fail-under=99 -q` | EXIT=0：**10983 passed / 2 skipped**；覆盖率 **99.34%**（门槛 99%） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

## 6. 未做 / 边界

- 没有改产品代码（无断链可修）。
- 没有把脚本接进 GitHub Actions：门禁走 pytest 守卫（`test_web_api_contract_l528.py`），
  与仓库「测试即门禁」的惯例一致，不新增 workflow 面。
- 未碰 `.local.keys`，未 git add/commit/push。
