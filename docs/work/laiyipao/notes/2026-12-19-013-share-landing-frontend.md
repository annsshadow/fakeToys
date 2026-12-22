# laiyipao 分享码落地页前端最小闭环（接 t386 的 POST /share/resolve）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t387（laiyipao miniapp 前端）
- 来源：t386 note `2026-12-19-012-share-minimal.md:127` 明确「落地页前端：本任务 in-scope 仅 server；POST /share/resolve 端点已就绪，前端接入另开任务」。本任务补上这一真实闭环缺口。
- 合规红线（贯穿全程）：不接微信 SDK / 不读 onShareAppMessage 卡片参数 / 无诱导分享文案 / 无分享奖励。本页只做「解析已生成的分享码 → 跳到目标关卡」。

## 1. 取证（动手前，带 file:line）

### 1.1 服务端请求/响应形状（只读，未改 server）
- 路由：`internal/httpapi/routes.go` 的 `v1.Group("/share", requireUser)` 下 `POST /resolve`（t386 建立），挂 `requireUser` —— 解析者身份只从令牌取。
- 请求体：`internal/httpapi/share.go:30-42` `shareResolvePost` 的 `struct{ Code string \`json:"code"\` }`，即 `{ "code": "<分享码>" }`；非法 JSON → 400 CodeBadJSON。
- 响应体：`internal/service/share.go:71-97` `ResolveShareCard` 返回 `ShareCard`（定义于 :25-31），字段 `code` / `level_id` / `title` / `difficulty` / `cover`（snake_case）。无效/篡改码统一 `ErrBadInput` → 400，不泄漏内部信息。
- 分享码形状：`internal/domain/share.go:50-66` 编码为 `base64url(payload) + "." + base64url(HMAC-SHA256)`；`splitShareCode`（:103-113）只接受「恰好一段 '.'、两段非空」。前端形状校验据此对齐，真实验签仍在服务端。
- 目标关卡页：`src/pages/stage/stage.vue:826-833` 的 `onLoad(query)` 读 `query.level`，入口 URL 惯例见 `src/pages/index/index.vue:705` → `/pages/stage/stage?level=<id>`。服务端返回的 `level_id` 是唯一可信关卡来源，前端不自行解码 payload 猜关。

### 1.2 miniapp API 封装与页面入口
- API 封装惯例：`src/api/client.ts:407` `request<T>(path, opts)` 统一封装；POST 形如 :1188 `redeem(code)` → `request<any>('/redeem', { method: 'POST', body: { code } })`。`ApiError`（:205-214）带 `status/code/message`，401 自动刷新重试，网络失败 `ApiError(0,'network_error',...)`。
- 页面入口惯例：`onLoad(query)` 取 query（如 `src/pages/verify/verify.vue:267-276`、`src/pages/stage/stage.vue:826`），跳关 `uni.navigateTo/redirectTo`，提示 `uni.showToast({ title, icon: 'none' })`。页面须在 `src/pages.json` 注册。
- 登录态：`POST /share/resolve` 需令牌；`store.login()`（`src/store/game.ts:344-388`）有可用令牌则复用、否则走游客通道，落地页在解析前确保登录态。

### 1.3 为什么选「独立 pages/share 落地页」而非 App.vue onLaunch（可证伪，非猜）
- 取证：`src/App.vue:5-8` onLaunch 只打平台日志，无 query/scene 解析。冷启动绝大多数不带分享码。
- 决策：若在 onLaunch 做解析，每次正常启动都会对「无分享码」给出提示/分支，属明显错误行为；落地页作为独立页面，分享链接直接指向 `pages/share/share?share_code=...`，只有真正从分享码进入才走解析。H5 端（client.ts:6 注释：小程序端已于 2026-11-14 移除）分享链接携带 query，故入参取 `onLoad` 的 `query.share_code`，不接微信 scene / SDK（也契合合规红线）。

## 2. 口径与改动

| 文件 | 内容 |
|---|---|
| `src/pages/share/shareLanding.ts`（新） | 纯函数 `parseShareLanding(query)`：`ok` / `missing`（无分享码）/ `invalid`（无效分享码）；形状正则 `^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$` 与 server `splitShareCode` 对齐，只定性不验签。 |
| `src/pages/share/share.vue`（新） | 落地页：onLoad 取 query → 解析 → 确保登录 → `resolveShareCard` → 成功 `uni.redirectTo('/pages/stage/stage?level=<level_id>')`；缺码/畸形码 400/网络失败分别 showToast，不静默失败、不跳错关。 |
| `src/pages/share/shareLanding.test.ts`（新） | 纯函数 3 条：成功/缺码/畸形码定性。 |
| `src/pages/share/share.test.ts`（新） | 闭环 4 条：成功跳关 / 服务端 400 提示 / 缺码提示 / 网络失败提示。 |
| `src/api/client.ts` | 新增 `ShareCard` 接口 + `resolveShareCard(code)`（`request<ShareCard>('/share/resolve', { method: 'POST', body: { code } })`），对齐 server 请求/响应形状。 |
| `src/pages.json` | 注册 `pages/share/share`（navigationBarTitleText「分享落地」）。 |
| `src/test/uni-mock.ts` | 补 `redirectTo: vi.fn()` 桩（真实 uni 有该 API，`battle.vue:1684` 已在用，此前 mock 漏建，导致跳转断言不可测）。 |

