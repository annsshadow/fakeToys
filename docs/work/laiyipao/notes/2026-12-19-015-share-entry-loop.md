# laiyipao 分享裂变玩家端入口闭环：查缺口并最小修复（t394）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t394（laiyipao miniapp 前端）
- 来源：t386（分享码/埋点服务端 `GET /share/card/:levelID`）、t387（落地页 `pages/share/share?share_code=` 解析跳关）已落地；玩家「从哪里触发生成/分享码」这一入口链路未核实。
- 合规红线（贯穿全程）：不接微信 SDK / 不读卡片参数 / 无诱导分享文案 / 无分享奖励。本任务只做「生成码 → 展示 → 复制站内落地页链接」，分享行为与渠道由玩家自行决定。
- 边界：只改 `laiyipao/miniapp/` 与本文档；不碰服务端、不碰 `.local.keys`/真值、不改 git（不 add/commit/push）。

## 1. 取证：入口页 → 端点 → 用户动作 → 落点（带 file:line）

| 环节 | 证据（file:line） | 状态 |
|---|---|---|
| 服务端生成端点 | `server/internal/httpapi/routes.go:131-133` `v1.Group("/share", requireUser)` 下 `GET /card/:levelID`；handler `server/internal/httpapi/share.go:16-26` `shareCardGet`（`Atoi(levelID)` → `Svc.GenerateShareCard` → `c.JSON(card)`）；service `server/internal/service/share.go:25-31` `ShareCard{code,level_id,title,difficulty,cover}`、:39-65 `GenerateShareCard`（关卡限 [1, TotalLevels]，密钥 env 注入，记埋点） | ✅ 端点存在 |
| 客户端解析封装 | `miniapp/src/api/client.ts:1222-1232` `ShareCard` interface + `resolveShareCard(code)` → `POST /share/resolve` | ✅ 只有解析端 |
| 客户端生成封装 | 全 miniapp grep `fetchShareCard` / `share/card` / `createShare` = **0**（修复前） | ❌ 生成端 0 封装、0 调用 |
| 现有分享动作 | `miniapp/src/utils/share.ts:32-69` `indexShare/rankShare/battleShare` 的 path 全指向 `/pages/index/index` 或 `/pages/rank/rank?type=...`，**无一带 `share_code`** | ❌ 好友侧落地页入参无任何页面产生 |
| 落地页 | `miniapp/src/pages/share/share.vue:31-66` `onLoad` 收 `?share_code=` → `parseShareLanding` → `api.resolveShareCard` → `uni.redirectTo('/pages/stage/stage?level=N')`；`pages.json:133` 注册 `pages/share/share` | ✅ 落地页就绪，等待入参 |
| 结算页 | `miniapp/src/pages/battle/battle.vue:440-470` 结算 sheet 有「查看本局战报/再来一局/下一关/返回关卡」，**无分享挑战码入口** | ❌ 玩家侧无触发点 |
| onShareAppMessage | `index.vue:738`、`rank.vue:334`、`battle.vue:1908` 三处走 utils/share.ts 纯文案，不带码、无复制动作 | ❌ 即使分享出去好友也拿不到码 |

## 2. 缺口判定（只认实证）

端到端链路确认断裂，存在两处实证缺口：

1. **生成端点存在但前端 0 调用**：`GET /share/card/:levelID` 服务端已就绪，miniapp 无封装、无调用点。
2. **入口缺失导致端到端走不通**：落地页 `share.vue` 需要 `?share_code=` 入参，但全 miniapp 无任何页面产生该参数（现有分享 path 全指向首页/排行榜且不带码），好友永远收不到可解析的分享码，t387 落地页等于空转。

判定：**有可执行缺口**，做最小闭环修复。宁缺毋滥——不追加「邀请奖励/来源归因」等未实现也不在口径内的死开关。

## 3. 口径与改动

| 文件 | 内容 |
|---|---|
| `src/api/client.ts` | 在 `resolveShareCard` 后新增 `fetchShareCard(levelID: number): Promise<ShareCard>` → `request('/share/card/${levelID}')`；补 `client.test.ts` URL 断言（`GET /share/card/7`） |
| `src/pages/share/shareInvite.ts`（新） | 纯函数：`extractShareCode(card)` 校验形状（与 `shareLanding.ts` 同一正则）取合法码，非法/空响应返回 null；`buildShareInviteUrl(code)` 唯一拼接点 → `/pages/share/share?share_code=<code>`；`SHARE_LANDING_PATH` 常量 |
| `src/pages/share/ShareChallengeCard.vue`（新） | 结算页入口组件：点「分享此关给好友」→ `fetchShareCard(levelId)` → 校验 → 展示码 + 「复制分享链接」按钮（`uni.setClipboardData`，含 success/fail 双回调）→ 好友打开落地页解析跳关；400/500 统一可读提示「分享码生成失败，请重试」，网络异常单独提示；`busy` 防重复点击；A11y（role/tabindex/aria-label/@keydown.enter） |
| `src/pages/battle/battle.vue` | import `ShareChallengeCard`；结算 sheet 在「再来一局」后挂 `<ShareChallengeCard v-if="!settleFailed" :level-id="levelId" />`（只在成功结算给入口——失败局无可分享战绩）；旧代码无此挂载 → 契约红 |

