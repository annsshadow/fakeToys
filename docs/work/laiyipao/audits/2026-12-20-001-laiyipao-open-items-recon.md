# 2026-12-20 laiyipao 开放项只读盘点（t652）

> 边界：captain 派发的「下轮高价值方向」输入。本单**只读** —— 不改产品代码、
> 不改写既有文档条目（只新增本审计文件 + 一份推荐 note），不碰 `.local.keys`，
> 不 git add/commit/push。每条开放项都回到**当前字节**取 `文件:行号` 证据，
> 不沿用旧 note / 旧审计的结论。

## 1. 判级口径

| 判级 | 定义 |
|---|---|
| 真缺陷 P1 | 可复现、影响玩家资产 / 公平、无守卫也无服务端兜底 |
| 真缺陷 P2 | 可复现、影响体验、已有部分守卫（前端门 / 行锁） |
| 待产品决策 | 需产品拍板；给选项 + 影响，不擅自实施 |
| 已过时 / 可关闭 | 旧 note 描述，当前字节已改，引证即可关闭 |

## 2. 逐项核对表

| # | 来源 | 开放项（旧描述） | 当前字节证据 | 判级 | 处置 |
|---|---|---|---|---|---|
| 1 | `docs/projects/laiyipao/04-决策记录.md:7,17` | D1–D5「仍待拍板」 | 文首与现量复核明确「D1–D5 已于 2026-11-14 全部实施结案，真实仍开着的待办 0」；`:150-154` 批注逐条标「已实施」 | 已过时 | 关闭 |
| 2 | `docs/projects/laiyipao/04-决策记录.md:152`（D3） | 通关速度未进分数 / 未奖励「打得快」 | 防速通闸已实施（`speed_anchor_test.go` 4 条）；正向激励「未奖励打得快」仍在 | 待产品决策 | 见 §4-A |
| 3 | `docs/projects/laiyipao/04-决策记录.md:154`（D5） | 按波次轮换地形未做 | 小步版已实施（每关最多 2 种地形同屏共存）；按波次轮换需引擎感知波次（TS+Go 双端） | 待产品决策 | 见 §4-B |
| 4 | `docs/projects/laiyipao/05-已知限制.md:23`（第 23 条） | 关卡表权威「两条候选都要拍板」 | 已按 D1 表权威追加带日期取代说明；`level_authority.go` 已实现 `(a)`，开战 / 结算 / 回放 / 诊断均读 `levels` | 已过时 | 关闭 |
| 5 | 审计 `2026-12-15-001-prd-remaining-recon.md:103-166` | R1–R11 / I-1..I-12 一批「真缺陷 P1/P2（未做）」 | 复核表 + t434/t571/t642/t647 段逐条标已修：A 结算表权威 `82a9a8486`、B 引擎 v3 `82a9a8486`、C 文档同步 `1e5f821f5`、D R10 基线已重跑钉死 96/3/1；R5 不升 v4 有反证 SHA `AE4760A6…` | 已过时 | 关闭 |
| 6 | `notes/2026-12-19-027-admin-usability-audit.md:80` | 「t376 遗留：`AdminLayout.commandPalette.test.ts:114,141` 的 11 更新为 12」 | 当前 `laiyipao/admin/tests/AdminLayout.commandPalette.test.ts:114-115,142` 已改为**动态跟随侧栏真源**（`toBeGreaterThan(0)` + `toHaveLength(wrapper.findAll('.nav-item').length)`），不再钉死数量；`:6` 的「11 个」是历史基线描述非断言 | 已过时 | 关闭 |
| 7 | `notes/2026-12-19-043-admin-page-behavior-audit.md:47-49` | 「待办清单（产品规则不明 / 未改）」 | 当前字节 `:49` 明确「无新的产品规则不明项。既有只读守卫 / 危险操作确认已由 t31/t32/t48 覆盖」 | 已过时 | 关闭 |
| 8 | `notes/2026-12-19-046-settle-retry-and-nav-guard.md:39-41`、`047:44` | 「ApiError 未携带 Retry-After 响应头」「需按服务端值动态倒计时」 | t508 已补：`laiyipao/miniapp/src/api/client.ts:234-254` 解析 `retryAfterSec`，`battle.test.ts:1080-1119` 钉住「服务端 15s 优先 / 缺失回退 60s」 | 已过时 | 关闭 |
| 9 | `notes/2026-12-20-081-miniapp-write-idempotency-audit.md:90-101` | `UpgradeSkill`/`SynthesizeSkills`/`WashGem` 无幂等键，翻倍靠前端 pending 门 | 服务端确无幂等键；但三处均有行锁 + 条件更新：`loadout.go:192-224`（`FOR UPDATE` + `UPDATE…WHERE level<MaxLevel`）、`synthesis.go:74-115`（`ORDER BY skill_id FOR UPDATE` 防交叉死锁）、`gems.go:277-321`（`FOR UPDATE` + 带 `user_id` 的条件 `UPDATE`）。弱网双击的语义需产品定义 | 待产品决策 | 见 §4-C |
| 10 | `notes/2026-12-20-081-miniapp-write-idempotency-audit.md:103-107` | `stage.vue:815-826` 的 `battleNavigating` 仅在 `onShow` 复位，`navigateTo` fail 时锁残留 | 当前字节为「记录待评」，未改；玩家可能卡在「进不去」，属体验缺陷非副作用翻倍 | 真缺陷 P2（候选） | 见 §3 |
| 11 | `docs/projects/laiyipao/05-已知限制.md`（第 6/8/15/20/30 条） | 逐关平衡人工标定、中期关卡手感、波次地形轮换、EnergyCost 对照表、邮件/BGM/真机帧率 | 多为需外部条件（真机 / 数值表 / 引擎级改动）或已明确「不做」的产品取舍 | 待产品决策 | 见 §4-D |

