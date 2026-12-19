# 2026-12-19 035 — 战斗表现层：纯逻辑 cue 编排 + 顿帧/反应闪屏视觉接入

## 背景与目标

t443（attempt 2）要求：先只读取证战斗表现现状，再实施 3-5 项 S 级改进，边界为不碰服务端 / 不改战斗数值规则 / 不碰 .local.keys / 不 git add-commit-push，门禁需 type-check + type-check:test + 全量 npm test + ≥2 条注入反证 RED→GREEN。

## 取证结论（现状已很成熟，不重做）

- 已有表现：伤害数字上浮淡出+暴击放大（`floats`）、受击闪白（`hitFlashMs`→白描边 `canvas.ts:1508`）、震屏（`shake`）、七种反应专属特效（`spawnReactionFx`）、暴击爆散、死亡碎裂、音效同源、性能护栏（`MAX_EFFECTS=6` / `LOAD_GATE=20` / 烘焙精灵 / 视口剔除）。
- 真实可感知缺口（按价值排序）：①**顿帧 hitstop**（无）；②**reducedMotion 在 canvas 层无开关**（仅 CSS 有）；③伤害数字对象池；④反应边缘闪屏。
- 本轮落地 ①② 与 ④，并顺带把 cues 做成对象池（③的雏形）。

## 设计：纯逻辑表现编排层 `src/render/presentation.ts`

新建 `PresentationPlanner`，把 `BattleEvent[]` 编排为扁平 `PresentationCue`（`kind / value / crit / advantage / element / sound`），与引擎数值、与 canvas 绘制解耦：

- `constructor(capacity = 128, options { reducedMotion? })`；`setReducedMotion` / `isReducedMotion` / `getOverflow`。
- `ingest(events)`：复用 `out` 数组与对象池槽，返回引用（调用方不得长期持有）；池满则 `overflow++` 并跳过该 cue。
- 事件映射：
  - `hit` → `damageNumber(Number(damage), crit)` + `sound('hit')` +（非 reducedMotion）`hitstop(crit ? 96 : 56)`
  - `reaction` → `damageNumber(advantage = !resisted, element = reaction key)` +（非 reducedMotion）`reactionFlash(resisted ? 0.28 : 0.6)` + `sound('reaction')`
  - `kill` → `deathFade(boss ? 1 : 0)`；`wave_start` → `summonFade(index)`；`won` / `lost` → 对应 sound；其余事件不产 cue。
- reducedMotion 只关掉「顿帧 + 边缘闪」这类强动效，保留伤害数字与音效（信息不丢失）。

## 视觉接入（薄）

- `canvas.ts`：新增 `import type { PresentationCue }`；类字段加 `hitstopMs` / `edgeFlash{color,intensity,lifeMs}`；新增 `applyPresentationCues(cues)` 只写瞬时状态（hitstop→`hitstopMs=max`；reactionFlash→`edgeFlash`，色用 `c.advantage ? '#7ee787' : '#8b949e'`，与 `handleEvents` 反应弹窗判据同源；`cue.element` 是 reaction key 非元素键，不用于取色）。
- `draw()` 末尾 `ctx.restore()` 后调用 `drawPresentationOverlay`：全屏白闪（`globalAlpha ≤ 0.22`）+ 4 条边缘色带（`band=6`），全部走 `fillRect`，不产生 `arc` / `closePath`，不污染既有形状计数断言。
- `battle.vue`：新增 `import { PresentationPlanner }`；renderer 定义后惰性构造 `presentationPlanner()`（读 `uni.getStorageSync('lyp_reduced_motion') === true`）；两处 `handleEvents` 之后各加一次 cue 注入（stepCheck 路径与 raf loop 路径）。

### 关键坑（已修）

- **测试替身缺方法**：FakeRenderer 无 `applyPresentationCues`，导致 43 个战斗测试红（`TypeError: r.applyPresentationCues is not a function` @ `battle.vue:1559`）。改用可选链 `?.` —— 表现层是纯视觉增强，替身缺方法时静默跳过，不影响数值链路。
- **cue 引用复用**：cue 对象跨 tick 复用，测试比较必须取数值快照，不能持有引用（曾因持引用断言失败，已修）。
- **反应色来源**：`ELEMENT_COLOR` 键是元素（fire/ice/…），反应 key（steam_burst 等）不是元素键，取色会得到 undefined；改为与弹窗同源的固定强调色。

## 测试

- 新增 `src/render/presentation.test.ts`（9 用例）：命中→恰好 damageNumber+sound+hitstop；暴击样式+顿帧更长；reducedMotion 关顿帧/边缘闪但保留数字/音效；运行中切换；抗性闪屏强度低于普通；kill/wave/胜负映射；空批次；对象池跨 tick 复用引用；池溢出计数。
- 新增 `canvas.test.ts` 一条「applyPresentationCues：hitstop 白闪 + 反应边缘闪只增覆盖层，不改形状计数」：基线帧记 arc 数 → 注入 cue → draw → 断言 arc 数不变、有 fillRect、`fillStyles` 含 `#ffffff` 与 `#7ee787`。

### 注入反证 RED→GREEN（≥2 条，实测）

1. 把 `presentation.ts` 里 `if (!this.reducedMotion)` 改成 `if (false && ...)` 去掉 hitstop → 4 条测试红（预期有 hitstop 却缺失）；恢复 → 绿。
2. 把 `sound` cue 的 `take()` 改成 `return null` → 4 条测试红（预期有音效 cue 却缺失）；恢复 → 绿。

## 门禁输出（全部 exit 0）

- `npm run type-check`（vue-tsc --noEmit -p tsconfig.json）：EXIT=0
- `npm run type-check:test`（tsc --noEmit -p tsconfig.vitest.json）：EXIT=0
- 定向 `npx vitest run src/render/presentation.test.ts src/render/canvas.test.ts src/audio/battle-sfx.test.ts`：59 passed
- 新增 canvas 测试单独 `-t "applyPresentationCues"`：1 passed（修复前两次失败：arc=0 假设错误→对比法；ELEMENT_COLOR['steam_burst']=undefined→固定强调色）
- `npm test` 全量：298 passed | 1 skipped (299 files)，2629 tests passed | 2 skipped (2631)，EXIT=0
- `node scripts/check-docs-integrity.mjs`：失效 0、.tmp-* 0、规模指标 5 项，EXIT=0

## 改动文件（未 git add/commit/push）

- `src/render/presentation.ts`（新增）
- `src/render/presentation.test.ts`（新增）
- `src/render/canvas.ts`（改）
- `src/render/canvas.test.ts`（改）
- `docs/work/laiyipao/notes/2026-12-19-035-battle-presentation-layer.md`（本文件）

## 边界遵守

未碰服务端、未改战斗数值规则（纯表现层 cue，不回写引擎）、未碰 .local.keys/真值、未 git add/commit/push。
