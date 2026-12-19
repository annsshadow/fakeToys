# 战斗 R27 进度/AI 解读浮层遮挡：折叠为紧凑单行 + 可展开（t494）

- 日期：2026-12-19
- 范围：`laiyipao/miniapp/src/pages/battle/battle.vue`、`battle_r27_wave_progress.contract.test.ts`
- 数据口径不变：仍来自引擎只读快照 `waveProgressHud()`（`buildWaveProgress`），不进 `replay_hash`，不改引擎数值。

## 1. 取证：改前占用（before）

说明：本环境没有浏览器/真机布局，以下数字按 `battle.vue` 的 CSS 声明逐项算出（rpx：375px 屏时 1rpx = 0.5px），不是截图测量。

| 元素 | CSS（改前） | 行数 | 估算高度 |
|---|---|---|---|
| R27 波次胶囊 `.r27-wave-progress` | `max-height: 52rpx`（battle.vue:3016-3028） | 1 行 | 52rpx ≈ 26px |
| R27 AI 解读 `.r27-ai-note` | `padding: 6rpx 10rpx; gap: 2rpx; line-height: 1.35`（:3035-3039） | 标题 1 + 结论 2 + 依据 2 + CTA 1 + 红线 2 ≈ **8 行** | 文本 ≈ 190rpx + padding 12 + gap 8 ≈ **210rpx ≈ 105px** |
| 合计（顶部浮层） | | | **≈ 268rpx ≈ 134px 高、满宽 375px** ≈ 50,000 px² ≈ 竖屏视口高度的 **20%** |

依据行 17rpx、约 55 个汉字（`依据：引擎 waveProgressHud() 只读快照（当前波 spawns 总数 − 场上存活 − 待出场）；只读派生不进 replay_hash`）在 750rpx 宽里必然折成 2 行；红线行同理。

## 2. 改后（after）

- **默认只留单行摘要**：`AI · <结论>`（`white-space: nowrap; overflow: hidden; text-overflow: ellipsis`）+「展开 ▾ / 收起 ▴」开关；胶囊不变。
  - 摘要 `.r27-ai-summary`：padding 4rpx + 最大字号 19rpx × 1.35 ≈ **30rpx ≈ 15px**。
  - 合计 ≈ 88rpx ≈ **44px**（含胶囊），约 **16,500 px²** → 高度 **下降 ≈ 67%**。
- **点按展开**：完整正文（结论 / 依据 / CTA / 红线 / 关闭）出现在 `.r27-ai-body`，`max-height: 40vh; overflow-y: auto`（展开也绝不超过 40% 屏高，可滚动），并有「关闭 ×」。
- **不拦截战场点击**：`.r27-ai-note { pointer-events: none }`，只有 `.r27-ai-summary` / `.r27-ai-body` / `.r27-ai-close` 是 `auto`。
- **窄屏/横屏不换行挤压**：摘要 `flex-wrap: nowrap` + 单行省略；展开正文是纵向列并限高滚动。
- 无障碍：开关是 `role="button" tabindex="0"` + `@click.stop` + `@keydown.enter`，`aria-label` 随开合变化；关闭同理。**刻意不用 `aria-expanded`**：`r101SemanticA11y.contract.test.ts` 的不变量要求 battle.vue 不出现它（展开态由可见文案 + `data-r27-ai-open` 表达）。

## 3. 测试（先红后绿）

`battle_r27_wave_progress.contract.test.ts` 新增 6 条（默认折叠、开关/关闭/无障碍、依据与红线只在展开体、单行不换行、pointer-events、数据口径不变）。

- **RED（HEAD 版 battle.vue）**：`Test Files 1 failed (1)` / `Tests 5 failed | 27 passed (32)`。
- **GREEN**：`Test Files 1 passed (1)` / `Tests 32 passed (32)`。
- **注入反证**（把 `v-if="r27AiOpen"` 从正文去掉 = 不再默认折叠，SHA256 还原一致）：`Tests 1 failed | 31 passed (32)`。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cd laiyipao/miniapp && npm run type-check` | EXIT=0 |
| `cd laiyipao/miniapp && npm run type-check:test` | EXIT=0 |
| `cd laiyipao/miniapp && npm test`（全量） | EXIT=0：Test Files 300 passed / 1 skipped (301)；Tests 2659 passed / 2 skipped (2661) |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
