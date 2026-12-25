# t1 augmentor 依赖诊断页排障修复与前端文案精简

> 五段式台账（t28 模板 / t35 字段完备性 / t37 G0-G7 gate）。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t1 augmentor 依赖诊断页排障修复与前端文案精简（timeline tree-3cdad65818f4113b / tasks=aug-priority） |
| attempt | d19351c2-024d-4c6f-94e0-f36a276a9647 |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-22（Asia/Shanghai） |
| 真父提交 | b549f4783367cd5bcebe130d10858b190e71800f（`git rev-parse HEAD`，提交前复核） |
| 判定 | G0-G6 PASS（G6 真浏览器 6 态 + 闭环 + 11 路由抽检）；G7 按本文件所在提交落地 |

## §2 依据与范围

问题依据（先复现后修）：
1. 依赖诊断与综合状态同门：`/api/status` 失败时依赖诊断连带不可见（System 页源码注释记载的旧行为），而 `/api/system/dependencies` 本身不碰管道。
2. 首载失败与刷新失败共用一句「显示的是上次读数」：首载时根本没有上次读数，文案说谎。
3. 数据集依赖边只有建边没有删边：DELETE 端点缺失，前端删除按钮无后端。
4. `web/src/services/api.ts` 引用 `DependencyEdgeDeleteResponse` 却漏了类型 import。
5. 文档里一条死行号引用：l224 测试的行号在改测试后由 603 漂到 605。
6. `scripts/inject_defect_check.py` 五处注入锚点已陈旧（A/H/I/K/M），注入不再命中。

契约事实（本地实测，非文档自报）：依赖诊断 / 数据集 / 依赖图 / 综合状态的响应形状由 `web/src/schemas/full-schemas.ts` 与 `tests/integration/test_api_openapi_contract.py` 锁定；写操作（登记/注销/建边/删边）需 `X-API-Key`（未配置时只放行回环地址），错误体统一一句中文。

写域：`augmentor/**`（web/api/tests/scripts/docs/ops）+ `docs/projects/augmentor/**` + 根 README.md。未触碰 `oa4rust/`、`laiyipao/`。
写域过滤命令（实测 0 行）：`git -c core.quotepath=false diff --name-only | grep -Ev '^(augmentor/|docs/projects/augmentor/|README\.md$)'`
禁区：t30 的 14 个 MUST-HOLD 文件与 7 组成对 rewrite 的 literal `**` 均未改（G4-14 13/14 SAME，唯一 DIFF 为授权的 System.test.tsx 断言补充）。

## §2.5 改動（t267 补录）

原台账无独立改动节，改动清单见 §4 结果首段：依赖诊断独立取数（不碰管道端点优先；首载失败退回综合状态；刷新失败保留上次读数，首载/刷新文案分开）、DELETE /api/system/dependency/edges 后端端点（幂等 deleted=false；注册表不存在 404；回环写门）+ 前端边表删除按钮与 Popconfirm 闭环、api.ts 类型 import 修复、l224 行号引用 603→605 文档同步、inject_defect_check.py 五锚点刷新、前端 12 页/组件文案精简、新增删边闭环与首载失败文案测试。

## §3 验证

G4（定向+全量，EXIT 均为 0，证据 `.workbuddy/augmentor-evidence/t1/`）：

