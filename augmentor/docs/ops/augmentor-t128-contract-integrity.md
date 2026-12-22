# t128 augmentor 前后端契约完整性修复（可空字段 / 状态字面量 / 429 等待提示 / 上传上限预检）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t128（timeline tree-3cdad65818f4113b） |
| attempt | 4163c6bc-434c-4028-b8cb-971ea4c8a57c |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `28b7aec396be1e7a34b8120c1b7de4868243f992`（写本文件时 `git rev-parse HEAD`） |
| 判定 | 六条全部修复并带守卫；全量 pytest **11086 passed / 2 skipped / EXIT 0**（覆盖率 99.59%）；全量 web vitest **65 文件 / 630 支**；tsc / eslint EXIT 0 |

## §2 依据与范围

问题依据（captain 任务卡，源自本轮 archive 研查结论）：

1. `VersionInfo.label` 后端是 `Optional[str]`（api/routes/version.py:75-76），手写 TS 却声明 `string`。
2. `AugmentProgressDetail.avg_quality_score` 只在有分数时出现（api/routes/augment.py:220-221），TS 却为必填。
3. `/api/status` 的 `status` 实有 `degraded`（api/routes/status.py 在 503 兜底时写 `"degraded"`），TS 只写 `'ok'`。
4. 限流 429 带 `Retry-After` 头，前端提示不显示等待时间。
5. `web.max_upload_bytes`（api/middleware/upload_gate.py 的体积上限取自 augmentor/config.py 的 web 节）前端不可见，上传到 413 才知道超限。
6. upload_gate 必须挂在 CORS 之内（否则 413 丢 CORS 头）。

另：`main-schemas.conformance.test.ts` 只比字段名，不比可空性与字面量联合，故上面第 1–3 条漂移一直没红。

写域：`augmentor/**` + `docs/projects/augmentor/02-架构.md`（页面计数 11 → 12，与实现同步；该目录是 augmentor 自己的文档树）。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

**后端**

- `api/routes/config.py`：`ConfigResponse` 增加只读 `web: Dict[str, Any]`，GET /api/config 回显 `{"max_upload_bytes": ...}`（只回显上传上限，不回显 `data_roots` 等敏感路径）；`api/routes/status.py`：`StatusResponse.status` 收紧为 `Literal["ok", "degraded"]` 并写明 `degraded` 的语义（某项依赖不可用时）。
- `tests/integration/test_api_openapi_contract.py`：GET /api/config 的键集加入 `web`；版本详情键集加入 `parent_version`（t108 的字段，行号因本轮插行重钉到 :565）。

**前端**

- `web/src/types/api.ts`：`VersionInfo.label: string | null`、`AugmentProgressDetail.avg_quality_score?: number`、`StatusResponse.status: 'ok' | 'degraded'`、`AppConfig.web: { max_upload_bytes: number }`。
- `web/src/schemas/full-schemas.ts`：status 枚举、config 响应的 `web` 对象；行号映射按插行重钉（ConfigUpdateResponse :92、ModelsResponse :63、HealthResponse :67、ClearResponseCacheResponse :77）。
- `web/src/pages/System.tsx`：`degraded` 显示「降级」而不是「未知」。
- `web/src/pages/Augmentation.tsx`：质量分用 `avg_quality_score ?? 0`。
- `web/src/services/api.ts`：`apiErrorDetail` 在 429 且 `Retry-After` 为正数时追加「（约 N 秒后可重试）」；不编造、非 429 不看该头。
- `web/src/pages/DataManagement.tsx`：挂载时从 `getConfig()` 取 `web.max_upload_bytes`；`handleUpload` 先判 `file.size`，超限就地提示并 `return false`（提示走与上传失败同一只 `bulkErrorDetail` 判决包装器，不先发整包再收 413；未取到上限时交给后端权威判据）。

**守卫与测试**

