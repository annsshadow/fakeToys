# oa4rust SPA 深链 / 静态回退与 dev WS 代理闭环修复台账（t9）

## 元数据

- 任务 / Attempt：t9 / 8e43a750-cbe4-4c4f-ba81-b5064fb92190
- 日期：2026-12-22（取自文件名；原元数据节未记录）
- 子项目：oa4rust
- 真父提交：ebc46654fa7d34d042bc74ad34240c0bfe37a393（提交前 `git rev-parse HEAD` 实测；本台账随修复同组提交，提交后以 `git rev-parse <t9_hash>^` 复核逐字相等）
- t7 修复提交：17c6b85caf157ece5191a16b11dc04e0dd3220d2（内容基线，仅作 §2/§5 参照）
- 写域：t7 = 1 file（main.rs 66+/4-，内容基线）；t9 = 3 code files（main.rs 214+/54-、desktop vite.config.ts 7+/0-、mobile vite.config.ts 4+/1-）+ 本台账 1 file；全部位于 oa4rust/
- 脱敏级别：0 真值（仅 loopback 127.0.0.1 与占位符）

## 1. 改动

- `oa4rust/backend/src/main.rs`
  - SPA fallback 抽出独立 `async fn spa_response(req, web_dist_root, index_cache)`：非 GET/HEAD 直接 404；`spa_returns_404_for` 对 ASCII 小写化后的 `/api`、`/ws`、`/oa4rust-api`、`/oa4rust-ws`、`/mcp` 做精确或 `prefix/` 判定；逐段拒绝 `..`（403）；`/assets/*` 保持 `cache-control: public, max-age=31536000, immutable`；index.html 走 mtime 失效的内存缓存。
  - 注释同步为实际语义（仅 GET/HEAD 深链回退；API/WS/MCP 前缀与写方法保持 404）。
  - 测试：`send_spa` 泛型 helper；`spa_fallback_http_service_rejects_mutating_methods_and_unknown_prefixes` 覆盖 GET `/login`（200 text/html 且无 Cache-Control）、HEAD `/login`、带/不带前缀 `/assets/app.js` 的 immutable、API/WS/MCP 大小写与前缀 404、POST/PUT/DELETE/PATCH/OPTIONS/TRACE 矩阵、`/assets/../index.html`、`/../etc/passwd`、`/oa4rust/../etc/passwd` 403；`TempDirGuard` RAII 替换手动清理。
- `oa4rust/frontend/apps/desktop/vite.config.ts`：dev proxy 新增 `/oa4rust-ws` → `ws://localhost:3000`（`ws: true`，rewrite 去前缀）。
- `oa4rust/mobile/vite.config.ts`：同上补齐 `/oa4rust-ws` 代理；:20 注释同步为 `/oa4rust-api`、`/oa4rust-ws`（均网关前缀，转发时剥离）与 `/ws`。
- 本台账。

## 2. 依据

- t8 独立验收 PASS（17c6b85ca 深链刷新与 SPA 回退基线）。
- t19 A–E 验收要点；t34 提交前复核清单；t44 t9 缺口裁决（M4 双端补齐、M7 补 immutable/403/method 断言、台账统一 dated 路径）；t57 契约交叉复核；t59 提交后验收卡 + captain R0 真父裁决；t62 五提交线性顺序（t9→t1→t53→t3→t31）；t68 M7 断言缺口与注释同步核验卡；t83 schema 漂移结论（仅入 §5，不动夹具/迁移）。
- P3（匿名端点收紧）经 t32 评估为非零契约破坏，本轮不实施；P2（登录失败文案）与 P4（种子夹具 403）归 t31。

## 3. 验证

统一证据目录 `oa4rust/backend/.tmp-t9/`（gitignored）。格式：门禁 | 执行主体 | 实跑 | 工作目录 | EXIT | 计数 | 证据。