| # | 项 | 结果 |
|---|---|---|
| 01 | 定向 vitest 9 文件 | 155 passed（t187 重钉：来源提交 `44a3a2f3`，t2 独立验收实测，2026-12-23；原记 154） |
| 02 | typecheck | EXIT 0（修 api.ts 类型 import 前为红） |
| 03 | lint | EXIT 0 |
| 04 | 全量 web vitest | 606 passed（t187 重钉：来源提交 `44a3a2f3`，t2 独立验收实测，2026-12-23；原记 605） |
| 05 | build:check | EXIT 0，11 页 chunk 齐全 |
| 06 | 定向 pytest | 451 passed |
| 07 | 全量 pytest | 11076 passed / 2 skipped（既有条件跳过：l82 配置门测试的导出开关用例、l87 上传上限测试的无真实数据集护栏用例）/ branch 覆盖 99.59%（≥99%） |
| 08 | 前后端契约 | 83 unique 前端 / 84 后端路由；missing 0；UNUSED 仅 GET /metrics |
| 09 | inject_defect_check self-test | OK |
| 10 | 缺陷注入 | 13/13 全部变红 |
| 11 | `git diff --check` | EXIT 0 |
| 12 | 暂存区 | 空（0 文件） |
| 13 | 旧数扫描 | 仅 3 条白名单（l224 测试 1 处、l237 测试 2 处） |
| 14 | 14 文件 SHA-256 | 13/14 SAME；System.test.tsx DIFF=授权断言补充（24 passed） |
| 15 | literal `**` | 34 处 = 27 渲染文本 + 3 JSX 注释（Analysis / Quality / System 各 1 处）+ 4 测试行 |

字数比（`git diff -U0` 行内 CJK 字符统计，可复跑）：
- 前端 11 文件：删除 3388 / 新增 1883（净减 1505，增删比 0.56）
- `docs/projects/augmentor` 12 文件：删除 1023 / 新增 1044（净 +21，以口径修正为主）
- 根 README.md + augmentor/README.md：删除 126 / 新增 126（净 0，改路由表与命令说明）

G5（每组：注入 → 必红测试红 → finally 还原 → SHA-256 与注入前逐字一致）：

| 组 | 注入 | 红测试 | 还原 |
|---|---|---|---|
| G5-01 | 删 03-API 详细表 DELETE 删边行 | API 文档守卫 | 一致 |
| G5-02 | Settings 83/31 → 82/30 | Settings.test.tsx | 一致 |
| G5-03 | 删「综合状态没取到…不碰管道」 | System.test.tsx | 一致 |
| G5-04 | 首载失败固定文案「显示的是上次读数」 | System.test.tsx | 一致 |
| G5-05 | 五条高风险文案 | 转 t3（本轮未改），不计 FAIL | — |
| G5-06 | 摘 DELETE 端点鉴权依赖；full-schemas 字段改名 | security/key_channel；schema conformance | 一致 |
| G5-07 | 血缘卡行号注入；Popconfirm 原文改字 | System.lineage.test.tsx；System.backup.test.tsx | 一致 |

G6（真浏览器 ego，视口 500×847，augmentor :3000 + 后端 :8000；网络态用页面级 XHR 拦截注入，不杀共享后端）：
- S1 加载中 PASS：悬挂 `/api/system/dependencies` + `/api/status` 后重进页面 → 只显示「正在加载依赖诊断…」，无明细无错误。
- S2 正常 PASS：`必需依赖齐备（共 3 项可用）`；依赖明细 9 行（pandas/openpyxl/yaml 已安装，faiss/psutil/sentence_transformers/sklearn/chromadb/PIL 未安装）；降级功能 6 条标签。
- S3 首载双端点失败 PASS：`依赖诊断未取到` + 失败描述；无「显示的是上次读数」、无明细。
- S4 综合状态失败、诊断成功 PASS：`综合状态没取到，这份依赖诊断来自不碰管道的那条端点` + 明细仍显示。
- S5 刷新失败保留上次读数 PASS：先正常加载，再拦截依赖端点并点「刷新依赖诊断」→ `依赖诊断刷新失败，显示的是上次读数` + 明细保留。
- S6 首载依赖端点失败、退回综合状态 PASS：明细来自综合状态；但标题仍是 `依赖诊断未取到`，与已显示明细自相矛盾（遗留项）。
- 闭环 PASS：登记 g6-a / g6-b（源文件 demo_data.json）→ 选源/目标/类型 → 建立依赖边（图中边 1、节点 2、删除按钮出现）→ Popconfirm「删除这条依赖边？同向的依赖边会一并删除。」确认删除（图中边 0、按钮消失）→ 注销 g6-b / g6-a（Popconfirm「注销后与它相连的边会一起清掉」）→ F5 后 g6-a/g6-b 均不出现、节点/边 0 → `GET /api/system/dependency/datasets` 返回 `{"datasets":[]}`。
- 11 路由抽检：/、/dashboard、/augment、/quality、/security、/export、/multimodal、/versions、/settings、/system 均正常渲染、无错误边界；/analysis 主区只有数据集选择器（无卡片、无空态说明，疑似既有 UX 问题，记录不改）。
- 截图证据：`G6-S1-loading.png`、`G6-S3-first-load-fail.png`、`G6-S5-refresh-stale.png`（S2/S4/S6 以页面断言实测记录，未逐一截屏）。

