# R10 100 关基线重跑（2026-12-20）

## 背景与口径

审计 note `2026-12-15-001-prd-remaining-recon.md` 的 P2 项（行 79-82）要求：R10 在难度/数值改动后重跑 100 关基线，把最终胜负与星分布作为基准记录下来，漂移须显式更新、不许静默掩盖。

- 夹具：`laiyipao/server/testdata/smoke_levels.json`，100 关 / 21 敌人 / 24 技能，`vitest.config.ts:57` 别名 `@vectors` 指向 `server/testdata`。
- 两套测试共享同一夹具：`laiyipao/miniapp/src/game/difficulty.test.ts`（seed=12345）、`laiyipao/miniapp/src/game/no_deadlock.test.ts`（seed=12345，关数前提 `levels.length===100` 见该文件 :130）。
- 星口径：`star_targets.filter(t => score >= t).length`，见 `difficulty.test.ts` 星判定逻辑；`MAX_BATTLE_TICKS=30000`（`engine.ts:371`）。

## 重跑结果（真实数据）

命令：`cd laiyipao/miniapp && npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts --reporter=verbose`

- 2 files / 15 tests passed。
- 星分布：**3 星 96 关、2 星 3 关、1 星 1 关**。
- 胜负：**won 99 / lost 1**，唯一 lost 为第 96 关（= `INTENTIONAL_WALLS` 单点墙，非缺陷）。
- 平均耗时 177s、最长 413.8s；两套测试逐关星分布比对 mismatch = 0。
- 非 3 星关：关 68（2 星）、关 82（1 星）、关 96（2 星 / lost）、关 99（2 星）。

## 漂移判定：这是「显式更新」而非「静默漂移」

- 当前分布 96/3/1 与 `difficulty.test.ts:178-180` 注释一致。
- 审计 D 段与 `docs/projects/laiyipao/05-已知限制.md:96` 记的 **89/7/4** 是 `burn_cloud` 火区（commit `973dbbb0d`，2026-12-15）实施**之前**的旧口径；火区伤害分整体上移使分布确定性变为 96/3/1。
- Git 佐证：commit `55b9af5ef`（2026-12-19）已把 `difficulty.test.ts` 注释 89/7/4 → 96/3/1；commit `e7b3b9f78`（12-16）的「未漂移」只对当时成立；`05-已知限制.md:96` 最后改动为 `15b075936`（2026-10-20），仍停留在 89/7/4。
- 结论：真实代码/测试早已是 96/3/1，本次只是把文档旧口径订正过来，属 R10 要求的「显式更新」。

## 改动（仅两处 + 本 note）

1. `laiyipao/miniapp/src/game/no_deadlock.test.ts`：在「基线数据」describe 末尾新增第 16 条断言 `it('R10 基线：默认构筑的星分布与胜负口径（漂移须显式更新，不许静默掩盖）')`，钉住 `{s1:1, s2:3, s3:96}` + lost==[96] + won==99，并附注释说明历史口径与 burn_cloud 分界。今后任何平衡改动引起的漂移都会显式变红，须同步更新而非静默掩盖。
2. `docs/projects/laiyipao/05-已知限制.md`：两处**追加订正**（保留旧记录，不覆盖）—— :96 把 89/7/4 改为 96/3/1 并注明 12-20 重跑；:614-616 后追加「2026-12-20 订正（R10 显式重跑）」段。

## 可证伪性（注入反证）

- 注入：临时把关 1 `star_targets[2]` 由 19503 改为 999999（夹具内唯一匹配，字节写入）。
- 断言 `-t 'R10 基线'` → **RED**，精确报 `expected { s1: 1, s2: 4, s3: 95 } to deeply equal { s1: 1, s2: 3, s3: 96 }`（INJECT_EXIT=1），证明新断言能捕获漂移。
- 还原：fixture SHA256 `0F64213C6F4E9D40A05D70A5C3A61FD23945378959DE3C2BD9128DF726363696` 与基线一致，`git diff` 为空。

## 门禁（全部通过）

- 定向 GREEN（还原后）：`npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts --reporter=dot` → 2 files / 16 tests passed，EXIT=0。
- `npm run type-check:test`（tsc --noEmit -p tsconfig.vitest.json）→ EXIT=0。
- `npm run type-check`（vue-tsc --noEmit -p tsconfig.json）→ EXIT=0。
- `node scripts/check-docs-integrity.mjs`（仓库根）→ 失效 0，DOCS_EXIT=0。
- `npm test`（全量）：
  - 首跑 EXIT=1，307 files 中 1 例红 —— `src/utils/telemetry.test.ts:142` C13 隐私白名单 `expect(serialized).not.toContain('fp')` 误报，随机 event_id `mxunifpm-1-qb11z2` 恰含 `fp` 子串。与本任务改动无关（未碰 telemetry 模块）。
  - 定性：既有 flaky —— 单测该文件 6 次重跑全绿（EXIT=0 ×6），全量重跑 **306 passed / 1 skipped（307 files）、2721 passed / 2 skipped（2723 tests）、EXIT=0**。根因是随机 UUID 与短禁词 `fp` 的字符串子串匹配偶发假红（telemetry.test.ts:117 把 `fp` 列为禁词，:128-142 对整段 `JSON.stringify(q)` 逐词 not.toContain，随机 event_id 偶尔命中）。
  - 处置：如实记录，不掩盖、不越界修无关模块。建议单独开单收紧该断言（只检查 props 值而非整段序列化串）。

## 边界

- 本任务仅重跑并钉住基线、订正文档旧口径，未改任何游戏数值/逻辑代码（difficulty.test.ts 本身无需改，注释早已是 96/3/1）。
- 未 git add / commit / push，未触碰 `.local_keys`，未跨子项目改动。
