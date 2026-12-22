---
title: "公益站自动签到适配：网页会话、令牌轮换与领取落账判定"
date: 2026-12-21
last_refreshed: 2026-12-21
category: integration-issues
module: auto-checkin
problem_type: site_integration
component: site-adapters
severity: medium
symptoms:
  - "新公益站没有现成客户端，签到端点/鉴权方式未知，抓包看到 /v1 模型网关与 /api/v1 面板接口混在一起"
  - "网页登录页有 Cloudflare Turnstile / GitHub 授权，脚本直接 POST 登录接口返回 TURNSTILE_VERIFICATION_FAILED 或被人机验证拦下"
  - "用 sk- 模型 API key 调签到接口返回 401 INVALID_TOKEN；只带 Cookie 调用返回 success 但实际没落账"
  - "refresh_token 刷新一次就轮换，没写回新值导致第二天会话失效；多标签页并发刷新互相覆盖"
  - "领取接口 HTTP 200 / code 0 不代表真的签上了，立即查状态仍是未签到"
  - "站点下线后删适配器，默认配置、环境变量示例、测试与覆盖率棘轮仍引用旧站点"
root_cause: unknown_or_changing_site_auth_and_checkin_contract
resolution_type: browser_session_adapter_plus_polling_verification
tags: [auto-checkin, site-integration, playwright, browser-session, localStorage, jwt, refresh-token-rotation, cloudflare-turnstile, waf, idempotency, polling, sub2api, new-api, coverage-ratchet]
applies_when:
  - "给 auto-checkin 接入一个新的公益站/面板自动签到"
  - "脚本登录被人机验证（Turnstile / 滑块 / PoW）或 OAuth 挡住，需要复用人工登录后的浏览器会话"
  - "接口用 localStorage 里的网页 JWT / refresh_token 鉴权，而不是 Cookie 或 API key"
  - "签到接口返回成功但需要确认是否真正落账"
  - "下线 auto-checkin 中的旧站点并清理代码、文档与覆盖率基线"
related_components:
  - auto-checkin/src/sites/xingchi.ts
  - auto-checkin/src/sites/agentrouter.ts
  - auto-checkin/src/sites/newapi-client.ts
  - auto-checkin/src/sites/index.ts
  - auto-checkin/src/login.ts
  - auto-checkin/src/runner.ts
  - auto-checkin/src/browser.ts
  - auto-checkin/test/fake-page.ts
  - auto-checkin/test/xingchi.test.ts
  - auto-checkin/coverage-baseline.json
---

# 公益站自动签到适配：网页会话、令牌轮换与领取落账判定

## 背景

auto-checkin 的站点适配框架是「Playwright 持久化浏览器 profile（`sessions/<siteId>/`）+ 一次性人工登录 + 每日定时调用适配器」。
2026-12 时点只剩两个站：AgentRouter（new-api 分支、GitHub 授权、阿里云 WAF 人工滑块）和星驰API（`xingchiapi.com`，sub2api 面板、`/api/v1/*`、网页 JWT）。
VyceAI（自定义 API + PoW + 领取后轮询）与 JustWoker（new-api token 分支 + 余额差值判定）已下线，代码删除；它们的通用经验保留在本文，供下一个站点复用。

## 快速接入清单（新站点照做）

1. **先看公开接口与前端 bundle，不要先写选择器**：下载登录页/控制台引用的主 JS，搜 `/checkin`、`/signin`、`refresh_token`、`localStorage`、`Authorization`、`/api/`；同时看公开配置接口（如 `/api/v1/settings/public`）确认站点类型与功能开关。前端 axios 拦截器会直接暴露解包后的响应结构与错误分支。
2. **分清三类凭证，别混用**：
   - Cookie 会话：`fetch` 带 `credentials: "include"`，通常配 `fetchSelf` 判断登录；
   - `localStorage` 里的网页 JWT：必须显式加 `Authorization: Bearer <access_token>`，只带 Cookie 会出现「接口 200 但领取回滚/未落账」；
   - 模型 API key（`sk-...`）：只能调模型网关（常见 `/v1/*`），**不能**当签到鉴权，通常返回 `401 INVALID_TOKEN`。签到在面板接口（常见 `/api/v1/*`）。