**口径要点**：
1. 前端只做**形状定性**，不解码/不验签 HMAC —— 提前拦畸形码只为可读提示 + 省一次注定 400 的请求；签名有效性以服务端 `POST /share/resolve` 为准。
2. 跳转目标只用服务端返回的 `level_id`（`share.vue`：绝不从前端 payload 猜关），防跳错关。
3. 400（无效/篡改码）文案「无效分享码」；网络/其它错误「网络异常，请稍后重试」；缺码「无分享码」；三类均 `uni.showToast({ icon: 'none' })`，不静默。
4. 用 `redirectTo` 而非 `navigateTo`：落地页是一次性中转，替换当前页避免页面栈堆积（与 `battle.vue:1680-1684` 重开战斗同语义）。

## 3. RED → GREEN 实证（原文摘录）

### 3.1 RED：旧代码无解析/无落地页，新增测试必红
先写两个测试文件、尚未建 `shareLanding.ts` / `share.vue` 时执行
`npm test -- src/pages/share/shareLanding.test.ts src/pages/share/share.test.ts`：

```
 FAIL  src/pages/share/share.test.ts [ src/pages/share/share.test.ts ]
Error: Failed to resolve import "./share.vue" from "src/pages/share/share.test.ts". Does the file exist?
 FAIL  src/pages/share/shareLanding.test.ts [ src/pages/share/shareLanding.test.ts ]
Error: Cannot find module './shareLanding' imported from .../shareLanding.test.ts
 Test Files  2 failed (2)
      Tests  no tests
[exit code: 1]
```

### 3.2 逻辑层变异 RED：移除跳转行，成功用例精确变红
实现 GREEN 后，临时注释掉 `share.vue` 的 `uni.redirectTo(...)` 一行再跑
`npm test -- src/pages/share/share.test.ts`：

```
 ❯ src/pages/share/share.test.ts (4 tests | 1 failed)
   × 成功解析 → 跳到返回 level_id 对应关卡 17ms
   ✓ 服务端 400（无效/篡改码）→ 可读提示，不跳转
   ✓ 缺码 → 「无分享码」提示，不请求、不跳转
   ✓ 网络失败 → 可读提示，不跳转、不抛未捕获异常
 FAIL ... > 成功解析 → 跳到返回 level_id 对应关卡
AssertionError: expected "vi.fn()" to be called with arguments: [ Array(1) ]
Number of calls: 0
 ❯ src/pages/share/share.test.ts:78:32
[exit code: 1]
```

证明测试真实绑定「跳到正确关卡」逻辑，而非恒绿。随即恢复该行。

### 3.3 GREEN：恢复实现后 7 条全绿
```
 ✓ src/pages/share/shareLanding.test.ts (3 tests)
 ✓ src/pages/share/share.test.ts (4 tests)
 Test Files  2 passed (2)
      Tests  7 passed (7)
```

## 4. 门禁表

| 门禁 | 命令 | 结果 |
|---|---|---|
| 全量单测 | `cd laiyipao/miniapp && npm test` | EXIT=0；291 passed / 1 skipped（292 文件），2592 passed / 2 skipped（i6.e2e 既有跳过） |
| 类型检查（应用） | `cd laiyipao/miniapp && npm run type-check` | EXIT=0 |
| 类型检查（测试） | `cd laiyipao/miniapp && npm run type-check:test` | EXIT=0 |
| 文档完整性 | `node scripts/check-docs-integrity.mjs` | EXIT=0；63 份 solutions 全有 module 字段、校验 67 module 路径 / 51 正文路径 / 18 互链，失效 0；tracked 6901 文件、.tmp-* 0；规模指标 5 项 |

## 5. 未做部分与理由

- **不接微信 SDK / scene / onShareAppMessage 卡片参数**：小程序端已于 2026-11-14 移除（client.ts:6），H5 分享链接携带 query；且 t386 划定的合规红线明确不接外部平台能力。
- **不做微信分享按钮/诱导文案/分享奖励**：合规红线，且 t386 note 已论证分享码是纯服务端确定性数据、无奖励路径；本页只做落地解析。
- **不在 App.vue onLaunch 解析**：见 §1.3，避免每次冷启动误触「无分享码」分支。
- **不验签**：前端无密钥（密钥 env 注入仅服务端持有，见 012 note §1.2），验签是 `POST /share/resolve` 的职责；前端只做形状定性。
- **未改 server 端 t386 任何文件**：本任务 in-scope 仅 `miniapp/src/**` 与本 note；server 取证全程只读。
- **未 commit/push，未碰真值文件**（`.local.keys` / `*.env`）。
