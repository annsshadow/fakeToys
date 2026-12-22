# miniapp 提交类写操作幂等审计（t620）

日期：2026-12-20
范围：`laiyipao/miniapp`（不碰 laiyipao/server，改服务端仅列为待办）
任务：t620，attempt `6bbd98d9-cdd0-4524-bdac-c83351249822`

## 结论

逐入口盘点后**未发现可造成副作用翻倍的真缺陷**：客户端每个写入口都在 `await` / 二次确认弹窗
**之前**同步置位 pending 标志、`finally` 复位；危险资金/奖励端点在服务端还有条件更新兜底
（`used_at IS NULL`、`claimed_at IS NULL`、`(user_id, sign_date)` 主键、ON CONFLICT 等）。

本轮交付：审计结论 + 两处**此前没有双击覆盖**的在途守卫回归测试（背包升级/熔炼、战斗放弃）。
这两条守卫是载荷：注入 `if (false) return` 后测试精确变红（见「注入反证」）。

## 审计口径

判定：重复请求能造成**副作用翻倍**（奖励双发 / 扣费双扣 / 消耗品双扣）才算真缺陷。
只看一条不算：guard 存在但无测试，属覆盖缺口；guard 缺失但服务端兜底，属待办不是事故。

## 客户端写入口清单（src/api/client.ts）

| 函数 | 行 | 幂等键 | 调用点 | 前端 pending 门 | 服务端兜底 |
|---|---|---|---|---|---|
| `buyItem` | 1234 | ✅ `newIdempotencyKey('buy')` | shop.vue:412 | `buyingId`（弹窗前） | `RunIdempotent`（idempotency.go:75） |
| `settleBattle` | 1130 | ❌ | battle.vue:1738/1744/1751 | `settled` 单飞 + 退避一次 | `used_at IS NULL` 条件更新（game.go:492） |
| `abandonBattle` | 1114 | ❌ | battle.vue:1970 | `abandoning`（showModal 前） | `used_at IS NULL`（battleabandon.go:47） |
| `signIn` | 1202 | ❌ | signin.vue:482 | `signingIn` | 主键 `(user_id, sign_date)`（economy.go:461/537） |
| `claimTask` | 1178 | ❌ | signin.vue:520 | `claimingIds` | `claimed_at IS NULL` 条件更新（game.go:1531-1544） |
| `claimMail` | 1198 | ❌ | mail.vue:42 | `claimingIds` | `ON CONFLICT ... DO UPDATE` + RowsAffected（mail.go:194-201） |
| `claimOfflineReward` | 1608 | ❌ | signin.vue:397 | `offlineClaiming` | `FOR UPDATE` 锁（economy.go:741-760） |
| `redeem` | 1242 | ❌ | signin.vue:536 | `redeeming` | `(code_id,user_id)` unique + RowsAffected（economy.go:805-838） |
| `upgradeSkill` | 1071 | ❌ | bag.vue:1107 | `upgrading` | 无幂等键（见待办） |
| `synthesizeSkills` | 1088 | ❌ | bag.vue:1146 | `synthesizing` | 材料条件更新？见待办 |
| `allocateMastery` | 1146 | ❌ | mastery.vue:336 | `allocBusy`（与 resetting 共享） | progress FOR UPDATE + 已点亮拒绝 + ON CONFLICT（progression.go） |
| `resetMastery` | 1163 | ❌ | mastery.vue:383 | `resetting`（与 allocBusy 共享） | 先 spendToken 再 DELETE，同事务 |
| `saveDefense` / `deleteMyDefense` / `challengeDefense` | — | ❌ | me.vue:1473/1498/1546/1668 | `savingDefense` / `deletingDefense` / `simulating` | challenge 建凭证一次性消耗 |
| `saveLoadout` / 预设 / 宝石 | — | ❌ | bag.vue 多处 | `presetWriteBusy` 等共享守卫 | — |

幂等键实现：`idempotencyKey` 选项 `client.ts:420-428`，`newIdempotencyKey` `client.ts:438`，
header 写入 `client.ts:471/497`（401 重试复用同一枚）。**只有 buyItem 传 key**——其余端点
的服务端幂等由各自的业务条件更新承担，而不是 HTTP 层。

## 服务端兜底证据（laiyipao/server）

- 开局/结算：`service/game.go:259` 读凭证；`game.go:492`
  `UPDATE battle_tokens SET used_at = now() WHERE id = $1 AND user_id = $2 AND used_at IS NULL`，
  `game.go:497` `RowsAffected()==0` 拒绝。注释 `game.go:248` 明写幂等由 used_at 保证。
- 放弃：`service/battleabandon.go:47 AbandonBattle` 同事务先判 `used_at`，再同一条件更新；
  `RowsAffected()==0` → `ErrBadInput`「这局已经结束了」。放弃与结算互斥。
- 签到：`economy.go:461/537/550`，`user_sign_ins` 主键 `(user_id, sign_date)`。
- 任务：`game.go:1531-1532` 条件更新 + `game.go:1544` RowsAffected 检查。
- 邮件：`mail.go:194-196` `INSERT ... ON CONFLICT (mailbox_id, user_id) DO UPDATE`，
  `mail.go:201` `RowsAffected()!=1` 拒绝。
