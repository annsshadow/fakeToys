# laiyipao 结算页 → 终局与日常 → 邮件领取 可达性缺口修复（t396）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t396（laiyipao miniapp 前端）
- 来源：t386/t387（分享裂变闭环）、t369/t389（赛季前后端）、t394（分享入口闭环）均已落地；玩家「打完一关后如何到达终局/邮件领取补给」这一链路未核实。
- 边界：只改 `laiyipao/miniapp/` 与本文档；不碰服务端、不碰 `.local.keys`/真值、不改 git（不 add/commit/push）。
- 方法：先全量只读取证 → 只认实证缺口 → 宁缺毋滥（入口已完整则如实报无缺口）——本任务确认一处真实缺口并做最小修复。

## 1. 取证：可达性链路（带 file:line）

| 环节 | 证据（file:line） | 状态 |
|---|---|---|
| e2e 声明流程 | `miniapp/e2e/critical-flow.spec.ts:13` 流程名「登录 → 关卡 → 战斗 → 结算 → 终局 → 邮件领取」；:24 `page.goto('/#/pages/endgame/endgame')` **直接跳**——非业务入口 | ⚠️ 仅测试直达 |
| 邮件奖励（服务端真实现） | `server/internal/service/mail.go:84` periodicMailTemplates、:89-111 `ensurePeriodicMails` 在 `ListMails` 时按 Asia/Shanghai 自然日/周幂等补每日补给+周常宝箱、:159-210 `ClaimMail` 原子领取 + `grantWallet(mail_claim)` 入账；`mail_db_test.go:12-52` 带库守卫 | ✅ 奖励真实可领 |
| 邮件页 | `miniapp/src/pages/mail/mail.vue` 存在；`pages.json:127` 注册 `pages/endgame/endgame` | ✅ 页面就绪 |
| 终局页 | `miniapp/src/pages/endgame/endgame.vue`（35 行）：:8 `go('/pages/signin/signin')`、:13 `go('/pages/mail/mail')`、:26-28 `track('page_view')` | ✅ 枢纽页就绪 |
| 业务代码引用 | 全量 `.vue` grep：`pages/mail/mail` **只** 出现在 `endgame.vue:13`；`pages/endgame/endgame` 在业务代码 **0 引用**（仅 e2e 直跳 + 契约测试） | ❌ 玩家无从到达 |
| 首页菜单 | `index.vue:442-456` playMenus 9 项（关卡/背包/商城/专精/签到/战报/排行/验真/我的）、:462-469 codexMenus 6 项；无 endgame、无 mail | ❌ 首页无入口 |
| 契约限制 | `src/test/mail_closure_feature.test.ts:10-19`「注册终局与邮件页，且不改首页既有菜单」，:18 明确 `index.vue` 不含 mail 路径 | ⛔ 不能往首页加 mail 入口 |
| 结算页 | `battle.vue:440-474` 结算 sheet 有查看战报/再来一局/分享/下一关/返回关卡，**无通往 endgame 的入口** | ❌ 唯一可补的实证缺口 |

交叉印证：服务端有玩家确可领取的周期补给，但客户端能进 mail 的只有 endgame 页，而 endgame 在业务代码 0 引用、只能靠 e2e 直跳——**端到端断裂**。

## 2. 缺口判定（只认实证）

判定：**一处可执行缺口**——结算页缺少通往「终局与日常」的入口，导致 endgame→mail 的补给奖励链路玩家实际不可达。

不凑数项（均已排除，非缺口）：
- 服务端 4 个端点 + 客户端封装对账干净；`client.ts` 4 个零调用导出是 auth 原语（`clearTokens/getGuestToken/getToken/setGuestToken`，`logout` 内部使用），非死代码。
- 首页菜单 / a11y 守卫 / share 闭环 / 赛季入口均由既有测试覆盖且本任务未触碰。
- 不往首页加 mail 入口（`mail_closure_feature.test.ts:18` 契约禁止）；只在结算页补入口，不违反任何既有守卫。

## 3. 口径与改动

