# laiyipao R10：100 关基线第三次独立重跑确认（t895）

日期：2026-12-21
范围：`laiyipao/miniapp`、`laiyipao/server`（均只读，未改产品/测试代码）；evidence note 本文件
任务：t895，attempt `e8db7337-f010-4d30-a038-0abd12dc6595`（attempt 1 `4db5081f` 被重分配后以此为准）

## 结论

按任务重跑 100 关基线并跑全门禁：**无确定性回归，无需改任何产品/测试代码，也无需再动审计文档**。

- 实测口径 **3 星 96 / 2 星 3 / 1 星 1**，won 99 / lost 1，唯一 lost 关 96（单点墙）——与 t642（note 083）、t647（note 085）两次实测**逐关完全一致**。
- 任务背景写的 89/7/4 是 burn_cloud 火区（2026-12-15）实施前的历史快照，非当前口径；火区伤害分整体上移后分布确定性变为 96/3/1。
- R10 判级此前已由 t647 在审计 `:151-166` 正式更新为**已做**（主表 `:37` 的「真缺陷 P2」是保留不动的历史快照）。本次为第三次独立确认，判级维持已做，无新增偏差。
- 基线断言已钉死且正确：`no_deadlock.test.ts:274-288` 用 `{s1:1,s2:3,s3:96}` / `lost=[96]` / `won=99` 钉住分布，`difficulty.test.ts:178-180` 注释已更新 96/3/1 并保留性质断言（门槛略高于击杀分）。任何未来漂移会显式变红，不允许静默掩盖——**不重复改已完成的工作**。

## 一、取证：基线断言位置与当前值

读 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 的 R10 段：

| 位置 | 内容 | 当前真实状态 |
|---|---|---|
| 主表 `:37` | R10「真缺陷 P2（未做/无证据）」，记 89/7/4、`INTENTIONAL_WALLS=Set([96])` | 12-15 历史快照，保留不动 |
| 重点发现 D `:79-82` | 「R10 100 关基线未重跑」，89/7/4 三份基线早于 D2，推测默认构筑大概率不触发 burn_cloud（仅推测无实测） | 已被后两次复核证伪 |
| `2026-12-16` 复核 `:103-114` | 记「已复跑，15 条全绿，口径未漂移」 | 中间态 |
| `2026-12-20` t642 `:139-149` | 重跑得 96/3/1、won 99/lost 1，判「文档过期非生成器回归」，commit `e7b3b9f78` 更新 `05-已知限制.md:96` | 新基线确立 |
| `2026-12-20` t647 `:151-166` | 独立重跑逐关一致，判级正式更新为**已做**，`no_deadlock.test.ts:274-288` 钉死 96/3/1 | 判级已做、断言已钉 |

现行测试断言：

- `laiyipao/miniapp/src/game/no_deadlock.test.ts:274-288`——`describe('全关卡：基线数据')` 内 `it('R10 基线：默认构筑的星分布与胜负口径（漂移须显式更新，不许静默掩盖）')`：
  - `:284` `expect({ s1: dist[1], s2: dist[2], s3: dist[3] }).toEqual({ s1: 1, s2: 3, s3: 96 })`
  - `:286` `expect(lost).toEqual([96])`
  - `:287` `expect(runs.filter((r) => r.phase === 'won').length).toBe(99)`
- `laiyipao/miniapp/src/game/difficulty.test.ts:178-180`——注释写明「3 星 96 关、2 星 3 关、1 星 1 关」，并说明 89/7/4 是 burn_cloud 之前的旧口径；断言为性质断言（3 星门槛须略高于击杀分、低于理论满分），非直接钉死分布。
- `laiyipao/miniapp/src/game/no_deadlock.test.ts:228`——`INTENTIONAL_WALLS = new Set<number>([96])`，`:230-252` 守卫「上一关能过、这一关过不了」且要求单点墙（下一关必须又能过）。

## 二、验收标准判定

审计立项建议（`:89`）写的验收：「重跑 `no_deadlock.test.ts` / `difficulty.test.ts`，确认 3 星 89/7/4、`[96]`、99-100；**偏差登记为新基线**」。逐项判定：