3. **登录过不了人机验证就不硬刚**：Turnstile / 滑块 / OAuth 走 `npm run login -- <siteId>` 人工登录一次，profile 同时保存 Cookie 与 localStorage，后续每日任务直接复用。
4. **登录检测信号按站点选**：Cookie 站点看 `fetchSelf`；localStorage 站点看令牌键或受保护路由。`login.ts` 对 `adapter.wafGate === true` 的站点才等待 WAF 放行并在 `--checkin` 时立刻复用上下文；普通站点登录成功即可退出（星驰等不了 WAF 窗口，因为它的接口不在 WAF 后）。
5. **签到判定三件套**：`GET` 状态 → 未领才 `POST` → 复查落账。不要用「POST 返回 200 / code 0」直接判成功。
6. **失败要能定位**：每个失败阶段保存截图（`ctx.saveScreenshot(page, "<site>-<stage>")`），鉴权失败消息里带可执行命令 `请运行：npm run login -- <siteId>`。
7. **测试用 FakePage 的沙箱**：`fetchRoutes` 路由按 URL 子串匹配，可返回 JSON / HTML / 抛异常；`storageWrites` 断言令牌写回；路由第三参 `storage` 可模拟并发标签页轮换。
8. **下线旧站点时按引用清理**：`src/sites/<id>.ts` + 注册表 + 默认配置 + `config.example.json` + `.env.example` + `README.md` + `DEPLOY.md` + 测试 + `coverage-baseline.json`；本地 gitignored 的 `config.json`、`.env`、`sessions/<id>/` 另行处理（不入库）。

## 关键经验与坑

### 1. 令牌刷新：轮换值必须写回，且避免与 SPA 自己竞争

- `refresh_token` 往往一次性轮换（refresh 返回新的 `access_token` + 新的 `refresh_token`）。拿到新值后必须写回 `localStorage`（星驰键名：`auth_token`、`refresh_token`、`token_expires_at`；过期时间是毫秒时间戳 `Date.now() + expires_in * 1000`）。
- **不要打开会启动 SPA 的页面再刷新**：SPA 的 axios 拦截器在页面加载时可能也拿旧 `refresh_token` 去 refresh，两边竞争同一个一次性令牌，后到的一方失败，甚至把刚写入的新令牌清掉。星驰适配器打开的是同源轻量 JSON 接口 `/api/v1/settings/public`，不启动应用 JS，只借用该 origin 的 `localStorage` 与同源 `fetch`。
- **并发保护**：刷新前记下旧 `refresh_token`，拿到响应后先比较 `localStorage.getItem("refresh_token")` 是否还是旧值；变了说明其它标签页/进程已轮换，放弃写回并返回「会话被其它页面更新」提示重试，绝不拿旧响应的令牌覆盖。
- **刷新响应校验**：必须检查 `code === 0 && data` 且 `access_token` 非空；服务端没给新 `refresh_token` 时保留旧值；缺 `access_token` 直接失败，不要回退用可能已过期的旧 `auth_token`。
- 刷新请求不要带旧 Bearer；`Content-Type: application/json`，body `{ refresh_token }`。之后的状态/领取请求统一带 `Authorization: Bearer <新 access_token>` 与 `credentials: "include"`。

### 2. 领取落账：HTTP 200 / code 0 只是「受理」，不是「到账」

- 星驰：`GET /api/v1/user/checkin` 返回 `{ enabled, amount, claimed_today, total_count, total_amount, next_claim_at }`；`POST /api/v1/user/checkin` 返回 `{ status, amount }`；重复领取业务错误 `reason: "CHECKIN_ALREADY_CLAIMED"`。
- 正确流程：
  1. 校验 `enabled !== false`；`claimed_today === true` → `already`，**不要 POST**；`claimed_today` 缺失/非布尔 → 显式失败，别把未知当未签。
  2. POST 领取；`code !== 0` 且 `reason === "CHECKIN_ALREADY_CLAIMED"` → `already`，其它业务错误保留站点 `message` 失败。
  3. 成功后轮询 `GET` 复查直到 `claimed_today === true` 才判 `success`（星驰 3 次、间隔 1s；VyceAI 曾经 30s 才落账，按站点调整），超时判 `failed` 并保留「接口返回成功但未能确认落账」消息。
- 奖励金额取 `claimData.amount ?? claimData.status?.amount`；两者都缺时允许 `reward: null` 但状态仍可为 success。接口不返回账户余额时 `balance: null`，不要编造。
- 已签到但 POST 被拒（`CHECKIN_ALREADY_CLAIMED`）也是正常结果：状态 `already`、`reward: 0`，消息优先用站点返回的文案。

### 3. 响应健壮性：区分 JSON / HTML / 业务错误

- WAF 或登录页常以 **HTTP 200 + HTML** 兜底未知路径；先 `response.text()` 再 `JSON.parse` 包 try/catch，非 JSON 给出「HTTP 200 非 JSON 响应（可能被 WAF/登录页拦截）」，不能当成空对象继续。
- `code !== 0` 时用 `body.message` 作为可读原因，缺失时回退「响应格式异常」/HTTP 状态码；响应 `data` 缺失要显式失败（`响应缺少 data`）。
- 请求加超时（`AbortController` + 15s）；`AbortError` 转成「请求超时」，其它异常保留 `message`。
- `page.evaluate` 的回调会被序列化：**所有常量、辅助函数、类型都要写在回调内部**，外层模块变量在页面里不存在。