- G1 rustfmt | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g1-rustfmt.log
- G2 cargo check --bin oa4rust --locked | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g2-cargo-check.log
- G3 cargo test spa_cache_tests | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend（Linux 门禁容器） | EXIT=0 | 计数=4 passed / 0 failed | 证据=oa4rust/backend/.tmp-t9/g3-spa-cache-tests.log
- G4 cargo test --bin oa4rust --locked | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend（Linux 门禁容器） | EXIT=0 | 计数=11 passed / 0 failed | 证据=oa4rust/backend/.tmp-t9/g4-cargo-test.log
- G5 cargo build --bin oa4rust --locked | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend（Linux 门禁容器；Windows mingw 链接失败，见 §5） | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g5-cargo-build.log
- G6 pnpm typecheck | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g6-pnpm-typecheck.log
- G7 pnpm build | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g7-pnpm-build.log
- G8 pnpm test:contracts | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust | EXIT=0 | 计数=9 files / 31 tests passed / 0 failed（不低于 t8 基线） | 证据=oa4rust/backend/.tmp-t9/g8-contracts.log
- G9 pnpm --filter @oa4rust/mobile build | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust | EXIT=0 | 计数=n/a | 证据=oa4rust/backend/.tmp-t9/g9-mobile-build.log
- G10 双端 WS 探针 | 执行主体=oa-owner | 实跑=no（skipped，非 passed） | 工作目录=oa4rust/frontend/apps/desktop、oa4rust/mobile | EXIT=n/a | 计数=skipped | 证据=oa4rust/backend/.tmp-t9/m4-desktop-ws.log、m4-mobile-ws.log、m4-proxy-static.log。原因：宿主 :3000 被其他项目 dev server 占用，oa4rust 后端无法在该端口就绪，且无有效会话，无法取得 101。desktop 探针在目标临时改指容器后端时经代理得到后端 401 JSON（证明 `/oa4rust-ws` 转发与 rewrite 生效），未配置代理的对照路径为 Vite 404/text-plain；mobile 探针未取得可用转发证据（5174 另有其他项目进程），不得据此宣称 M4 运行时闭环。
- G11 HTTP 路由矩阵（OFF/ON 双态） | 执行主体=oa-owner | 实跑=yes | 工作目录=oa4rust/backend（容器内 curl --path-as-is，后端 127.0.0.1:3000 OFF / :3001 ON） | EXIT=0 | 计数=OFF 态 22 项全部符合；ON 态 8 项全部符合（/mcp GET/POST 均 401 application/json，非 HTML） | 证据=oa4rust/backend/.tmp-t9/g11-route-matrix.log、m7-mcp-http-off.log、m7-mcp-http-on.log
  - OFF：GET `/mcp`、`/MCP/tools`、`/API/unknown`、`/oa4rust-api/unknown`、`/oa4rust-ws/unknown`、`/ws/unknown` 均 404；`/openapi.json` 200；GET `/login`、`/app/workbench/today`、`/oa4rust/login` 与 HEAD `/login` 均 200 text/html；`/assets/*` 与 `/oa4rust/assets/*` 200 text/javascript + immutable；POST/PUT/DELETE `/unknown`、`/login` 与 GET `/api/unknown` 均 404；`/../etc/passwd`、`/oa4rust/../etc/passwd`、`/assets/../index.html` 均 403。
  - ON（`--http`）：`/mcp` GET 与 initialize/tools-list POST 均 401 application/json（未带真实会话，非 HTML）；未知前缀仍 404；`/openapi.json` 200。
- G12 git 写域 / G13 0 真值与占位符扫描：由独立验收在提交后执行（本台账随提交入库，无法内含自身提交 hash 的实测值）；判据见 §4/§5 与 t59/t68 卡。

RED→GREEN 反证（同一 attempt 内已实跑）：RED 为还原旧 fallback 实现后 `spa_fallback_serves_frontend_routes_and_rejects_api_ws` 在「可选 MCP 路由不应回退 HTML」panic、HTTP oneshot 测试在「POST /unknown 不应回退成 index.html left: 200 right: 404」panic；GREEN 为 G3 4/4、G4 11/11。

## 4. 结果

- M2（非 GET/HEAD 不回退）、M3（404 前缀与大小写）、M7（HTTP 层断言：immutable、index 无缓存、403、method/prefix 矩阵）、M8（注释同步）闭环；M4 双端代理配置已补齐并静态核验，运行时 101 探针因端口占用与会话缺失记为 skipped，待独立验收在可用环境补跑。
- 定向 4/4、全量 11/11、契约 31/31、typecheck/build/mobile build 全 EXIT=0；OFF/ON 双态矩阵无 HTML 200 逃逸、无 403 变 404、immutable 头正确。
- 浏览器回归（桌面深链刷新、公告发布/软删、H5 深链、错口令文案）未由本人执行（浏览器令牌不在本任务），必须由独立验收完成；本台账不以测试通过代替业务体验。