| 判据 | 实测 | 判定 |
|---|---|---|
| 100 关可完成、无死局 | 每关在停滞阈值前分出胜负，无一 phase 停在 `wave`；无一关触发停滞兜底 | 通过 |
| 3 星分布 | 96 / 2 星 3 / 1 星 1（`s1=1,s2=3,s3=96`） | 通过（相对旧 89/7/4 的偏差已由 t642/t647 登记为新基线并钉死，见下） |
| `[96]` 墙 | 唯一 lost = 关 96；关 95 won、关 97 won → 单点墙，`INTENTIONAL_WALLS={96}` 成立 | 通过 |
| 99-100（won 99 / lost 1） | won 99 / lost 1 | 通过 |
| 逐关一致性（两套日志） | `[diff]` 与 `[hang]` 各 100 行逐关完全一致 | 通过 |

89/7/4 → 96/3/1 的偏差不是待修问题：它是 burn_cloud 火区（12-15）引入的真实 DoT 让伤害分整体上移后的**确定性**结果，已由 t642 登记为新基线、由 t647 判定为文档过期而非生成器回归，并由 `05-已知限制.md:96`、`:628-633` 记录。本任务确认该偏差登记已完成、无新偏差。

## 三、实测输出（2026-12-21，原始输出摘要）

命令：

```
cd laiyipao/miniapp
npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts
```

结果：`Test Files 2 passed (2)`、`Tests 16 passed (16)`、EXIT=0。夹具 `@vectors/smoke_levels.json`（由 `laiyipao/server/cmd/vectors` 从 Go 侧真相源导出，非写死的随机关卡内容；`seed=12345` 固定）。

两套逐关日志各 100 行、逐关一致，摘要：

- 3 星 96 关；非 3 星 4 关：
  - 关 68 won 123.3s 杀 59/59 漏 0 命中 51% star=2
  - 关 82 won 257.6s 杀 57/65 漏 8 命中 70% hp 36.1% star=1
  - 关 96 lost 412.9s 杀 64/65 漏 97 命中 76% hp 0% star=2（唯一 lost）
  - 关 99 won 301.9s 杀 69/71 漏 95 命中 71% hp 31.3% star=2
- 关 95 won 222.3s、关 97 won 359.1s → 关 96 单点墙。
- 汇总：`won 99 / lost 1，平均 177s，最长 413.8s`（关 100）。
- 命中率最低为关 34 的 30%（阈值 0.25，无挂死征兆）。

完整逐关原始输出见本任务运行日志（100 行 × 2 套）；此处只登记结论与非 3 星关，不复制全部随关卡面数据。

## 四、门禁（全部 EXIT=0）

| 命令 | 结果 |
|---|---|
| `cd laiyipao/miniapp && npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts` | 2 files / 16 tests passed，EXIT=0 |
| `cd laiyipao/server && go run ./cmd/vectors -check` | 三份导出 OK（reaction_specs 7 条、smoke_levels 6 关、level_seeds 100 关），EXIT=0 |
| `cd laiyipao/miniapp && npm run type-check` | vue-tsc EXIT=0 |
| `cd laiyipao/miniapp && npm run type-check:test` | tsc EXIT=0 |
| `cd laiyipao/miniapp && npm test`（全量） | 308 passed \| 1 skipped（309 文件）、2733 passed \| 2 skipped（2735 测试），EXIT=0 |
| `cd 仓库根 && node scripts/check-docs-integrity.mjs` | 58 solutions / 58 module、失效 0、.tmp-* 0，EXIT=0 |

## 五、复现命令清单

```
# 1) 基线重跑（核心证据）
cd laiyipao/miniapp
npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts

# 2) server 夹具一致性（确认基线夹具非写死、由 Go 真相源导出）
cd laiyipao/server && go run ./cmd/vectors -check

# 3) miniapp 门禁
cd laiyipao/miniapp && npm run type-check && npm run type-check:test && npm test

# 4) 文档完整性
node scripts/check-docs-integrity.mjs
```

## 六、纪律声明

- 未改任何产品/测试代码，未改审计文档，未新增/修改基线断言（已由 t642/t647 钉死且正确，不重复改已完成的工作）。
- 未写死随机关卡内容；基线取自 Go 真相源导出的 `@vectors/smoke_levels.json`，`seed` 固定，结果确定性可复现。
- 未碰 `.local.keys`，未执行任何 git 操作。
- 本 note 只含仓库相对路径与确定性数据，不含密钥/令牌/口令/真实域名 IP/主机名/个人姓名邮箱/本机绝对路径，符合 AGENTS.md「Secrets & Environment Data」约束。
