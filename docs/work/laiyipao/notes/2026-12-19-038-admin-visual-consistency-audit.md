# 2026-12-19 038 · laiyipao admin 视觉一致性核查（t452）

## 结论：无可执行缺口（任务前提已过时）

t452 要求「抽设计 token + 三页收口（Dashboard/Levels/Users）+ 微交互」。
只读取证证明：**这三类诉求此前已全部落地**，任务描述的前提「管理端仍无设计 token，高频页各自魔法值」与当前代码不符。
按「宁缺毋滥、前提过时不凑数」的原则（与 t394/t451 同类判例一致），不制造无效改动，不写可证伪测试来凑数。

## 证据表（file:line）

### 1. 设计 token「唯一真源」已存在
- `laiyipao/admin/src/styles/tokens.css:1-103`：文件头自称「PC/admin —— 唯一真源」，版本 `lyp-tokens-v1`；
  - 表面/文本四阶：`:17-29`（`--lyp-bg/panel/panel-2/panel-3/border/shadow`、`--lyp-text/text-2/muted/dim`）；
  - 品牌语义色：`:32-38`（`--lyp-accent/success/warning/danger/info`）；
  - 五元素主色与 soft/ink：`:41-62`（`--el-fire/ice/lightning/corrosion/kinetic` 及 soft/ink 档）；
  - 几何/间距/字阶：`:71-83`（`--lyp-radius/radius-sm/gap-1..4/fs-xs..xl`）；
  - 动效/层级：`:94-102`（`--lyp-motion-fast/base/slow/ease`、`--lyp-z-*`。
  - token 覆盖任务要求的全部 7 类：主色/成功/危险/圆角/阴影/间距/字号。

### 2. Element Plus 主题覆盖 + 共享类 + 微交互已落地
- `laiyipao/admin/src/styles/main.css:2`：`@import './tokens.css'`；
- `main.css:25-76`：`html.dark` 下 Element Plus 结构性变量映射（品牌色/面板/文本/边框）；
- `main.css:112-240`：跨视图共享类 `.page/.page-header/.toolbar/.muted/.num/.hash/.flow-pos/.flow-neg/.danger/.drawer-actions/.table-scroll`；
- `main.css:349-382`：`.el-card/.el-table/.el-alert/.el-drawer/.el-dialog` token 化，其中
  - `:364` `--el-table-row-hover-bg-color: var(--lyp-panel-3)` → **表格行 hover 已统一**；
  - `:350-352` `.el-card` 用 `--lyp-panel`/`--lyp-border-soft`/`--lyp-radius`；
- `main.css:421-438`：`.kpi-label/.kpi-value/.kpi-sub` 统计卡样式；
- `main.css:498-517`：`.skeleton-row/.skeleton-bar` + `@keyframes lyp-skeleton-shimmer` → **骨架屏已实现**；
- `main.css:521-535`：`@keyframes lyp-page-in` 入场 + `.el-button:not(.is-disabled):active` transform scale → **按钮 hover/active 与刷新态已实现**；
- `main.css:385-393` 与 `:471-483`：两处 `prefers-reduced-motion` 全局兜底；
- `main.css:540-565`：`.section-kicker/.kpi-strip/.kpi-main/.kpi-sub-card/.filter-bar/.data-grid/.empty-state/.ai-insight` 等第二批共享类（空态/统计卡对齐已覆盖）。

### 3. 三个目标 View 已收口（颜色 100% token 化，无重复魔法值）
- `DashboardView.vue:555-673`：`<style scoped>` 仅 118 行，全部颜色用 `var(--lyp-*)`；仅有的 `border-radius: 2/4/6px` 是局部装饰尺寸（非颜色魔法值），且不涉及任务要求的 7 类 token；`:257-259` 保留 echarts `resize()`（t48 修复未回归）；
- `LevelsView.vue:740-751`：`<style scoped>` 仅 11 行，注释「toolbar / muted 已收敛到 styles/main.css」，颜色用 `var(--el-*)`；
- `UsersView.vue:844-848`：`<style scoped>` 仅 5 行，注释「toolbar / muted / drawer-actions / flow-pos / flow-neg 已收敛到 styles/main.css」。
- 全 `views/*.vue` grep 真硬编码颜色仅存于**非目标页**：`BattlesView.vue:757-766`（r16 时间线）、`EquipmentView/SkillsView/WikiView` 元素色 JS 常量（与 tokens.css 双端同值的设计映射，非样式魔法值）、`LoginView/WikiView` 少量。均不在本单「三页收口」范围。

### 4. 约束守卫完整
- readonly（t32）：`LevelsView.vue:26,85,161,252,302,424,449`、`UsersView.vue:41,290,317,337,413,665,669,832`、`DashboardView` 为只读页——均完整；
- echarts 尺寸（t48）：`DashboardView.vue:257-259` 三处 `chart?.resize()`——未回归。

## 门禁（基线健康，未改动代码）
- `npm test`（vitest run）：92 files passed，**1029 passed | 2 skipped**，EXIT=0（任务描述的 165 用例基线早已增长至此）；
- `npm run type-check`（vue-tsc --noEmit）：EXIT=0。

## 变更文件
无。本单为只读取证 + 判定，未修改任何代码，未 git add/commit/push，未碰 .local.keys。

## 建议
若 captain 仍希望推进 admin 视觉一致性，可转向**实证存在的**缺口（本单范围外）：
- `BattlesView.vue:757-766` r16 时间线的硬编码 `#7ee787`/`rgba(126,231,135,0.14)` 可替换为 `--lyp-success`/`--el-corrosion-soft`；
- `WikiView.vue:1740,1754,1785,1852,1893` 的 `#58a6ff`/`#79c0ff`/`rgba(0,0,0,0.45)` 可替换为 `--lyp-info`/`--lyp-shadow`。
建议另开任务，并明确「是否允许改动这些页」的边界。
