# 2026-12-19 039 · laiyipao admin 未锁定硬编码色收敛到设计令牌（t455）

## 结论

承接 t452 审计（note 038）：`tokens.css` 是 admin 视觉唯一真源；元素映射色 `ELEMENT_TAG/ELEMENT_COLOR/resistColor` 被 `designTokens.contract.test.ts:79-84` 与 `WikiView.test.ts:303-304` 锁定为设计映射，不得改动。本轮把散落在 `<style>` 段、**未被任何契约锁定**的颜色字面量收敛到令牌，值保持原样、只改来源，不改任何像素值/对比度，不改版式。

全量扫描 `admin/src/**/*.vue` 共 35 处颜色字面量，逐处判定后：
- **契约锁定（跳过）**：`EquipmentView.vue:34-38`、`SkillsView.vue:40-44`、`WikiView.vue:449-453` 的 `ELEMENT_TAG/ELEMENT_COLOR` 五元素色；`WikiView.vue:750-751` 的 `resistColor` 返回值（`#58a6ff`/`#7ee787`）。这些被测试字面量断言锁定，是设计映射而非样式魔法值。
- **var 兜底（任务明确排除）**：`BattlesView.vue:766` `var(--el-color-primary, #409eff)`、`RetentionView.vue:152` `var(--lyp-muted, #8b949e)`。
- **未锁定、已收敛（13 处）**：见下表。

## 替换表（file:line → 旧值 → 新令牌）

值完全一致的直接复用既有语义令牌；值不一致的补 admin 专属语义令牌（tokens.css 新增段），**保持值不变**，绝不降低对比度。

| file:line | 旧值 | 新令牌 | 取值 |
| --- | --- | --- | --- |
| `BattlesView.vue:757` | `rgba(126, 231, 135, 0.14)` | `--lyp-reaction-soft`（新增） | 原值 |
| `BattlesView.vue:758` | `#7ee787` | `--lyp-success`（既有） | 同值 |
| `BattlesView.vue:763` | `#7ee787` | `--lyp-success`（既有） | 同值 |
| `AdminLayout.vue:557` | `#fff` | `--lyp-on-accent`（新增） | `#ffffff` |
| `AdminLayout.vue:624` | `#ff9d6b` | `--lyp-accent-ink`（新增） | 原值 |
| `AdminLayout.vue:783` | `rgba(5, 8, 12, 0.62)` | `--lyp-overlay`（新增） | 原值 |
| `LoginView.vue:141` | `#1a2330` | `--lyp-login-glow`（新增） | 原值 |
| `LoginView.vue:167` | `#fff` | `--lyp-on-accent`（新增） | `#ffffff` |
| `WikiView.vue:1740` | `#58a6ff` | `--lyp-info`（既有） | 同值 |
| `WikiView.vue:1754` | `rgba(0, 0, 0, 0.45)` | `--lyp-shadow-lg`（新增） | 原值 |
| `WikiView.vue:1785` | `#58a6ff` | `--lyp-info`（既有） | 同值 |
| `WikiView.vue:1786` | `#1f6feb55` | `--lyp-info-border`（新增） | 原值 |
| `WikiView.vue:1851` | `#1f6feb26` | `--lyp-info-soft`（新增） | 原值 |
| `WikiView.vue:1852` | `#79c0ff` | `--lyp-info-ink`（新增） | 原值 |
| `WikiView.vue:1888` | `#1f6feb33` | `--lyp-info-focus`（新增） | 原值 |
| `WikiView.vue:1893` | `#58a6ff` | `--lyp-info`（既有） | 同值 |

新增令牌集中在 `tokens.css:104-115`（admin 专属段，与五元素双端同值令牌分开，避免被契约测试的双端一致性断言波及）。`#fff` → `#ffffff` 仅写法归一，颜色值相同。

## 新增守卫（可证伪）

`tests/hardcodedColors.contract.test.ts`（新增）：扫描 `src` 下所有 `.vue` 文件的 `<style>` 段，剥离块注释与 `var(--x, fallback)` 兜底后，断言无 hex / rgb() / hsl() 颜色字面量。JS 常量位于 `<script>` 段，天然不在扫描范围，契约锁定的映射色不受影响。

**注入反证（RED→GREEN）**：
- 将 `WikiView.vue:1893` 的 `outline: 1px solid var(--lyp-info)` 临时改回 `outline: 1px solid #58a6ff`，守卫变红：
  ```
  AssertionError: 未收敛硬编码色：\src\views\WikiView.vue → #58a6ff: expected [ '\src\views\WikiView.vue → #58a6ff' ] to deeply equal []
  Test Files  1 failed (1) / Tests  1 failed (1) / RED_EXIT=1
  ```
- 恢复为令牌后守卫变绿：
  ```
  ✓ tests/hardcodedColors.contract.test.ts (1 test) 11ms
  Test Files  1 passed (1) / Tests  1 passed (1) / GATE_EXIT=0
  ```

## 门禁输出

- 定向视觉测试（守卫 + designTokens + WikiView + textContrast + BattlesView + AdminLayout + LoginView + focusVisible）：8 files / **105 passed**，`VISUAL_EXIT=0`。
- `npm test`：93 files passed，**1030 passed | 2 skipped (1032)**，`NPMTEST_EXIT=0`（基线 038 的 1029 → 1030，新增 1 条守卫）。
- `npm run type-check`（vue-tsc --noEmit）：`TSC_EXIT=0`。
- `node ../../scripts/check-docs-integrity.mjs`：58 份 solutions / 失效 0 / .tmp-* 0 / 规模指标 5 项，`DOC_EXIT=0`。

约束保持：未改 `prefers-reduced-motion`、未改对比度相关令牌（文本四阶/元素 ink/玻璃文本原值未动）、未建新页面、未改版式、未碰 server、未动 git（不 add/commit/push）。

## 变更文件

- `laiyipao/admin/src/styles/tokens.css`（新增 10 个语义令牌）
- `laiyipao/admin/src/views/BattlesView.vue`
- `laiyipao/admin/src/layouts/AdminLayout.vue`
- `laiyipao/admin/src/views/LoginView.vue`
- `laiyipao/admin/src/views/WikiView.vue`
- `laiyipao/admin/tests/hardcodedColors.contract.test.ts`（新增守卫）
