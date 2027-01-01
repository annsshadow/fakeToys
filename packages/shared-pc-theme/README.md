# @shared-pc/theme（共享 GLASS 主题包）

五端统一 GLASS 满档主题包：PC 主壳、oa4rust / laiyipao / augmentor 三个子应用与 uni-app H5。零运行时依赖，ES2020，只提供公共层，不改三项目任何业务样式与变量契约。

## 目录

| 路径 | 用途 |
| --- | --- |
| `tokens/tokens.json` | 150 个唯一 `--pct-*` 令牌的真源：几何/暗亮语义/6 场景/玻璃/动效/层级 |
| `tokens/tokens.css` | PC 全量令牌；暗亮各 65 键、6 场景 × 10 槽位 |
| `tokens/tokens.h5.css` | uni-app H5 安全子集（去掉 `color-mix`/`@property`/`backdrop-filter`/渐变/动画） |
| `effects/pc-glass.css` | 极光背景、光晕层、玻璃容器、降级与暂停动效 |
| `effects/effects.css` | 按钮/焦点/过渡/入场效果与 reduced-motion 降级 |
| `components/pct.css` | 顶栏/导航/命令面板/对话框/Toast 等公共布局组件（仅 `.pct-*`） |
| `fx/pct-fx.css` | 按需异步 FX chunk：极光网格、3D tilt、旋转渐变描边、进度流光、数字滚动、品牌时刻、粒子思考态等满档特效 |
| `fx/pct-ui.css` | 按需异步统一皮肤：`.pct-ui` 作用域下 Element Plus / AntD 6 / Naive UI（预留）/ `o2-*` / `ai-*` 反向别名与构件对齐 |
| `fx/loader.js` | `loadPctFx()` / `disposePctFx()`：空闲注入、指针聚光/tilt、IntersectionObserver 离屏即停、reduced-motion/paused 自动兜底 |
| `theme-init.js` | `globalThis.PctTheme`：主题应用、读取、能力探测与 `pct-shell` v1 跨窗口同步 |
| `adapters/*/theme.css`、`adapters/augmentor/theme.ts`、`adapters/h5/theme.css` | 三个子应用与 H5 的薄适配器（只读反向别名，不覆盖业务真源） |
| `scripts/` | 生成与四项自检脚本 |

## 使用

PC 端（主壳或子应用入口）：

```js
import '@shared-pc/theme/tokens/tokens.css';
import '@shared-pc/theme/effects/pc-glass.css';
import '@shared-pc/theme/effects/effects.css';
import '@shared-pc/theme/components/pct.css';
import PctTheme from '@shared-pc/theme'; // 也可 <script src=".../theme-init.js"> 使用 globalThis.PctTheme
PctTheme.applyTheme(null, { theme: 'dark', scene: 'oa' });
const sync = PctTheme.createThemeSync({ appId: 'laiyipao', expectedOrigin: location.origin, target: window.parent });
sync.sendReady({ app: 'laiyipao' });
```

uni-app H5 只引入 `tokens/tokens.h5.css` + `theme-init.js`（不引入玻璃/渐变/动画层）。

五端统一构件与满档特效（异步注入，不阻塞首屏）：

```js
import { loadPctFx } from '@shared-pc/theme/fx/loader.js';
loadPctFx(); // 根容器加 class="pct-ui"；精细指针自动启用聚光/tilt，离屏即停
```

完整构件清单、框架映射与 t11–t14 迁移说明见 `docs/design/unified-component-skin-spec.md`。

主题与场景通过 `<html data-pct-theme="dark|light" data-pct-scene="oa|game|ai" data-pct-paused="true">` 驱动；跨窗口消息协议为 `{ protocol:'pct-shell', version:1, type:'pct:ready|pct:theme-sync|pct:theme-state|pct:navigate|pct:command', id, payload }`，校验 origin、source、version 与消息 id 去重。

## 自检

```bash
node scripts/generate-tokens.mjs   # 由 tokens/tokens.json 生成 tokens.css / tokens.h5.css 并校验 --check
node scripts/build-css.mjs         # 生成 5 份压缩交付 CSS
node scripts/check-all.mjs         # 白名单 + 令牌一致性 + 对比度 + 体积实测记录（无体积上限）
```

四项自检：

1. `check-whitelist.mjs`：仅 `--pct-*` 变量、`.pct-*` 作用域、`!important` 仅自动兜底、H5 安全子集、零依赖 ES2020。
2. `check-tokens.mjs`：JSON / CSS / v4 预览基线 / H5 子集 / 适配器引用完全一致。
3. `check-contrast.mjs`：54 项 WCAG 检查（正文/次要/三级 ≥4.5:1，控件边界 ≥3:1，6 场景 on-accent ≥4.5:1）。
4. `check-budget.mjs`：用户决策 m00833「取消体积预算，只看运行流畅」——只记录各端 gzip 实测与按需异步 chunk（`fx/*`），不设体积上限、不因体积判失败；运行流畅由 `packages/pc-shell` 的 `IntersectionObserver` + `PerformanceObserver` 守卫（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、canvas ≤1、DPR ≤2、离屏即停、0 webfont/0 外链）保障。

当前实测（gzip，仅记录、无上限）：PC 公共核心 8697B、H5 公共核心 3545B；oa4rust 9020B、laiyipao 9088B、augmentor 9468B、h5 3872B；按需 fx 2134B / 2125B / 1994B。