## 5. 遗留风险

1. G10 全链路 101 未实跑：需 oa4rust 后端在 :3000 就绪且有有效会话；本次端口被其他项目占用。独立验收须在有后端与浏览器令牌时补跑双端探针，否则保持 skipped。
2. 浏览器回归未做：桌面/移动端深链刷新、公告发布与软删持久化、错口令提示等由 oa-verifier 按 t59 S2 执行。
3. 最小种子库 x_org_* 权限数据缺失导致部分 widget/通讯录 403（P4，归 t31；t70 边界：匿名端点须 401 且无 PII、零写入；禁止扩 AUTH_EXEMPT_PATHS/rbac 豁免消 403）。
4. 登录失败文案不友好（P2，归 t31；t67 预案：desktop session.ts message-only 提取、mobile http.ts 2xx 早退前拦截、store/session.ts 中文映射；禁止把后端 200 改 401）。
5. 匿名端点族（P3）仍开放：t32 评估为 legacy R401J200 契约，收紧需整族权限策略决策，本轮不实施。
6. M5：mobile 端 realtimeApi 声明与 `setWebSocketBase` 消费者不一致，未在本次闭环。
7. 裸端口部署需同源网关剥离 `/oa4rust-api`、`/oa4rust-ws`，否则前端前缀不可用。
8. Windows mingw 链接失败（printpdf 导出序过大），门禁以 Linux 容器实跑为准，不得把 Windows 记为通过。
9. t83 schema 漂移（`x_org_identity.person_id` 在 030 为 NOT NULL DEFAULT '' 与 `u2_org.rs` 的 NULLIF 分叉；group→role 双真值源 `x_org_group_member.role_id` 与规范表 `x_org_group_role`）：不得编辑已应用迁移或顺手改夹具，待 t89 统一方案落地。
10. `/openapi.json` 响应 content-type 为 `application/octet-stream`，属预存在行为，不在本轮范围。

## 6. 后续（t31）

- **P2 登录失败文案（已闭环）**：代码提交 `e9a464e2c`（父 `166ec5f25`），7 文件，全部在 oa4rust/。
  根因是代码事实：后端登录失败为 HTTP 200 + `ActionResult::error`（`shared_http/src/response.rs` 只有 type/message，无 error 字段）；桌面 `sdk/src/session.ts` 只读 `resp.error` → 恒空 → 继续 who → 误报 `Login did not create a session`；移动端 `authApi.login` 的 `discardResponse: true` 直接吞 body。
  修复：桌面 `extractErrorMessage(resp)` 优先并保留顶层 error/data.error 兼容；移动端去掉 discardResponse，由 `http.ts parseEnvelope` 拦截信封，`store/session.ts` 只做中文映射（未知错误原样透出）；同步修正 `core/errors.ts` 过期 401 注释。未改后端 legacy 信封。
  验证：`sdk/src/session.test.ts` 先 RED（3 failed | 13 passed，均因 `Login did not create a session`）后 GREEN 16/16；全量桌面 vitest 400 文件 / 2687 测试通过；移动端 vitest 145 文件 / 1029 测试通过；sdk/mobile/core typecheck EXIT=0。仓库级 `pnpm lint` 在基线即失败（无关目录的既有诊断），本次触碰文件的定向 biome 仅剩既存 `noExplicitAny` 警告。
- **P1**：已在 t9 的 `29c430327` 完成（见 §1–§4），本项不重做。
- **P4 种子库 x_org_* 403**：按 captain 指派转入 t109 验收卡；本台账不记录其结论。边界仍按 t70：只调夹具，不动代码不变量，不编辑 022 或任何已应用迁移（schema 漂移见 §5 第 9 条，由 t89 统一方案落地）。

## 7. t118：四个 busy 泄漏与无效重试按钮（t105 M3/M4/M10/M11）