- `web/src/schemas/main-schemas.conformance.test.ts`：新增两维判据（无默认可空字段 zod 必须接受 `null`；`Literal` 注解 zod 必须同值域枚举），并新增「手写 TS 类型 ↔ zod schema 同形」解析器与 3 条用例（label 可空、avg_quality_score 可缺席、status 字面量联合；含反向自证）。字段名册 441 → 442。
- `web/src/services/api.test.ts`：429 三条（带合法头 / 无头或非数字 / 非 429）。
- `web/src/pages/System.test.tsx`：运行状态三种字面量（ok / degraded / 缺席）各渲各的字。
- `web/src/pages/DataManagement.uploadPrecheck.test.tsx`（新）：超限就地拦下且不调上传；未超限照常交服务层。
- `web/src/pages/{Settings,Settings.readonly,Dashboard}.test.tsx`：AppConfig 夹具补 `web` 键。
- 行号引用随插行同步：`OPTIMIZATION_LOOP.md`（config.py:289 → :298、status.py:60-67 → :64-71）、`tests/unit/test_name_path_containment_l259.py:15`（config.py:111 → :115）、`docs/ops/augmentor-t108-contract-medium-fixes.md` 三处、`tests/unit/test_line_ref_content_audit_l342.py` 漂移格表、`tests/unit/test_ts_contract_types_l237.py`（配置面多一节 `web` 的期望集）。
- `augmentor/README.md` 与 `docs/projects/augmentor/02-架构.md`：功能页 11 → 12（守卫按 `web/src/pages/*.tsx` 现量推出 12，此前 NotFound 等页没算进数）。

## §4 验证

| 检查 | 命令 | 读数 |
|---|---|---|
| TS 类型 | `npx tsc --noEmit` | EXIT 0 |
| lint | `npx eslint . --max-warnings 0` | EXIT 0 |
| web 全量 | `npx vitest run` | 65 文件 / 630 支全绿 |
| zod 同形守卫 | `vitest run src/schemas/main-schemas.conformance.test.ts` | 109 passed（新判据先 RED：label 可空 / avg_quality_score 可缺席 / status 字面量三条当场红） |
| 上传预检 | `vitest run src/pages/DataManagement.uploadPrecheck.test.tsx` | 2 passed |
| 引用族守卫 | `pytest tests/unit/test_comment_refs_a184.py test_doc_line_refs_l79.py test_line_ref_content_audit_l342.py test_ts_contract_types_l237.py test_api_doc_endpoint_coverage_l210.py test_api_doc_field_hints_l223.py test_lineage_wiring_l232.py test_api_endpoint_consumption_l224.py test_error_routing_roster_l315.py test_client_fault_tier_l316.py` | 244 passed |
| 上传门禁 / 契约硬化 | `pytest tests/unit/test_upload_gate_l90.py tests/unit/test_contract_hardening_l333.py` | 68 passed |
| 上传判决 / 文档数 | `pytest tests/unit/test_upload_declared_format_l92.py tests/unit/test_doc_contract_numbers_l200.py` | 34 passed |
| Python 全量 | `python -m pytest -q` | **11086 passed / 2 skipped / EXIT 0**，覆盖率 TOTAL 99.59%（门禁 99%），806.01s |

## §5 结果与遗留风险

结果：六条全部落地。① 可空字段在 TS 与 zod 两侧如实声明；② 可选字段同理；③ status 值域三处一致（后端 Literal、TS 联合、zod 枚举）；④ 429 提示带等待秒数；⑤ 上传前预检（上限来自真实配置响应）；⑥ upload_gate 在 CORS 之内的既有守卫（`test_real_app_nests_the_gate_inside_cors` 等）本轮复跑为绿，未改代码。

遗留风险：

1. `test_comment_refs_a184.py` 的 ambiguous（463 → 465）与 scratch 对（1458 → 1462）两格按现量重钉：逐文件对照 HEAD 未能把 +2/+4 归因到本轮某条新增引用（脚本显示本轮改动只增 live），按该文件「涨也记账」的口径留痕；下一次碰这两格时应在干净克隆里逐条对照再归因。
2. 浏览器验收：本批是类型 / 契约面改动，界面上唯一可见变化是只读回显卡多一节 `web` 与上传预检提示，二者已有组件测试覆盖渲染路径；未另开真实浏览器流程，理由与风险记在此处。
3. `AppConfig.web` 在只读回显卡上会以普通键值对渲染 `max_upload_bytes`（字节数），没有做人类可读单位换算——这是既有的通用渲染，不是本轮引入的假交互。
