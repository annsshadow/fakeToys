# t979 miniapp 其余静默失败复审（catch 分支清单）

- Task: `t979`（attempt 2 `8defd244-371c-42d9-a423-f58abfc12deb`）
- 项目: `laiyipao/miniapp`
- 判据: 失败后**无任何用户可见提示**（静默）或**把失败当成功渲染** → 候选；一次性语义（`share` 落地页 `handled`）保持不变。
- 取证方式: 对 `src` 下全部非测试 `.vue`/`.ts` 的每个 `catch` 打印后 3 行逐条判定。

## 结论

| 处置 | 数量 | 说明 |
| --- | --- | --- |
| 已修 | 6 处 | 5 处同一冷启动配置 catch（enemies/gems/skills/skins/equipment）+ me 战报详情 |
| 已处理（有可见提示或原因） | 多数 | 见下表 |
| 有意静默（有注释/辅助信息） | 多数 | 见下表 |
| 低风险未修 | 2 处 | `battles.vue:917` 详情失败无文案（保留展开态可再点）、`store/game.ts:561` 刷新玩家信息仅 console.warn（保留旧数据） |

## 逐文件判定表（file:line → 提示 / 原因 / 可重试 → 判定）

### api / audio / utils / store / render（基础设施）

| 位置 | 可见提示 | 记录原因 | 可重试 | 判定 |
| --- | --- | --- | --- | --- |
| `api/client.ts:308,316,324,757` | 否 | 注释/返回值 | — | 有意（storage 不可用退化内存；读缓存失败返回 null） |
| `api/client.ts:403` | 否 | 注释 | 重新登录 | 有意（登出时网络不通仍本地清令牌） |
| `api/client.ts:521` | 跳登录页 | 注释 | 是 | 已处理（401 刷新失败 → `notifyAuthFailure`） |
| `api/client.ts:579` | 否 | — | 是 | 有意（刷新失败即清令牌） |
| `audio/sfx.ts:103,135,161,180,214,235` | 否 | 注释 | — | 有意（无声降级，不影响战斗） |
| `utils/labels.ts:184` | 否 | 返回 `''` | — | 有意 |
| `utils/statusBar.ts:35,65` | 否 | 兜底值 | — | 有意 |
| `utils/telemetry.ts:119,127,145,159` | 否 | 注释 | 否 | 有意（埋点失败不得阻断主流程） |
| `render/canvas.ts:192` | 否 | 注释 | — | 有意（渲染加速降级） |
| `store/game.ts:50,61,240,575` | 否 | 注释/兜底 | — | 有意（缓存/存储/状态栏） |
| `store/game.ts:207,219` | 否（console.warn） | 是 | 调用方可 rethrow | 已记录（R291 语义） |
| `store/game.ts:372` | 跳登录页 | 注释 | 是 | 已处理（游客建号被拒） |
| `store/game.ts:410` | `loginError` | 是 | 是 | 已处理 |
| `store/game.ts:561` | 否（console.warn） | 是 | onShow 再拉 | 低风险未修（保留旧数据） |
| `store/game.ts:601,621` | 否（console.warn） | 是 | 是 | 已记录（回退本地值 / 返回 false） |
| `components/Icon.vue:172`、`DefIcon.vue:143` | 否 | 注释 | — | 有意（取不到宽度按 375 兜底） |
| `components/share/ShareChallengeCard.vue:68` | `tip` 文案 | 是 | 是 | 已处理 |
| `game/replay.ts:343` | 返回带原因的空回放 | 是 | — | 已处理 |
| `pages/_shared/r10GemGain.ts:56`、`r14AdviceAction.ts:129`、`r6Recommendation.ts:163`、`r7GameplayCausal.ts:74` | 否 | 返回值 | — | 有意（页面诚实空态） |
| `pages/_shared/r7ImpactApply.ts:159`、`r14AdviceAction.ts:170` | 返回 `error` 字段并上屏 | 是 | 是 | 已处理 |

### pages

| 位置 | 可见提示 | 记录原因 | 可重试 | 判定 |
| --- | --- | --- | --- | --- |
| `bag/bag.vue:693,721,741` | `equipError` | 是 | 是 | 已处理 |
| `bag/bag.vue:847,1311` | 加载错误 + 重试 | 是 | 是 | 已处理 |
| `bag/bag.vue:877,926,950,1113,1153,1333,1348,1362,1396` | toast | 是 | 是 | 已处理 |
| `bag/bag.vue:923,947` | 否 | 注释 | — | 有意（本地缓存写失败） |
| `battle/battle.vue:636,707,752,987,1006,1015,1032,1052` | 否 | 注释/返回值 | — | 有意（设置、快照、存储） |
| `battle/battle.vue:1669,1992` | `startError` / toast | 是 | 是 | 已处理 |
| `battle/battle.vue:1739,1791` | 结算面板/兜底战报 | 是 | 是（同 token 重报） | 已处理（t500/t504） |
| `battles/battles.vue:496,879,1006,1056` | 错误上屏 / toast / `r20Error` 空态 | 是 | 是 | 已处理 |
| `battles/battles.vue:549` | 否 | 辅助 | — | 有意 |
| `battles/battles.vue:917` | 否 | 注释（保留展开态） | 再点一次 | 低风险未修 |
| `equipment/equipment.vue:588` | `r7ApplyError` | 是 | 是 | 已处理 |
| `equipment/equipment.vue:610` | 否 | 否 | 下次 onShow | **本次修复**（toast） |
| `index/index.vue:421` | 错误卡 + 重试 | 是 | 是 | 已处理（t963） |
| `me/me.vue:775,909,919,1000,1012,1073,1109,1121,1143` | 见下 | 注释 | 部分 | 辅助静默保留；**1073 本次修复** |
| `me/me.vue:1073` | 否 → **toast** | 否 → 是 | 是 | **本次修复**（战报详情） |
| `me/me.vue:1193,1250,1307,1417,1454,1485,1510,1554,1581,1689` | 表单错误 / toast / `loadError` / `lastChallenge.error`（模板 :363-367） | 是 | 是 | 已处理 |
| `reactions/reactions.vue:509` | 诚实空态 | 注释 | — | 有意 |
| `reactions/reactions.vue:651` | `r14ApplyError` | 是 | 是 | 已处理 |
| `stage/stage.vue:689,842,860,895,901` | 否 | 注释 | 页面重进 | 有意（辅助信息 / 导航锁复位） |

