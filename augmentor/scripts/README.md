# augmentor/scripts

仓内维护脚本（不是产品运行时代码）。每个脚本都应有独立的 docstring 说明判据与用法。

| 脚本 | 用途 | 门禁接线 |
|---|---|---|
| `check_web_api_contract.py` | web 服务层 `api.<verb>(路径)` 与 FastAPI 路由（`api/routes/*.py` + `api/main.py`）的机器比对：缺失路由 / 路径参数个数 / 查询参数名。`--self-test` 注入一条假调用验证有牙。 | `tests/unit/test_web_api_contract_l528.py` |
| `inject_defect_check.py` | 变异/注入自检工具 | 见脚本自身说明 |
| `triage_tests.py` | 测试卫生分诊（恒真断言/空壳测试等） | 见脚本自身说明 |

跑法（在 `augmentor/` 下）：

```
python scripts/check_web_api_contract.py
python scripts/check_web_api_contract.py --self-test
python -m pytest tests/unit/test_web_api_contract_l528.py -q
```

响应字段那一维不在本脚本里重复：`web/src/schemas/main-schemas.conformance.test.ts`
已经从后端源码实推 `response_model` 并逐字段对账 zod schema。
