# 战斗表现增强第二批（t447）

日期：2026-12-19
范围：`laiyipao/miniapp/src/render/`、`laiyipao/miniapp/src/test/`；零服务端改动。

## 目标与边界

在 t443 已落地的「表现编排层」（presentation orchestration）基础上做第二批程序化视觉增强：受击爆点、反应三档、连击可视化。硬约束：

- 零规则改动：不改引擎（game/engine.ts）、不改数值、不改 replayHash、不改逻辑时钟。
- `BattleEvent` 没有 `combo` / `immune` 字段，三档与连击**全部从现有字段推导**，绝不反向要求引擎加字段。
- 低动效（`lyp_reduced_motion`）关闭所有强动效，保留伤害数字与音效。
- 不碰 `.local.keys` / 真值；不 git add/commit/push。

## A 部分：页面级集成测试

新增 `src/test/battle_presentation_integration.test.ts`，仿 t421 的装配范式（vi.hoisted spy + FakeRenderer mock `@/render/canvas` + FakeEngine.step 注入 events + mountPage + triggerUniHook(onLoad)）：

- 用例 1：rAF 路径下一次命中 → 渲染器 `applyPresentationCues` 收到含 `damageNumber` 且 `value=123` 的 cue 数组。
- 用例 2：无命中的一帧 → 注入空 cue 数组（区分「静默跳过」与「不调用」两种反向缺陷）。

`npx vitest run src/test/battle_presentation_integration.test.ts` → 2 passed。

> 注：该文件为 t447 的 A 部分交付；本 note 记录的 B 部分改动另在 `presentation.test.ts` / `canvas.test.ts` 补证。

## B 部分：程序化视觉增强

### 1. 反应三档（纯逻辑推导）

`reactionTier(e: Extract<BattleEvent,{type:'reaction'}>): ReactionTier`：

| 档位 | 判据 | 强度 | 颜色 | 时长 | 衰减曲线 |
|---|---|---|---|---|---|
| 2 普通 | `!resisted` | 0.6 | 绿 `#7ee787` | 180ms | 线性 `t` |
| 1 抗性 | `resisted && damage>0` | 0.28 | 灰 `#8b949e` | 120ms | `t²` |
| 0 免疫 | `resisted && damage===0` | 0.12 | 蓝 `#58a6ff` | 70ms | `t³` |

免疫档消失最快，视觉上表达「几乎无效」；颜色冷色化表示「被护盾挡下」。canvas 侧 `REACTION_FLASH_COLOR` / `REACTION_FLASH_LIFE` 两张常量表集中在 `canvas.ts` 文件头，与既有性能常量同区，调整不必回到绘制代码。

### 2. 受击爆点（impactBurst）

命中时新增 `impactBurst` cue（value=伤害，crit 透传）。canvas 以画布中心为锚画 4/6 层同心方环（暴击 6 层、金色），全部 `fillRect`，零 `arc` / `closePath` —— 不碰 t443 之前既有的精确形状计数断言（closePath 精确 5 次 / 1 次、arc≤16、fillRect 计数）。

### 3. 连击可视化（combo）

`PresentationPlanner` 维护 `comboCount`：命中 +1，`kill` / `leak` / `wave_start` / `won` / `lost` 清零。连击数 ≥2 时产 `combo` cue（value=连击数），canvas 画 `min(8, combo)` 条淡入淡出的计数条。

### 4. 性能护栏

- `PresentationCue.tier` 设为可选（`tier?: ReactionTier`），其余 cue 不填；canvas 侧 `c.tier ?? 2` 兜底，兼容 t443 构造的 cue 字面量。
- 对象池复用不变：稳定帧内 cue 对象与结果数组恒复用，零新分配；`planner.dropped` 暴露溢出计数供测试断言。
- 无 cue 时 overlay 零新增 draw call。

## 可证伪测试与注入反证

`presentation.test.ts` 由 9 用例扩到 12 用例，新增/改动：

- 命中 cue 序列改为 `['damageNumber','sound','hitstop','impactBurst']`（首击无 combo）。
- 新增「反应三档：普通>抗性>免疫，强度递减」：既断言 cue.tier/value，也直接断言 `reactionTier()` 纯函数四种输入。
- 新增「连击：连续命中累加，≥2 才产 combo cue，leak/kill 中断清零」。
- 新增「性能护栏：容量内重复 ingest 不新增分配（对象引用与数组恒复用）」。
- 对象池复用测试在两次 hit 之间插入 `leak` 清零，保证两帧 cue 结构一致，隔离 combo 累积干扰。
- reducedMotion 用例加 `not.toContain('impactBurst')` 与 `not.toContain('combo')`。

**注入反证**：临时把 `impactBurst` 产出移到 `if (!this.reducedMotion)` 块外（无视低动效），跑 `presentation.test.ts` → `reducedMotion 关掉顿帧/边缘闪/爆点/连击` 用例变红（EXIT=1，`expected [...] to not include 'impactBurst'`），随后恢复。证明该测试能捕获真实违规，不是空pass。

## 门禁（全部 EXIT=0）

| 命令 | 结果 |
|---|---|
| `npx vitest run src/render/presentation.test.ts src/render/canvas.test.ts` | 2 passed files，58 passed tests |
| `npm run type-check`（vue-tsc） | EXIT=0，无输出 |
| `npm run type-check:test`（tsc） | EXIT=0，无输出 |
| `npm test` | 300 passed \| 1 skipped files（2642 passed \| 2 skipped tests） |
| `node ../../scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项 |

过程中修复的三处类型错误：①`reactionTier()` 用例传 `as BattleEvent` 宽化成 union → 改 `as Extract<BattleEvent,{type:'reaction'}>`；②`PresentationCue.tier` 必填导致 t443 构造的 cue 字面量报错 → 改可选；③canvas `REACTION_FLASH_COLOR[c.tier]` 用 undefined 作索引 → `c.tier ?? 2` 兜底。

## 改动文件

- `src/render/presentation.ts`（三档 + 连击 + impactBurst cue + dropped getter）
- `src/render/presentation.test.ts`（9→12 用例）
- `src/render/canvas.ts`（tier 颜色/时长表 + overlay 三档衰减 + 爆点 + 连击条）
- `src/test/battle_presentation_integration.test.ts`（A 部分新增，2 用例）

未触碰服务端、引擎规则、数值、`.local.keys`；未 git add/commit/push。