### subPackages

| 位置 | 可见提示 | 记录原因 | 可重试 | 判定 |
| --- | --- | --- | --- | --- |
| `announcements/announcements.vue:233` | `loadFailed` + 重试（t971） | 是 | 是 | 已处理 |
| `enemies/enemies.vue:336` | 否 | 否 | 下次 onShow | **本次修复**（toast） |
| `gems/gems.vue:201` | 否 | 兜底解析 | — | 有意 |
| `gems/gems.vue:338` | 否 | 注释（辅助） | — | 有意 |
| `gems/gems.vue:356` | 否 | 否 | 下次 onShow | **本次修复**（toast） |
| `skills/skills.vue:729` | 否 | 否 | 下次 onShow | **本次修复**（toast） |
| `skins/skins.vue:317` | 否 | 否 | 下次 onShow | **本次修复**（toast） |
| `mail/mail.vue:55` | `claimErrors` | 是 | 是 | 已处理 |
| `mail/mail.vue:71` | `loadFailed` + 重试（t971） | 是 | 是 | 已处理 |
| `mastery/mastery.vue:340,354,390` | toast | 是 | 是 | 已处理 |
| `rank/rank.vue:310` | 否 | 辅助（列表本体仍展示） | — | 有意 |
| `rank/rank.vue:315` | 错误卡 + 重试 | 是 | 是 | 已处理（t614） |
| `signin/signin.vue:328,341,387` | 否 | 注释（辅助） | — | 有意 |
| `signin/signin.vue:400,459,525,540` | `offlineMsg` / toast / `redeemMsg` | 是 | 是 | 已处理 |
| `signin/signin.vue:497` | toast | 是（注释：失败不得伪装成「已完成」） | 是 | 已处理 |
| `shop/shop.vue:229` | `walletError` + 重试（t975） | 是 | 是 | 已处理 |
| `shop/shop.vue:463` | 失败行红闪 + toast | 是 | 是 | 已处理 |
| `verify/verify.vue:478,499,530` | `errMsg` | 是 | 是 | 已处理 |
| `share/share.vue:70` | tip + toast | 是 | 一次性（`handled`） | 有意保持（不做重试） |

## 修复

1. `src/subPackages/extra/pages/enemies/enemies.vue`、`gems.vue`、`skills.vue`、`skins.vue`、`src/pages/equipment/equipment.vue`：冷启动 `store.loadConfig()` 失败时 `uni.showToast({ title: '配置加载失败，请稍后重试', icon: 'none' })` 再 `return`。`pageLoaded` 不置真，下次 `onShow` 仍会重试（`loadInflight` 在 finally 清空）。
2. `src/pages/me/me.vue` `toggleBattleDetail()`：请求失败（且序号未过期）时除清空详情外，`uni.showToast({ title: '战报详情加载失败，请重试', icon: 'none' })`。

## 测试与反证

- `src/subPackages/extra/pages/enemies/enemies_fresh_load.test.ts` 新增「拉 /config 失败：给出可读提示（不静默吞掉）」：修前 `AssertionError: … expected "vi.fn()" to be called with arguments … Number of calls: 0`；修后 2 passed。
- `src/pages/me/me_battle_detail_race.test.ts` 新增「详情请求失败：给出可读提示（不静默吞掉）」：修前同样 0 次调用；修后 2 passed。
- 注入反证 ①（enemies）：去掉 toast → 新用例红（`Number of calls: 0`）；还原后 `enemies.vue` SHA256 `A96095124AD4372751012461DFA293BB55AA15A34025F35ED8F4353D508931A9` 前后一致。
- 注入反证 ②（me）：去掉 toast → 新用例红；还原后 `me.vue` SHA256 `3A6988021BEEF9A1BC738F8D4F309492033C629351BBC5CB143073A5FBEC0437` 前后一致。

## 门禁

- `npm run type-check` → EXIT 0
- `npm run type-check:test` → EXIT 0
- 定向 `npx vitest run enemies_fresh_load me_battle_detail_race` → 2 files / 4 passed
- `node scripts/check-docs-integrity.mjs` → 见运行结果（本 note 已纳入）

## 剩余候选（未修，理由）

- `battles/battles.vue:917`：详情加载失败保留展开态、可再次点击重试，但没有文案；建议后续加一行 inline 提示。
- `store/game.ts:561`：`refreshProfile` 失败仅 console.warn，页面继续展示旧数据；弱网下用户可能看到过期余额/名称，建议后续在钱包条统一提示（t975 已覆盖商店钱包）。
- `stage/stage.vue:901`：个人卡点教练失败落空态；属辅助诊断，保持。