- 源码提交 `18f4f0870`（父 `d35e85759`），测试提交 `4ca8202b7`（父 `18f4f0870`）。
- **M10 撤回**（`StartedWorkView.vue`）：旧序在 id 校验之前置 `retractBusy=true`，且早退分支在 try/finally 之外 → 缺标识一次后整页撤回永久锁死；改为先校验再置 busy。
- **M4 审核**（`ContentReviewView.vue`）：旧序 busy 在 id/意见校验之前 → 校验失败一次按钮永久 busy；改为校验通过后再置 busy。
- **M3 上传**（`ContentFilesView.vue`）：「重试」把 MouseEvent 直接传给 `onUpload` → 永远提示「请选择文件」；在途时可再次选择并发上传。改为 `lastUploadFile` 重试、`uploadBusy` 防并发、输入框与重试按钮在途禁用、完成后清空 input 以支持重选同名文件。
- **M11 催办**（`StartedWorkView.vue`）：无 busy/disabled；新增 `urgeBusy` 驱动确认框 busy 与列表按钮 disabled，并在 finally 复位。
- RED→GREEN（同一 attempt 实跑）：四个定向测试文件先 RED（催办同 tick 连点发 2 次请求；重试后 uploads 仍为 1 且出现「请选择文件」；在途 input 未禁用；撤回/审核早退后 busy 卡死），修复后 4 文件 / 11 测试全绿；桌面全量 vitest 402 文件 EXIT=0；全仓 `pnpm typecheck` EXIT=0。
- 未验证：浏览器真实交互未实跑（本轮没有后端与浏览器环境），按钮 disabled、重试与并发拦截只在 jsdom 组件级验证。

## 8. t122：审批/发起已提交后的保存失败与数据丢失（H1/H2）

- **H1 审批成功后保存失败可再次审批**（`ApprovalTaskDetail.vue`）：旧实现 `submit()` 在 `approveTask` 成功后调用 `saveFormData`，保存抛错时只写 `actionError='提交失败'`，按钮重新可用且表单仍在，用户再点「审批通过」会对同一任务再发一次 `/complete`。
  修复：新增 `approvalPhase`（`idle|approving|saving|saveFailed|success`）与 `approvalCommitted`，审批一旦成功即锁定全部动作按钮（审批/驳回/转办/退回/指派提交），保存失败单独归属 `saveError`（「审批已完成，但表单数据保存失败」）并只允许「重试保存表单」；重试只保存、不再次审批；保存成功后进入 `success` 再做列表刷新与跳转，后置失败不再改判已提交事实；保存载荷直接由当前值与基线差异构造，成功后同步基线。
- **H2 发起成功后保存失败可重复发起 + def 未就绪静默丢值**（`StartProcessView.vue`）：旧实现 `startWork` 成功后若 `saveWorkData` 失败，错误归为「发起失败」，流程与按钮恢复可用 → 再点会创建第二张工作单；且 `if (def && Object.keys(def.moduleList).length)` 在 def 未就绪时静默跳过保存，用户已填值丢失。
  修复：`createdWorkId` 提交闩锁，成功后只允许重试保存（`retrySaveWorkData` 不再调用 `startWork`），按钮文案区分「保存中…/重试保存表单」，流程项与标题在提交后禁用；发起前若 def 未就绪且已有表单值则明确拦截；保存失败文案改为「已发起，但表单数据保存失败」。
- RED→GREEN（同一 attempt 实跑）：新增两条行为用例先 RED（H1 显示「提交失败：保存被拒绝…」、H2 显示「发起失败：保存被拒绝…」且可重复发起；2 failed | 10 passed），修复后两文件 12/12 绿；相关 10 文件（ApprovalTaskDetail*、R487.startProcess*、R516、R573、StartProcessView）51/51 绿。源码顺序守卫（`R487.startProcess.contract.test.ts:177`、`R516.draftBox.contract.test.ts:199`）要求 `.startWork(` 文本先于 `.saveWorkData(`，因此保存助手定义在 `submit` 之后。
- `pnpm --filter @oa4rust/desktop typecheck` EXIT=0；`pnpm --filter @oa4rust/desktop build` 成功。
- 未验证：真实浏览器审批流程未实跑（没有可登录后端会话），锁定/重试/防重复只在 jsdom 组件级以真实组件 + mock HTTP 验证。
- 遗留：后端仍是「审批完成」与「表单保存」两个独立请求，无事务；前端只能保证不重复审批并明确提示保存失败，最终一致性仍需后端合并接口（超出本次范围）。