| 文件 | 内容 |
|---|---|
| `src/pages/battle/battle.vue` | 结算 sheet 在「下一关」与「返回关卡」之间插入 `<view v-if="!settleFailed" class="btn" @click="goEndgame()">终局与日常 →</view>`（只挂成功结算——失败局无可领奖励）；新增 `function goEndgame() { uni.navigateTo({ url: '/pages/endgame/endgame' }) }`（navigateTo 保留战斗页栈，「返回关卡」仍可回选关）。附 t396 注释说明为何不碰首页菜单。 |
| `src/test/battle_endgame_entry_feature.test.ts`（新） | 3 条可证伪源码扫描守卫：① 结算面板有通往 endgame 的入口且只挂成功结算（定位 `@click="goEndgame()"` 取 ±200 字符窗口，断言含「终局与日常」与 `v-if="!settleFailed"`）；② endgame.vue 有 mail 入口；③ pages.json 注册两页。 |

**为什么放结算页**：刚打完一关是「查看终局/领取补给」语义最自然的时点，`levelId`/`settleFailed` 在结算页已是现成响应式变量，改动面最小（一处模板挂载 + 一个导航函数）。**为什么用 navigateTo**：保留战斗页栈，玩家从终局页返回仍可回到结算/选关，不破坏既有 `backToStage`（`uni.navigateBack()`）语义。

## 4. SQL / EXPLAIN

本任务 in-scope 仅 `miniapp/`，无数据库访问、无 SQL，故无 EXPLAIN 项。服务端邮件幂等发放逻辑属既有实现（t 之前已 committed），本任务未改动、未重验。

## 5. 测试：RED → GREEN 原文

新增守卫 `src/test/battle_endgame_entry_feature.test.ts`，先在未修复的源码上跑出 RED，再修复跑出 GREEN。

**RED（修复前）**：

```
 FAIL  src/test/battle_endgame_entry_feature.test.ts > 结算 → 终局与日常 → 邮件领取 可达性守卫 > battle.vue 结算面板必须提供通往 endgame 的入口，且只挂成功结算
AssertionError: expected '...' to contain '终局与日常'
 Test Files  1 failed (1)
      Tests  1 failed | 2 passed (3)
EXIT=1
```

（另 2 条 passed：endgame→mail 链路、pages.json 注册——证明这两段完好，唯一缺口就是结算页入口。）

**GREEN（修复后）**：同命令重跑

```
 ✓ src/test/battle_endgame_entry_feature.test.ts (3 tests) 5ms
 Test Files  1 passed (1)
      Tests  3 passed (3)
EXIT=0
```

注：RED 首轮因「单行同时含 @click 与文案」断言方式不当得到 `expected undefined to be defined`，已改为定位 `@click` 取上下文窗口断言（模板里 @click / v-if / 文案分属多行），修正断言后重跑得到上面正确的 RED。

## 6. 门禁输出（命令 + 退出码）

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run --config vitest.config.ts src/test/battle_endgame_entry_feature.test.ts`（RED，修复前） | 1 | 1 failed | 2 passed（预期红） |
| 同上（GREEN，修复后） | 0 | 3 passed |
| `npm run type-check`（vue-tsc --noEmit） | 0 | 无输出 |
| `npm run type-check:test`（tsc -p tsconfig.vitest.json --noEmit） | 0 | 无输出 |
| 相关既有测试（mail_closure / battle_result_report_link / battle_retry / battle_copy_hash） | 0 | 4 files / 10 tests passed |
| `npm test`（全量） | 0 | Test Files 296 passed | 1 skipped (297)；Tests 2615 passed | 2 skipped (2617)，Duration 34.43s |

## 7. 遗留 / 未验证

- 真机端到端「结算 → 终局 → 邮件领取」未在设备/浏览器自动化环境验证；e2e `critical-flow.spec.ts` 仍用 `page.goto` 直达 endgame，本任务只补业务入口、未改 e2e（如需可另开任务把 e2e 改成从结算页点击入口走通）。
- 服务端邮件幂等发放、ClaimMail 入账属既有实现，未改动、未重验。
- 未改 git（不 add/commit/push）；工作树中其它并行任务改动不在本任务范围。