**为什么放结算页而非选关页/赛季横幅**：刚打完一关是「分享此关挑战好友」语义最自然的时点，且 `levelId` 在结算页已是现成响应式变量（`battle.vue:805`），改动面最小（一行挂载 + import）。**为什么用独立组件而非内联**：可独立证伪、避开 battle.vue 巨型 mock，且组件只依赖 client 的 `fetchShareCard`。

**合规**：组件不含任何微信 SDK / 卡片参数 / 邀请奖励 / 分享奖励 / 诱导文案（契约测试第 3 条正则守卫 `wx.|onShareAppMessage|邀请奖励|分享得|分享奖励` 为零命中）；只生成码 + 复制站内路径。

## 4. SQL / EXPLAIN

本任务 in-scope 仅 `miniapp/`，无数据库访问、无 SQL，故无 EXPLAIN 项。服务端生成端点 SQL 属 t386（已 committed），不在本任务改动范围。

## 5. 测试：RED → GREEN 原文

**RED（组件尚不存在）**：`npx vitest run src/pages/share/ShareChallengeCard.test.ts src/pages/share/shareInvite.test.ts`

```
 ✓ src/pages/share/shareInvite.test.ts (4 tests) 4ms
 ❯ src/pages/share/ShareChallengeCard.test.ts (0 test)

 Failed Suites  1
 FAIL  src/pages/share/ShareChallengeCard.test.ts
Error: Failed to resolve import "./ShareChallengeCard.vue" from
  "src/pages/share/ShareChallengeCard.test.ts". Does the file exist?

 Test Files  1 failed | 1 passed (2)
      Tests  4 passed (4)
EXIT=1
```

**GREEN（实现后）**：同命令重跑

```
 ✓ src/pages/share/shareInvite.test.ts (4 tests) 3ms
 ✓ src/pages/share/ShareChallengeCard.test.ts (5 tests) 30ms

 Test Files  2 passed (2)
      Tests  9 passed (9)
EXIT=0
```

**全定向 + 契约 + API 回归**（4 文件）：

```
 ✓ src/pages/share/t394ShareEntry.contract.test.ts (3 tests) 3ms
 ✓ src/api/client.test.ts (77 tests) 39ms
 ✓ src/pages/share/shareInvite.test.ts (4 tests) 3ms
 ✓ src/pages/share/ShareChallengeCard.test.ts (5 tests) 32ms

 Test Files  4 passed (4)
      Tests  89 passed (89)
EXIT=0
```

组件测试覆盖：合法码生成并展示 + 服务端 400 可读提示 + 500 可读提示 + 防重复点击 + 复制写剪贴板含 `share_code`；纯函数测试覆盖：合法码透传 / 畸形拒绝 / 空响应拒绝 / URL 拼接；契约测试覆盖：结算页挂载 + 成功结算才显示 + 端点封装存在 + 合规守卫。

## 6. 门禁输出（命令 + 退出码）

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run src/pages/share/ShareChallengeCard.test.ts src/pages/share/shareInvite.test.ts`（RED，组件缺失） | 1 | 预期红：import 失败 |
| `npx vitest run ...`（GREEN，4 定向文件） | 0 | 89 passed |
| `npx vue-tsc --noEmit`（type-check） | 0 | 无输出 |
| `npx tsc -p tsconfig.vitest.json --noEmit`（type-check:test） | 0 | 无输出 |
| `npm test`（全量） | 0 | Test Files 295 passed | 1 skipped (296)；Tests 2612 passed | 2 skipped (2614)，Duration 23.20s |

说明：`type-check` 首轮报 3 条 TS2339（测试里给共享 `uni-mock` 动态加 `setClipboardData`），已用类型断言 `as unknown as Record<string, unknown>` 修正，不动共享 mock 以免影响其它测试类型；重跑退出 0。

## 7. 遗留 / 未验证

- 真机 H5 剪贴板行为未做端到端真机验证（无设备/无浏览器自动化环境）；组件测试已断言写入内容与双回调，逻辑层闭环成立。
- 分享出去的链接为站内相对路径 `/pages/share/share?share_code=<code>`，实际分发渠道（复制后贴到会话/IM）由玩家自行决定；本任务按合规口径不接任何平台分享 SDK。
- 服务端 `GenerateShareCard` 的埋点、签名密钥配置属 t386，未改动、未重验。
