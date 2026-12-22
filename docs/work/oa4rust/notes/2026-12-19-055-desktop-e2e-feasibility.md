# desktop 点击级 e2e：现状取证与环境结论（t506）

- 日期：2026-12-19
- 结论：**本轮无法产出可证伪的点击级 e2e 用例**。现有 Playwright 套件是「live-only」，需要真实后端 + 数据库 + 账号口令 + 前端 dev server；本执行环境没有这些，且后端在 Windows 上无法链接（printpdf 的 GNU ld export ordinal 上限）。零代码改动。

## 1. 现有套件与运行方式（file:line）

| 事实 | 证据 |
|---|---|
| 测试目录 `./e2e`，只匹配 `**/*.spec.ts`，串行（workers: 1），60s 超时 | `oa4rust/playwright.config.ts:8-16` |
| `BASE_URL` 默认 `http://localhost:3000`（**真实后端**），无 mock server | `playwright.config.ts:6,23` |
| `globalSetup: './e2e/global-setup.ts'`：跑任何用例前要登录真实服务 | `playwright.config.ts:17` |
| 登录依赖 `E2E_USERNAME` / `E2E_PASSWORD` 环境变量，失败即抛错 | `oa4rust/e2e/support/live.ts:13-24` |
| 套件用 `auditApiResponses` 监听真实网络响应（404/5xx 记失败） | `live.ts:26-44` |
| 现有 spec：`app-coverage`、`designer-roundtrip`、`live-gui-expanded`、`meeting-business`、`oa-flows-live`、`r11-five-flows`、`workflow-runtime` | `oa4rust/e2e/*.spec.ts` |

## 2. 环境核对

| 前提 | 现状 |
|---|---|
| Chromium 浏览器 | **有**（`%LOCALAPPDATA%\ms-playwright` 下 chromium-1248 等） |
| 前端 dev server | 未启动（可以启动） |
| 后端服务 | **不可用**：Windows 上 `oa4rust` 二进制因 printpdf 链接失败无法构建（既有环境限制），且没有已迁移/种子的数据库与 e2e 账号 |
| `E2E_USERNAME` / `E2E_PASSWORD` | 无（真值不入库，也不得读取 `.local.keys`） |

因此 `globalSetup` 与所有 live 用例都无法执行；「注入反证 → e2e 精确红 → 还原 SHA 一致」也就无从谈起。

## 3. 可选方案（需 captain 拍板，本轮未做）

1. **在能起后端的 CI/容器里跑**：沿用 `e2e-live` 的方式（一次性 PG + 迁移 + 种子 + 后端 + vite），我可以按该环境写 3–5 条高风险写操作用例（登录、审批通过/驳回、申诉审核、改密）并做注入反证。
2. **纯前端 mocked e2e**：新增一个不带 globalSetup 的 Playwright 配置，用 `page.route()` 拦截 `/oa4rust-api/**`，覆盖成功/失败/409/超时四类响应，对桌面端页面做点击级闭环。这能在本机跑（浏览器已有），但要新增配置 + 一批 mock 夹具，属于中等改动；我没有在本轮凭猜测去写未验证的用例。

## 4. 未确证清单（不猜改）

- 高风险写操作页面的选择：`ApprovalTaskDetail` / `AttendanceApp`（申诉）/ `Personal`（改密）/ `LoginScreen` 都需要在上面任一环境里实际跑过才能定断言。
- 桌面端页面在 mocked 后端下的初始化依赖（session、config、wallet 等）未逐一核对。

## 5. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| e2e 定向运行 | SKIP | 环境不具备（见 §2） |
| `pnpm typecheck` | SKIP | 零代码改动 |
| 全量 `pnpm test` | SKIP | 零代码改动 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