- 离线收益：`economy.go:741-760` `SELECT last_claim_at ... FOR UPDATE`；二次领取 elapsed≈0。
- 兑换码：`economy.go:805-809` unique + ON CONFLICT DO NOTHING；`economy.go:812-838`
  条件 `used_count < max_uses` + RowsAffected 复检。
- 购买：`economy.go:1033 BuyIdem` → `idempotency.go:75 RunIdempotent`（24h 窗口、
  request_hash 不符 → ErrIdemConflict、`admin_idempotency_keys` ON CONFLICT 竞态重查、
  事务回滚不留记录）；`economy.go:1076` 钱包 `FOR UPDATE`。
- 专精：`service/progression.go AllocateMastery` progress `FOR UPDATE` + 已点亮拒绝 +
  `INSERT ... ON CONFLICT (user_id, node_id) DO NOTHING`；ResetMastery 先扣道具再清节点。

## 本轮新增测试（覆盖缺口）

此前双击覆盖情况：shop 购买、签到/任务/兑换、邮件领取、挑战、放弃（t498 单点击后窗口）、
洗练交叉写都有测试；**背包升级/熔炼的双击、放弃确认框在途双击没有**。补：

- 新文件 `src/pages/bag/bag_upgrade_double_click.test.ts`（2 用例）
  - 升级/熔炼首发挂起 → 双击第二下只发 1 次请求（参数正确 `(1)`、`(1,2)`）；
  - 首发失败 → `showToast` 透传服务端/接口原文；`finally` 复位后**失败可再点**（第 2 次真发出）。
- `src/pages/battle/battle.test.ts` 追加「t620：放弃确认在途双击只弹一次框、只发一次请求；服务端拒后可再次发起」
  - 确认框挂起时双击 → `showModal` 只 1 次、`abandonBattle` 0 次；
  - 确认后第一发在途时再点 → 仍是 1 次框 / 1 次请求；
  - 首发被拒 → toast 原文「这局已经结束了」，守卫复位后可第二次发起（2 次）；
  - 第二次成功 → 放弃入口消失（`.abandon-btn` 0 个），800ms 跳转窗口无二次放弃入口。

## 注入反证（字节级还原）

两个被测守卫均为「生产代码既有」——测试在 HEAD 上即绿（不是 RED 修复单），
反证用注入破坏守卫再跑测试：必须精确变红。

| 文件 | 注入 | 结果 | 还原后 SHA256 |
|---|---|---|---|
| `src/pages/bag/bag.vue` | 两处 `if (upgrading/synthesizing.value !== null) return` → `if (false) return // 注入反证` | 新测试 2 failed：`expected "vi.fn()" to be called 1 times, but got 2 times` | `636C60CD89091A8F2DBBB426E9A9B7271D358C2C8E044B3BDEE192C6BDA364FC` 与注入前一致 |
| `src/pages/battle/battle.vue` | `if (abandoning.value || !tokenId.value) return` → `if (false) return // 注入反证` | 新用例 failed：`双击不得弹出第二个确认框: expected "vi.fn()" to be called 1 times, but got 2 times` | `F496382FEC83C33143B7163B6AE54948C30103BEFF63B50F7F7D293EF5CDB59D` 与注入前一致 |

`git diff` 对这两个生产文件为空，字节级还原成立。

## 需要服务端单的待办（不跨项目改）

以下端点**客户端没有幂等键、服务端也没有条件更新兜底**，翻倍完全靠前端 pending 门挡；
弱网双击最终只被前端拦住。建议后续服务端单给它们补幂等（重复请求 → 200 + already 语义，
而不是发两次）：

- `UpgradeSkill`：重复升级会尝试扣两次升级金币（若条件更新只看 coin 余额，弱网双击可双扣）。
- `SynthesizeSkills`：材料在服务端被消耗；双击第二发按配方再判定，若材料已删会拒，
  但第一发已落账——需要验证「同 (a,b) 同输出」的重复是否被条件更新挡住。
- `WashGem`：洗练券消耗点（前端有 `washingId`，服务端证据未逐行核对）。
- `saveDefense` / `setCurrentPreset` / `saveEquippedEquipment`：整份覆盖写，重复无翻倍副作用，
  但会互相覆盖（前端用共享 `presetWriteBusy` 串行化）。

## 非翻倍观察（记录，不改）

- `src/pages/stage/stage.vue:815-826`：`battleNavigating` 置位后**只在 `onShow` 复位**。
  `uni.navigateTo` fail 时这个锁会留到下次页面显示——玩家卡在「进不去」，不是副作用翻倍。
  修它会增一层 fail 回调，超出本单范围，记录待评。

## 门禁（全部通过）

- `npm run type-check` → exit 0
- `npm run type-check:test` → exit 0
- `npx vitest run`（全量）→ 307 passed | 1 skipped（2725 passed | 2 skipped）
- `npx vitest run src/pages/bag/bag_upgrade_double_click.test.ts src/pages/battle/battle.test.ts` → 84 passed
- `npm run build:h5` → `DONE Build complete.` exit 0
- `node scripts/check-docs-integrity.mjs` → 58 份 solutions、失效 0（tracked 7302）

## 未提交

按任务要求未 `git add` / `commit` / `push`；未触碰 `.local.keys`。
