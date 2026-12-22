# miniapp 第四轮真实游玩路径排查与修复（t100）

日期：2026-12-22
任务：t100，attempt `1107621d-44ab-4a4a-a1b2-416ac870c1a4`
范围：仅 `laiyipao/`（本轮改动只在 `laiyipao/miniapp`）

## 去重

已审并避开：t5 全量盘点、t6/t8 battles 详情、t44 R3 空态与专精重铸、t61 排行榜、
admin 五轮（t13/t47/t54/t64/t88）、server 重排与幂等（t68/t82/t92）。
同仓库既有 miniapp 审计：t963（四态）、t971（邮件/公告/商城重试）、t975（商城钱包失败可见）、
t979（其余静默 catch）、R135/R142（购买幂等键）、t601（分享/乱序）。本轮只找它们没覆盖的真实游玩断点。

## 证据口径（不把「页面可访问」当通过）

- 前端：`laiyipao/miniapp` vitest（jsdom + uni mock）+ vue-tsc/tsc + `uni build` H5 构建。
- 服务端/DB：共享 PostgreSQL（Docker 容器 `lai-t61-pg`，127.0.0.1:55470）上真实跑
  `internal/httpapi` 的 R135 购买幂等 E2E（真实 HTTP handler + 真库，断言钱包、幂等记录、重放头）。
- **未做**：浏览器点击流。miniapp 没有 Playwright 依赖（`e2e/critical-flow.spec.ts` 自述本地未真实跑过），
  本轮不新装依赖，因此不声称做过浏览器级操作；结论均来自可执行测试或真库断言。

## 六条路径的覆盖与结论

| 路径 | 入口/页面 | 证据 | 结论 |
| --- | --- | --- | --- |
| 登录/新手引导 | `pages/login/login.vue`、`pages/index/index.vue`、`store/game.ts` | `login.vue` 的 `submitting` 防重入、空字段提示；`store/game.ts:396-415` `loginWithPassword` 全 catch → `loginError`；游客建号 403 `login_required` → `store/game.ts:379-383` 跳登录页；首页公告 `annInflight` 去重 + 错误卡重试（t963） | 无新缺陷 |
| 商店购买 | `subPackages/extra/pages/shop/shop.vue`、`api/client.ts` `buyItem` | `shop.vue:430-448` 弹窗前 `buyingId` 守卫；`:411-417` 购买后钱包与全局余额同刷；R135 E2E 6 条真库全过；`shop_buy_modal_guard`/`shop_wallet_retry`/`shop_load_retry` | **真缺陷：断网/5xx 后手动重试换新幂等键 → 服务端按第二笔成交**（已修） |
| 背包使用 | `pages/bag/bag.vue` | `bag_upgrade_double_click`、`bag_wash_crosswrite_inflight`、`bag_gear_crosswrite_inflight`、`bag_preset_inflight`、`bag_apply_preset_sync`、`bag_equip_sync`、`bag_synthesize_slot_sync`、`bag_gems_load_error`、`bag_presets_load_error` | 同一缺陷类（洗练/升级/熔炼键生命周期）随本轮修复覆盖；页面本身无新缺陷 |
| 对战结算与奖励领取 | `pages/battle/battle.vue`、`subPackages/extra/pages/mail/mail.vue` | 结算单飞 + 自动退避一次 + 「重试上报」复用同一 battleId（`battle_retry_feature`、`battle_settle_battleid_contract`）；429 倒计时；邮件 `mail_claim_guard`、`mail_closure_feature` | 无新缺陷 |
| 社交/好友/消息 | 页面清单：`mail`、`announcements`、`share`（无好友页） | `mail_load_retry`、`announcements_month_group`、分享落地页 `handled` 一次性语义（t975 已论证不加重试） | **产品缺口**：miniapp 没有好友/私信功能，不是本轮可闭环的 bug |
| 个人资料与设置 | `pages/me/me.vue` | 改密码/升级账号/昵称均有在途守卫与成败文案（`me.vue:1175-1313`）；退出登录本地必清、服务端未通知时如实弹窗（`me.vue:1331-1370`，t979 已核 `logout` 不抛）；`me.test.ts` | 无新缺陷 |
| 分包加载失败与弱网 | `api/client.ts`、`pages.json` `preloadRule` | 20s 超时、断网 `ApiError(0,'network_error')`、401 单飞刷新后重试一次、`Retry-After` 解析；`subpackage_batch2_closure` | **遗留**：H5 分包 chunk 动态加载失败没有页内兜底（uni-app 默认报错），本轮不动 |

## 真缺陷与修法

### 现象与复现

1. 商城买一件商品时断网/超时（`uni.request` fail → status 0）或服务端 5xx；
2. 此时请求**可能已在服务端成交**，只是响应没回来；
3. 玩家再点同一件「购买」→ 修复前 `buyItem` 每次调用都 `newIdempotencyKey('buy')` → 新键；
4. 服务端把新键当新请求，再扣一次资产（R135 契约：不同键就是两笔合法购买）。

洗练（`washGem`）、技能升级（`upgradeSkill`）、熔炼（`synthesizeSkills`）是同一模式。

### 证据

- 修前新增客户端用例 5 failed：同一商品/宝石/技能/材料对在断网或 503 后重试，`Idempotency-Key` 变了。
- 真库反证：`TestE2EDoubleSubmitShopBuyDifferentKeysBothSucceed` 通过 —— 两个键确实成交两笔；
  `...WithKeyChargedOnce` 通过 —— 同键只扣一次。

### 修法（最小）

`laiyipao/miniapp/src/api/client.ts` 新增 `idempotentWrite(intent, prefix, run)`：

- 按**意图**（`buy:<itemId>`、`gemwash:<gemId>`、`skillup:<skillId>`、`skillmerge:<a>:<b>`）记住键；
- 成功或 4xx（服务端明确拒绝、未生效）→ 丢弃，下一次点击是新意图；
- status 0 / 5xx（结果未知）→ 保留，重试命中服务端重放而不是第二笔；
- 401 刷新后的自动重发仍由 `request()` 复用首请求键，两者互补。

局限：进程内内存态，刷新页面/换标签页后丢失；服务端仍无法识别「同一业务意图」，只能靠 key。

## 测试与门禁（实际结果）

新增 `client.test.ts` 6 条（断网购买复用、5xx 购买复用、4xx 换新、断网洗练复用、
断网升级复用、断网熔炼复用）：修前 5 failed / 82 passed；修后 87 passed。

- 定向：`npx vitest run src/api/client.test.ts` → 87 passed
- 全量：`npx vitest run` → 313 files passed / 1 skipped；2754 tests passed / 2 skipped
- `npx vue-tsc --noEmit -p tsconfig.json` → EXIT 0
- `npx tsc --noEmit -p tsconfig.vitest.json` → EXIT 0
- `npx uni build`（H5）→ DONE Build complete
- 真库：`go test ./internal/httpapi -run TestE2EDoubleSubmitShopBuy -count=1 -v`（TEST_DATABASE_URL 指向 lai-t61-pg）
  → 6/6 PASS，ok 17.181s

## 遗留

- 分包 chunk 加载失败无页内兜底（弱网下 H5 动态 import 失败只有运行时默认错误）。
- 幂等键只在内存；无键老客户端/其它写端点仍按服务端业务条件兜底。
- miniapp 无好友系统，社交路径只有邮件/公告/分享。