## 3. 真缺陷判定

本轮**未发现可立即 RED→GREEN 修复的 P1 真缺陷**。唯一 P2 候选为第 10 项
（`stage.vue:815-826` 的 `battleNavigating` 锁在 `navigateTo` fail 时残留）：

- **可复现步骤（待验证）**：弱网下在 stage 页点「进入战斗」→ `uni.navigateTo` 失败 →
  `battleNavigating` 保持 `true` → 再次点击被 `if (battleNavigating) return` 挡住 →
  玩家卡在「进不去」，直到页面 `onShow`。
- **修复范围**：`fail` 回调里复位 `battleNavigating`；加一条组件测试钉住
  「fail 后可再次进入」。范围小、可证伪。
- **未在本单修的原因**：本单是只读盘点（任务明确「不改产品代码」），仅登记候选，
  供 captain 排期。

## 4. 待产品决策项（选项 + 影响）

- **A · 通关速度奖励（D3）**：选项 ①维持现状（防速通闸只封顶不加分）；②按理论清关时长
  参与星级门槛；③参与分数。影响：①②③ 均需改星级 / 加分契约，冲击 `MaxScore` 与重放锚点；
  ①零成本但「打得快」无收益。推荐先拍板是否值得引入。
- **B · 按波次轮换地形（D5）**：选项 ①维持小步版（每关最多 2 种同屏共存）；②按波次轮换。
  影响：②需引擎感知波次，TS + Go 双端改 + 平衡基线重测（约 1 周），属 PRD Deferred。
- **C · 服务端写端点幂等键（note 081）**：选项 ①维持现状（客户端 pending 门 + 服务端行锁 /
  条件更新，弱网双击可能「升两级 / 洗两次」）；②给 `UpgradeSkill`/`SynthesizeSkills`/`WashGem`
  补幂等键（重复请求 → 200 + already 语义）。影响：②是唯一涉及玩家资产一致性的开放项，
  范围明确、可测试，但需定义「同参数短时间重复」的窗口与去重键。
- **D · 已知限制第 6/8/15/20/30 条**：逐关平衡标定、中期手感、波次地形、EnergyCost 对照表
  均需数据 / 引擎级投入；邮件系统、BGM、真机帧率测量已明确不做（需外部条件）。无新信息可推进。

## 5. 代码侧扫描（无待办代码）

- `laiyipao/server/internal` 的 `TODO`/`FIXME`/known-limitation 注释 13 处，逐条为说明性
  （如 `engine_replay_r96_test.go:16`「暂时不实现」、`httperr/classify.go:24`、
  `ctx_audit_test.go:27`），无真正待办代码。
- skip 测试 76 处，几乎全为环境守卫（无 DB / 无 CREATEDB 权限 / 需 `TEST_DATABASE_URL`），
  且带判据保留项明确「守卫未执行不是通过」（`docs_drift_test.go:58`、
  `secrets_leak_test.go:79,142,171`）。无「为凑绿而跳过」的测试。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `node scripts/check-docs-integrity.mjs` | 见本任务 update_task 的 commandsRun |

## 7. 结论

旧 note / 审计中多条「遗留 / 待办」经当前字节核对已过时（#1/#4/#5/#6/#7/#8），
可关闭；真正仍开放的只有 #2/#3/#9/#10/#11，其中 #9（服务端幂等键）与 #10
（stage 锁复位）是下一步最值得做的两项。推荐见配套 note。