G7：见本文件所在提交（逐文件 `git add`，禁 `git add -A`）。

## §4 结果

- 依赖诊断独立取数（不碰管道端点优先；首载失败退回综合状态；刷新失败保留上次读数），首载/刷新失败文案分开。
- DELETE /api/system/dependency/edges 后端端点（幂等 deleted=false；注册表不存在 404；回环写门）+ 前端边表删除按钮与 Popconfirm 闭环。
- api.ts 类型 import 修复；l224 行号引用 603→605 文档同步。
- inject_defect_check.py 五锚点刷新（锚点刷新、缺陷语义不变）：A deps.py 解 JSON 错误详情改走 `_json_decode_detail`；H split 端点改指现行 `split_outputs`/`run_in_thread_locked` 段；I stats 端点改指 `stats = await run_in_thread(calculate_statistics, ...)`；K streaming 改指单行未闭合数组 return；M close() 条件补 `and not self._failed`。
- 前端 12 页/组件文案精简，冗余说明合并，保留白名单/409/鉴权等业务规则提示。
- 新增测试：删边闭环三例（TestDependencyEdgeDeleteClosesTheLoop：真删落盘 dependencies.json==[]、401、无边幂等 deleted=False）；System.test.tsx 新增「首载依赖诊断失败时，真实 ApiError 的 detail 原文要显示出来」（锁 apiErrorDetail 只认 axios response.data.detail 的行为；该文件由 23 增至 24 passed）。
- 参考：Ant Design Popconfirm/Table 组件约定、FastAPI Query 参数与 404 语义、仓库既有 `to_http_error` 错误口径。

> 环境注记（t267）：:44 的「2 skipped」为当时环境口径；最新全量实测为 11076 passed / 7 skipped（2026-12-23 t139 复跑），跳过数随环境变化。

## §5 遗留风险

1. t3 高风险文案（含 G5-05 五条）在本次提交中未改，由 t3 单独提交闭环。
2. S6 标题「依赖诊断未取到」在已显示综合状态明细时语义矛盾；/analysis 无数据时主区无空态说明。两处均为文案/UX 观察项，留 t3 或后续页面审查。
3. 全量 pytest 有 2 条既有条件跳过（非本次引入）。
4. `system_ops.py` 工作树曾被外部写成 CRLF：已归一为 LF，归一后 sha256 与 t39 基线 `e94a3cb15ebbbcc09711257ac898ec3d0a8d8b502b00992895f69eddffe031b3` 逐字一致，提交不含行尾 churn。
5. t35 完整字段清单未随消息下发到本会话，本台账按 t30/t37/t39 已下发口径回填。
6. 备份 busy key 交叉互删（t90/t94 报告）、visualize POST 鉴权、版本族 404、备份 verify 限额等属 t108 范围，另行修复。
7. t108 提交后需复跑 test_api_openapi_contract.py（t108 会再次重钉行号引用与契约键集，本台账的读数与引用以复跑结果为准）。