### 4. 登录与 WAF

- 人工登录入口 `npm run login -- <siteId>` 打开有头浏览器并持久化 profile；登录检测三路信号：接口 `fetchSelf` 成功、localStorage 里有用户对象/令牌（值长度 > 20）、URL 进入受保护路由。星驰登录成功后 URL 到 `/dashboard` 且 localStorage 有 `auth_user`/`auth_token`。
- 阿里云 WAF（AgentRouter）的 `/api/user/self` 会弹滑块，放行窗口十几秒；这类站点在适配器上标 `wafGate: true`，`login -- <site> --checkin` 会在人工过滑块后立刻用同一个上下文签到。星驰没有这层，不应等待 `clearWafGate`（它探测的是 `/api/user/self`，对 sub2api 站点永远等不到）。
- 不要尝试自动绕过人机验证；登录表单里的邮箱密码只在官方页面输入，工具不接触、不存储。

### 5. 可观测性与失败分类

- 每个失败阶段映射一张截图名：`session/refresh/session-changed → <site>-login-required`，`status/disabled → <site>-status-failed`，`claim → <site>-claim-failed`，`unconfirmed → <site>-claim-unconfirmed`，兜底 `<site>-error`。消息里给站点原始提示与下一步动作（重登录命令 / 稍后重试）。
- 结果只允许 `success | already | failed`（以及 runner 产生的 `skipped`）；`reward` 为数值或 null，`currency` 用站点单位（星驰是「额度」）。
- 保持 `runOne` 的单站故障边界：适配器异常在 runner 捕获成 `failed` 并落库，不能中断其它站点。

### 6. 测试写法（FakePage 沙箱）

- `test/fake-page.ts` 的 `page.evaluate` 在 Node 沙箱里执行，替换 `fetch`/`localStorage`：`fetchRoutes` 的 key 是 URL 子串，值为 `{ status, body }` 或 `(url, init, storage) => FetchStubResult`；`storageWrites` 记录 `localStorage.setItem` 的每次写入；路由第三参 `storage` 可用于模拟并发标签页改写 `refresh_token`。
- 星驰适配器测试覆盖：成功链路与写回、已签不 POST、disabled、缺会话、refresh 返回 HTML/超时/缺 access_token/会话被并发更新、GET 业务错误/缺字段/网络异常、POST 已领/业务错误/HTML/网络异常/缺 data、复查持续未落账、延迟落账成功、POST 无金额、页面级异常。
- 下线站点时同步改 `test/server.test.ts` 的站点数量、触发路由与统计缓存用例（改用 `AUTO_CHECKIN_SESSIONS_DIR` 临时目录制造会话变化），`test/runner-branches.test.ts` 的禁用/重试/skipped 用例改用现存站点；删除旧站点测试文件。

### 7. 下线站点与覆盖率棘轮

- 删站点时先写经验文档再删代码；按 `grep -i "旧站名|旧站env前缀"` 清干净引用（含注释里的举例、测试 fixture、README/DEPLOY/示例配置）。
- `coverage-baseline.json` 的键就是 `src/` 下文件名：删掉旧站条目，给新适配器加地板。注意本仓库用 Node 内置覆盖率 + tsx，**多行对象字面量/新增行的归属会漂移**：同一份代码在不同运行里可能差 0.4–2 个百分点。校准前先用 `git archive HEAD auto-checkin` 到临时目录 + junction `node_modules` 复测 HEAD，确认是真回退还是量具漂移；对结构性不可测的 CLI main 新行与量具漂移，按「钉当前量 + 在 comment 里写明原因」处理，别为了数字写假测试。
- 本地 `.env`/`config.json` 是 gitignored：下线后要删掉旧站的 enabled 项与凭据行、加上新站；`sessions/旧站` 可按需保留或删除，但绝不能提交。

## 本次落地的参考实现

- `auto-checkin/src/sites/xingchi.ts`：`authType: "oauth"`（复用人工登录会话），`page.goto` 公开 JSON 接口 → `page.evaluate` 内完成「refresh 并写回 → GET 状态 → POST 领取 → 轮询复查」→ Node 侧拼结果并截图。
- `auto-checkin/test/xingchi.test.ts`：20 个用例；`coverage-baseline.json` 中 `xingchi.ts` 地板 99.01。
- 已删除：`src/sites/vyceai.ts`、`src/sites/justwoker.ts`、`test/vyceai.test.ts`、`test/justwoker.test.ts`，以及 `authType: "password"` / `getCredentials` 凭据分支（两个现存站点都是网页会话）。
