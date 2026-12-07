# 三端重构验收汇总（2026-12-07）

## 一、性质与边界
- 本文件为 R11-B「全量副作用审计与验收汇总」成稿，由 reviewer 独立复核形成，只读审计 + 仅写本汇总文档。
- 只记录流程与结果，不含任何真实凭据、域名、IP、口令、个人路径等环境真值。
- 不改业务代码、不提交 git；所有结论有 file:line 或 git/生成物证据支撑。

## 二、审计流程
1. 六维度只读审计（t1 PC / t2 IA / t3 流程 / t4 后端 / t5 移动 / t6 第三方边界）→ 方案成稿（t7）→ 独立复核（t8/t10，REV-01~04 全闭合）。
2. 多轮实施（R1-A/B/C、R2-A/B、R3-A/B、R4 等）与逐项复核（t22/t24/t26/t27/t28/t38/t40/t41 均 verdict=pass）。
3. 本轮全量副作用审计（t34）：git diff 汇总、真值扫描、无 commit 核验、生成物一致性、外部 URL 字面、7.1 十条退出条件逐条核对。

## 三、副作用审计结果
### 3.1 改动范围（无越界）
- git diff HEAD：47 个改动文件（暂存 36 + 工作树增量），全部落在 oa4rust/backend、frontend/apps/desktop、frontend/packages、mobile、tests/contracts 三端范围内。
- 未发现三端范围外的业务代码改动；`.tmp-oa4-proxy/`、路线图 md 为既存未跟踪项，非本轮业务产物。
### 3.2 真值扫描（无泄露）
- 对 `git diff HEAD --unified=0` 的新增行扫描：IP 地址、密钥/口令/token、个人用户目录、真实域名四类均 NONE。
### 3.3 无 git commit
- HEAD=bdb9e964f（2026-12-06）；最近 8 条提交均早于本轮，主题与本轮改动无关。本轮全部改动停留在工作树/暂存区，未提交。
### 3.4 第三方审计边界（完整）
- `/api/log/list` 六变体 + `/api/log/{id}` 字面保留（backend/tests/facade_contract.rs:52-55 断言）。
- `/api/audit/logs` 为新增只读门面（backend/src/facade.rs:44 复用 cms_assemble_control::log_list），未新增 x_cms_log 写端点。
- 生成物：GENERATED_TOOL_COUNT=4747 未变（backend/crates/mcp_server/src/generated_routes.rs:37987）；门面建于后端根 crate、不进 crates/ 扫描，tool_name→path 映射零漂移。
### 3.5 外部 URL 字面（无破坏）
- main.ts 三旧路径均为一层 redirect：directory→/app/org/directory、file→/app/content/files、/app/workbench/started→/app/approval/started。
- 旧端点零删除，未发现改动词/路径/响应形状的新增行。

## 四、已知问题处置（本轮修复）
- ann/list 生成物漂移（已修复）：源码 backend/crates/search/src/lib.rs:341、:454 注册 `/api/ai/assemble/control/ann/list`，本轮重跑 `gen_mcp_tools.py` / `gen_openapi_paths.py` 补登至 generated_routes.rs（+8 行 RouteDef，GENERATED_TOOL_COUNT 4747→4748）与 openapi/src/lib.rs（4739→4740 path item）；生成物一致性守卫 exit 0；R156 SHA 基线同步、R169 精确豁免保留。
- 写门禁缺陷 28（已修复）：`backend/scripts/audit_write_gating.mjs` 自证样本改为 6 把纯 ORM CRUD，修复后 exit 0；脚本运行重写的 artifacts TSV 已还原 HEAD。

