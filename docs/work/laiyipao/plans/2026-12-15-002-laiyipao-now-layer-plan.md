# laiyipao Now 层三项落地计划（C6 SW 缓存 / C14 体力兜底 / C16 覆盖率回补）

- 日期：2026-12-15
- 类型：实施前置 plan（**不改业务源码**，本文件是唯一写入）
- 上游：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md` §4 Now 表 序 4 / 7 / 8（`:109`、`:112`、`:113`）、§7 风险表（`:212`、`:213`）
- 证据底账：`docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md`（C14 = #1，`:23-28`；C16 = #17，`:201-207`）、`03-oa4rust-opportunities.md`（C6 = #14，`:165-171`）
- 范围：三项**互相独立，可拆三个 PR**，各自单独回归、不互相阻塞

---

## §0 一页结论

| 项 | 机会 | 人日（推断，来源） | 性质 | 独立 PR | 前置门槛 |
|---|---|---|---|---|---|
| C16 | 覆盖率 ratchet 回补 | **1 人日**（`09-roadmap-final.md:109`） | 纯配置，**改门槛不改断言** | PR-A | 先实测确认当前覆盖率已达标（见 §2 step 0） |
| C6 | SW 缓存认证 GET 串号 | **2 人日**（`09-roadmap-final.md:112`） | 前端 SW 策略 + 登录态联动 | PR-B | 无 |
| C14 | 战斗中断体力自动兜底 | **2 人日**（`09-roadmap-final.md:113`） | 客户端 storage 恢复 token | PR-C | 无 |

三项合计 **5 人日**，落在 Now 总量 15–16 人日之内（`09-roadmap-final.md:102`）。
**排序建议**：PR-A（最低风险，纯配置）→ PR-B（隐私面）→ PR-C（用户可感知，改动面最大）。三者无依赖，谁先谁后由容量决定，**不互相阻塞**。

**两条硬约束（贯穿全文，见 §5）**：
1. C14 手动放弃路径已存在（`battle.vue:1614` / `battleabandon.go:48`），本次**只补自动兜底，不重造放弃按钮**。
2. C6 与 C16 各自独立回归，**不互相阻塞**。

**一处口径澄清（必须先看）**：C6 的 Service Worker 文件实际在 **oa4rust 桌面端** `oa4rust/frontend/apps/desktop/public/sw.js`（`03-oa4rust-opportunities.md:167`、`sw.js:1-42`），**不在 laiyipao 目录**。本计划按证据如实归位；它被列入 laiyipao 的 Now 批次只是排期分组（`09-roadmap-final.md:112`），实施 PR-B 落在 oa4rust 前端。

---

## §1 与"已在做"的对齐（IN-FLIGHT，不重复立项）

| 已有的东西 | 证据 | 本计划的态度 |
|---|---|---|
| 手动放弃路径 | `battle.vue:1614` `async function abandon()`；`battleabandon.go:48` `func (s *Service) AbandonBattle` | **复用**，不新增按钮、不动 `abandon()`（§4、§5） |
| `onUnload` 生命周期 | `battle.vue:1672-1685`，当前只清渲染器/定时器、置 `pageUnloaded`，**不调放弃、不落 token** | 在**既有** `onUnload` 内加"未结算则持久化"，不新开生命周期钩子 |
| storage 读写范式 | `battle.vue:811` `SPEED_KEY`、`:823` `getStorageSync`、`:844` `setStorageSync` | **照抄**这套 try/catch 范式，不引入新存储抽象 |
| 登录态变化清缓存（仅 vue-query） | `main.ts:312-314` + `sessionCache.ts:15-21` `watchSessionCacheReset` / `queryClient.clear()` | C6 需**另加** SW `caches.delete`：现有守卫只清 TanStack 查询缓存，**不清 CacheStorage**（§3） |
| SW 同源消息校验 | `sw.js:39-41`（`event.origin !== self.location.origin` return） | **保留**，不削弱现有纵深防御 |
| 覆盖率 ratchet 机制 | `admin/vitest.config.ts:69-74`、`miniapp/vitest.config.ts:84-87` 注释（只许升不许降） | C16 是**回补**到原基线，不是新机制 |

---

## §2 C16 — 覆盖率 ratchet 回补（PR-A，1 人日）

### 现状证据（全部实际读文件核对）

| 项 | 文件:行号 | 现值 | 原基线/目标（同文件注释） |
|---|---|---|---|
| miniapp thresholds | `laiyipao/miniapp/vitest.config.ts:92-97` | statements **89**、branches **82**、functions **84**、lines **90** | 注释 `:84-85` 记实测 **94.35 / 89.95 / 93.32 / 95.26**（各留 ~1pt） |
| miniapp 下调记录 | `laiyipao/miniapp/vitest.config.ts:88-91` | — | 2026-11-01 临时下调，当时实测跌到 **89.78 / 83.09 / 84.99 / 90.51**，承诺"补测后逐步拉回" |
| admin thresholds | `laiyipao/admin/vitest.config.ts:79-84` | statements **79**、branches **78**、functions **84**、lines **82** | 注释 `:71` 记实测 **92.48 / 86.59 / 91.20 / 94.28**，`:69` 目标 92% |
| admin 下调记录 | `laiyipao/admin/vitest.config.ts:75-78` | — | 2026-11-01 临时下调，当时实测跌到 **80.42 / 78.87 / 84.90 / 83.02** |
| 测试脚本 | `laiyipao/miniapp/package.json:15-16`、`laiyipao/admin/package.json:14-15` | `test` / `test:coverage` | — |

### step 0（门槛，不可跳过）

`09-roadmap-final.md:109` 写"实测已达标"，但两份配置注释（`:88-91` / `:75-78`）记录的**下调时实测值低于原基线**。二者不矛盾的前提是"此后已补测恢复"，但**本 plan 未执行覆盖率实测，不能把旧注释当现状**。因此：

1. 先跑 `pnpm test:coverage`（下列命令）拿到**当前**四项实测值；
2. 只有当当前实测 ≥ 原基线（miniapp 94/89/93/95；admin 92/86/91/94，按 `:84-85`/`:71` 实测值向下取整）才执行改门槛；
3. 若未达标 → **不要硬改门槛制造红灯**，转入"补测试"分支（只加测试文件、不动业务源码），或把 C16 退回 Next。此分支需在 PR-A 描述里注明，不得静默跳过。

> 诚实边界：改门槛到"实测值 ≥ 基线"是纯配置；若当前实测低于基线，C16 就不是 1 人日的纯配置活。这是唯一可能改变人日的分叉。

### 改动点（仅 step 0 通过后）

- `laiyipao/miniapp/vitest.config.ts:92-97`：`89/82/84/90` → `94/89/93/95`（阈值对齐原基线整数值）。
- `laiyipao/admin/vitest.config.ts:79-84`：`79/78/84/82` → `92/86/91/94`。
- **不改**任何 `include`/`exclude`/断言（`:62-68`、`:83` 保持原样）。
- 更新两处下调注释（`:88-91` / `:75-78`），标注"已回补 + 回补日期"，保留历史下调记录不删。

### 验证命令（在各自子项目目录执行）

```
cd laiyipao/miniapp && pnpm test:coverage   # package.json:16，vitest.config.ts:1 指定 config
cd laiyipao/admin   && pnpm test:coverage   # package.json:15
```

判据：四项覆盖率均 ≥ 新阈值，vitest 退出码 0；无 SKIPPED 被当作通过。

### 回滚

单文件 revert 两处 `thresholds` 回到 `:93-96` / `:80-83` 原值；无数据迁移、无业务代码影响。可一行 revert commit。

### 人日

**1 人日**（`09-roadmap-final.md:109`），不含 step 0 不达标时的补测分叉。

---

## §3 C6 — SW 缓存认证 GET 串号修复（PR-B，2 人日）

### 现状证据

| 项 | 文件:行号 | 事实 |
|---|---|---|
| SW 实际路径 | `oa4rust/frontend/apps/desktop/public/sw.js:1-42` | 部署在 oa4rust 桌面端（**非 laiyipao**），注册见 `registerSW.ts:11-13` 的 `/oa4rust/sw.js`、`scope: '/oa4rust/'` |
| 缓存名与静态清单 | `sw.js:3` `CACHE_NAME = 'oa4rust-v1'`、`:5` `ASSETS` 仅 `./`、`index.html`、`favicon.svg`、`manifest.json` | 预缓存仅首页资源 |
| 全量 GET 缓存 | `sw.js:22-34` fetch 事件，`:23` 仅排除非 GET，`:29` `cache.put(event.request, responseClone)` | 所有 GET（含带 `Authorization`/`Cookie` 的 API）成功后入 CacheStorage；`:32` 网络失败回退缓存 |
| 无过期/无上限 | `03-oa4rust-opportunities.md:168` | 缓存键是 URL，不含用户身份；无 LRU、无 TTL、无失效 |
| 旧版本清理 | `sw.js:14-19` activate 仅按 `CACHE_NAME` 删旧版本 | **没有**退出登录/切换用户时的 `caches.delete` |
| 现有登录态守卫 | `main.ts:312-314` + `sessionCache.ts:19-21` | 只清 `queryClient`（TanStack 查询缓存），**不清 CacheStorage** |
| 同源消息防御 | `sw.js:39-41` | `event.origin !== self.location.origin` 则 return，保留 |
| 注册环境 | `registerSW.ts:9` | 仅 `import.meta.env.PROD` 且 `'serviceWorker' in navigator` |
| 风险口径 | `09-roadmap-final.md:212`、`03-oa4rust-opportunities.md:169-171` | 隐私串号；离线收益有限；revert 安全 |

### 改动点（三处，均在 oa4rust 前端）

1. **`sw.js:22-34` fetch 策略分流**：
   - API 请求（`event.request.url` 命中 `/oa4rust/api/` 或请求带 `authorization`/`cookie` 头）→ **network-only**，不 `cache.put`、不 `caches.match` 回退；
   - 带 hash 的静态产物（URL 匹配 `/\.[0-9a-f]{8,}\.(js|css|woff2?|svg|png)$/` 或 precache manifest）→ 保留 network-first + `cache.put`；
   - 其余（如 `index.html`、`manifest.json`）不缓存动态响应，仅保留 `:5` `ASSETS` 预缓存。
2. **`sw.js:3` 缓存名带构建版本**：`CACHE_NAME` 从固定 `'oa4rust-v1'` 改为含构建号（沿用 `:14-19` activate 的旧版本清理），使发版即清旧缓存。
3. **登出/切换用户清 CacheStorage**：在既有登录态变化点（`main.ts:312-314` 的 `watchSessionCacheReset` 回调，或 `sessionCache.ts:19-21` 内）**增补** `caches.keys()` + `caches.delete()`（删本源下 `oa4rust-` 前缀缓存），与现有 `queryClient.clear()` 并列。**不新建登录监听**，复用同一 watch。

### 验证命令

```
cd oa4rust/frontend/apps/desktop && pnpm typecheck   # package.json:10 (tsc --noEmit)
cd oa4rust/frontend/apps/desktop && pnpm build       # package.json:8
```

手工验证（无自动化测试覆盖 SW，需在浏览器做）：
- 同源 A 账号登录 → 触发 `/who`/列表请求 → 退出 → B 账号登录 → 断网 → 确认**不**出现 A 的数据；
- DevTools → Application → Cache Storage：确认 API 响应不再入库、登出后 `oa4rust-*` 缓存被清；
- 带 hash 的 JS/CSS 离线仍能命中缓存（保住唯一真实离线收益，`03-oa4rust-opportunities.md:170`）。

### 回滚

`sw.js` 与 `main.ts`/`sessionCache.ts` 各一行 revert；**无数据迁移**。注意 `09-roadmap-final.md:212` 的风险：策略切换会让**已缓存的认证响应一次性失效**（首次上线后用户需重新联网拉数据），这是预期行为，不是回归；回滚后旧缓存已被 activate 清掉，无法"恢复"旧数据，需重新联网。

### 人日

**2 人日**（`09-roadmap-final.md:112`）。

---

## §4 C14 — 战斗中断体力自动兜底（PR-C，2 人日）

### 现状证据

| 项 | 文件:行号 | 事实 |
|---|---|---|
| 每次进战斗都开局扣体力 | `battle.vue:1305-1307` `await api.startBattle(levelId.value)`；`client.ts:1059-1061` → `POST /battle/token` | token 与体力在同一服务端事务产生（`battleabandon.go:20`） |
| token 只在内存 | `battle.vue:1310` `tokenId.value = bt.token_id`（ref，不落盘） | 刷新/杀进程即丢 |
| `onUnload` 不兜底 | `battle.vue:1672-1685` 只清定时器、置 `pageUnloaded`、停 renderer | **不调放弃、不持久化 token**（`battleabandon.go:21` 注释印证"onUnload 只停渲染器"） |
| 已有本地持久化范式 | `battle.vue:811` `SPEED_KEY = 'lyp_battle_speed'`、`:823` `getStorageSync`、`:844` `setStorageSync` | 照抄 try/catch，不引入新抽象 |
| **手动放弃已存在** | `battle.vue:1614` `async function abandon()`（含 `:1621-1628` 确认弹窗、`:1635` `abandonBattle()`）；`battleabandon.go:48` `AbandonBattle`（`:74-76` 标 used、`:86-92` 退体力、`:94-109` 退复活币） | **本次不重造、不改** |
| 放弃 API | `client.ts:1069-1074` `abandonBattle(tokenId)` → `POST /battle/abandon` | 复用，不改 |
| token 响应字段 | `client.ts:1042-1057` `BattleTokenResp`：`token_id`、`seed`、`expires_at`、`level`、`build`、`extra_base_hp?`、`revived?` | storage 快照字段来源 |
| R151 已知代价 | `battle_token_recovery_test.go:11-21` 判据 4、`:54-63` 实测 | 重取 token 会**再扣一次体力**——这是显式代价，不是 bug |
| 客户端重取路径 | `battle.vue:1484-1486` 结算 404 后重取 `startBattle()` + 写回 `tokenId` | 与"自动兜底"并存但语义不同（见下） |

### 三选一裁定（对齐 `09-roadmap-final.md:113` 推荐）

| 方案 | 来源 | 裁定 |
|---|---|---|
| (a) 客户端把 token 快照写 storage，进战斗页先恢复 | `04-laiyipao-opportunities.md:27` | **采纳（自动兜底）** |
| (b) `onUnload` 二次确认调 `/battle/abandon` | `:27` | **不采纳**——等于重造放弃路径，`battle.vue:1614` 已有 |
| (c) 服务端"同关同构筑复用未过期 token" / `GET /battle/current` | `:27` | 不进 Now（改服务端契约，超出 2 人日） |

**关键语义**：自动兜底是"恢复**未结算**的同一枚 token 继续打"，**不是**"放弃"。放弃会 `used_at = now()` + 退体力（`battleabandon.go:74-76`、`:86-92`），与恢复互斥（`battleabandon.go:45-47` 注释）。两条路径不能混。

### 改动点（客户端为主）

1. **`battle.vue:1307` 开局成功后持久化**：把 `bt.token_id` / `seed` / `expires_at` / `level_id` / `build` 快照写入 storage（新 key，仿 `SPEED_KEY` `:811` 的 try/catch 范式）；写入放在 `if (pageUnloaded) return`（`:1308-1309`）判断之后，避免卸载竞态写脏。
2. **`battle.vue:1295-1305` setup 入口先尝试恢复**：若 storage 有未过期快照（`expires_at` 对照 `client.ts:1045`），直接用快照里的 `token_id`/`seed`/`level`/`build` 建引擎，**跳过** `startBattle()`（不再扣体力）；恢复成功后清 storage 快照。
3. **`battle.vue:1672-1685` `onUnload` 增补**：若本局未结算、未放弃，保留快照（不清），供下次恢复；**不改**现有的 `abandonNavTimer` 清理与 `pageUnloaded` 逻辑。
4. **结算/放弃成功点清快照**：结算成功分支（`:1469` 起）与 `:1641` 放弃成功后清快照，避免陈旧 token 被二次恢复。
5. **不新增按钮、不动 `abandon()`**（`:1614-1654`）、不动后端 `battleabandon.go`。

### 验证命令（服务端既有测试 + 客户端单测）

```
cd laiyipao/server && go test ./internal/httpapi -run TestE2EBattleTokenLostRetrySettlesOnce -count=1   # battle_token_recovery_test.go:22
cd laiyipao/server && go test ./... -count=1 -timeout 1200s   # .github/workflows/laiyipao-ci.yml:119
cd laiyipao/miniapp && pnpm test   # package.json:15
```

判据：`battle_token_recovery_test.go:11-21` 的 4 条 R151 判据仍全过（尤其 `:69-84` 战报只落 1 条、重复结算 422、钱包不再变）；新增客户端用例证明"刷新后恢复 token 未二次扣体力"。

### 回滚

PR-C 单行 revert 客户端改动；**不动服务端、无数据迁移**。storage 快照是客户端本地数据，回滚后残留快照需在恢复入口加版本标记忽略（建议快照带 `schema_version`，回滚后旧快照自然失配被清）。

### 人日

**2 人日**（`09-roadmap-final.md:113`）。

---

## §5 风险与硬约束（必须遵守）

### 5.1 两条硬约束（不可协商）

1. **C14**：手动放弃路径已存在（`battle.vue:1614` / `battleabandon.go:48`），本次**只补自动兜底，不重造放弃按钮**。
   - 落实：不新增/不修改 `abandon()`（`:1614-1654`）、不改 `battleabandon.go`、不新增"放弃"UI。自动兜底是"恢复未结算 token"，与"放弃退体力"互斥（`battleabandon.go:45-47`）。
   - 违反后果：与 `09-roadmap-final.md:213` 的评审裁定冲突，且会产生"恢复后又退体力"的双路径竞争。

2. **C6 与 C16 各自独立回归，不互相阻塞**。
   - 落实：拆三个 PR（PR-A/PR-B/PR-C）；C6 验证只跑 oa4rust desktop 的 typecheck/build（`package.json:8,10`）+ SW 手工验证，C16 验证只跑 miniapp/admin coverage（`package.json:15-16`/`:14-15`）；**禁止**把三项塞进同一 PR 或设相互依赖的 CI gate。
   - 违反后果：C16 的覆盖率门槛（step 0 可能不达标）会拖住 C6 的隐私修复，违背 Now 层"各自独立"的排期意图（`09-roadmap-final.md:116`）。

### 5.2 逐项风险表

| 项 | 主要风险 | 缓解 / 回滚（来源） |
|---|---|---|
| C16 | step 0 实测低于原基线 → 硬改门槛制造红灯 | 先实测；不达标转补测或退 Next，**不静默跳过**（§2 step 0）；纯配置 revert（`:93-96`/`:80-83`） |
| C6 | 缓存策略切换让已缓存认证响应一次性失效（`09-roadmap-final.md:212`） | 只改缓存键策略（静态带 hash / API network-only）+ 登出清缓存；这是预期一次性失效，不是回归；revert 安全、无数据迁移 |
| C6 | 误删同源消息防御（`sw.js:39-41`） | 保留 origin 校验不动；只增 `caches.delete`，不碰 message 处理 |
| C6 | 文件归位错误（SW 在 oa4rust 而非 laiyipao） | PR-B 明确落在 `oa4rust/frontend/apps/desktop/public/sw.js:1-42`（`03-oa4rust-opportunities.md:167`），不误改 laiyipao |
| C14 | 三选一选错 → 重复扣体力或引入新状态（`09-roadmap-final.md:213`） | 采纳 storage 恢复 token（方案 a），**不重造放弃按钮**；R151 重取再扣体力是已知代价（`battle_token_recovery_test.go:11-21,54-63`），改动前确认 |
| C14 | 恢复入口误用已放弃/已结算 token | 快照在结算（`:1469`）与放弃成功（`:1641`）点清除；后端 `used_at IS NULL` 条件更新（`battleabandon.go:74-76`）是最后防线 |

### 5.3 通用原则

每个 PR 保留一个可 revert 的提交；C14/C6 上线后观察 1 个迭代（体力投诉 / 串号反馈）；C16 无运行时影响，不需观测期。

---

## §6 依赖顺序与三 PR 拆分

```
PR-A (C16, 1人日) ─┐
PR-B (C6,  2人日) ─┼─ 三者无依赖，可并行；建议 A→B→C 按风险从低到高
PR-C (C14, 2人日) ─┘
```

- **无跨 PR 依赖**：无共享文件、无共享迁移、无共享 CI gate。
- **C14 不依赖 C6/C16**：体力兜底是客户端 storage + 引擎恢复，与 SW 缓存、覆盖率门槛无关。
- **C6 不依赖 C14/C16**：SW 在 oa4rust，与 laiyipao 战斗/测试配置无交集。
- **C16 不依赖 C6/C14**：纯配置改动。
- 与 Now 其他项：`09-roadmap-final.md:116` 已注明 1/2/4/5/6/9 可并行、7/8 各自回归；本三项正确落在"各自回归"组。

---

## §7 验证总表（诚实边界）

| 项 | 自动化命令 | 自动化是否覆盖核心风险 | 需手工确认 |
|---|---|---|---|
| C16 | `cd laiyipao/miniapp && pnpm test:coverage`；`cd laiyipao/admin && pnpm test:coverage` | 覆盖率数值是 | step 0 实测 vs 基线的差距（本 plan 未跑，留给实施者） |
| C6 | `cd oa4rust/frontend/apps/desktop && pnpm typecheck && pnpm build` | 类型/构建是；**SW 行为否** | 换账号断网不串号、登出清缓存、带 hash 产物离线可命中 |
| C14 | `cd laiyipao/server && go test ./internal/httpapi -run TestE2EBattleTokenLostRetrySettlesOnce -count=1`；`go test ./... -count=1 -timeout 1200s`；`cd laiyipao/miniapp && pnpm test` | R151 服务端判据是（`:11-21`）；**"刷新恢复未二次扣体力"是新增用例，本 plan 未写** | 真机刷新/杀进程后恢复、体力不二次扣 |

**诚实边界**：
- 本 plan **未执行**任何测试、未改任何业务代码、未 git commit/push、未切分支。
- 所有数字均来自实际读取的文件（`文件:行号`），**未引用 t4 抽查里未复核的数字**；C16 的"实测已达标"仅来自 `09-roadmap-final.md:109` 的陈述，本 plan 用 step 0 实测取代它作为门槛。
- C6 的 SW 文件归位（oa4rust 而非 laiyipao）是本 plan 新核实的事实（`sw.js:1-42`、`registerSW.ts:11-13`、`03-oa4rust-opportunities.md:167`），与任务描述里"laiyipao Now 层三项"的排期分组不同——**排期归 laiyipao，实施落 oa4rust**。
- 人日为推断（`09-roadmap-final.md:109,112,113`），非实测工时。