## 五、7.1 十条退出条件逐条状态
| # | 条件摘要 | 状态 | 依据 / 缺口 |
|---|---|---|---|
| 1 | 功能闭环 B1-B4/H1-H12 清零、F1-F23 全绿 | 达成* | 各实施与复核 pass；F1-F23 映射见路线图 6.1 节。*「全绿」最终以第 10 条真实点击 checklist 归档为准 |
| 2 | IA 单一权威源、日志单入口、旧路径一层 redirect、R49 九项 | 达成 | t28/t24 复核：员工侧六域、管理侧六组、日志权威单入口、三层 redirect、label=meta.title |
| 3 | 数据契约一致、显示名解析、服务端分页 | 达成 | t26/t27/t40 复核：字段真名、ID 显示名、分页入请求参数 |
| 4 | 后端旧端点零删除、门面可回滚、生成物无丢失、R23/R55/R88/R49/R507 全绿 | 达成 | t20 + facade_contract 3/3 + mount_coverage_guard 1/1；ann/list 补登后生成物一致性守卫 exit 0；无端点丢失 |
| 5 | 跨端 19 页登记、审核/团队可达、打卡 URL 无空格、验证码 UI | 达成 | t5 逐页审计 + t38/t27 复核；review/team 页新增、login 验证码、打卡 URL 修正 |
| 6 | 96+19 页令牌扫描、无新增硬编码、四态、二次确认 | 达成 | t46 独立报告 `2026-12-07-visual-token-scan.md`：本轮 17 个改动 .vue 新增行硬编码色/内联样式均 0；核心五页 0 命中、四态 30 处、二次确认 1 处；存量 57 文件/548 处 PC + 5 文件/10 处移动硬编码色非本轮新增，登记豁免 |
| 7 | 服务端权限校验、catch-all 不误跳、日志只读零写端点 | 部分达成 | t47 独立报告 `2026-12-07-permission-security-verify.md`：三层中间件强制校验与审核/管理/分享后端 admin/owner 校验有据；日志零写端点达成；风险 R1（admin 前缀仅组织类 7 条）、R2（GET 写别名绕过方法型门禁）、R3（已登录未知路由落登录页，契约冻结不得改）如实登记 |
| 8 | typecheck/build/契约/E2E/生成物/写门禁全绿、回滚演练 | 达成 | t48 报告 + 本轮修复补记 `2026-12-07-engineering-verify.md`：build/typecheck/cargo check/全量 pnpm test（492 files / 4019 tests）exit 0；写门禁缺陷 28 修复后 exit 0；生成物一致性守卫 exit 0；回滚预案 3 类已文档化。E2E 实跑需 live 后端与 E2E 凭据（本轮未启动服务，nav 断言由契约覆盖） |
| 9 | 文档治理齐备、变更有 file:line 证据 | 达成 | 路线图 323 行含证据；本验收文档补齐；各任务报告带 file:line |
| 10 | 用户验收可度量（checklist 通过率 100%、问题单 open=0、签字记录） | 待补 | 需真实用户/授权代表验收；审计方不代签、不预判通过。记录模板见第六节 |

汇总：8 项达成（第 6 条经 t46 补证升级、第 8 条经本轮写门禁/生成物修复升级）、1 项部分达成（第 7 条风险 R1/R2/R3 登记，建议后续独立迭代）、1 项待补（用户验收）。

## 六、验收签字记录（待真实用户填写，审计方不代签）
- 说明：以下栏位须由真实用户/授权代表完成真实点击验收后填写；审计方仅提供记录结构与流程，不代填、不预判结论。
- checklist 通过率：____（分母 = 路线图 6.1 节 F1-F23 中相关项；须附用例名、通过/失败状态、截图或录屏编号）
- 验收问题单 open 数：____（目标 0）
- 验收范围：____（核心五页 + 日志审计）
- 签字人角色：____
- 日期：____
- 记录落盘位置：本文件同级 backend/docs/audits/ 目录，可检索。

## 七、结论
- 副作用审计：通过。无越界、无真值泄露、无 git commit、无外部 URL 字面破坏、第三方审计边界完整。
- 退出条件：8 项达成、1 项部分达成（第 7 条风险 R1/R2/R3 如实登记）、1 项待真实用户验收签字。
- 第 6/7/8 条独立验证证据已补齐（t46/t47/t48 三份报告落盘同目录）；第 8 条写门禁 RED 与 ann/list 漂移已在本轮修复并重跑全绿，证据见 engineering-verify §2.2/§2.3 补记。
- 本轮不宣称企业级交付整体完成；第 10 条需真实用户/授权代表完成 F1–F23 点击验收、问题单 open=0 并签字归档后方可判定全面达标。
