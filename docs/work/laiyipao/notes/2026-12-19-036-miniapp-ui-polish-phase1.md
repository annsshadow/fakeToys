# miniapp UI 视觉 polish 第一期（T448）

- 日期：2026-12-19
- 性质：纯代码视觉 polish（样式 / 类名 / 内联 SVG 之外的 CSS 伪元素），**零位图、零数值改动**。
- 依据：t444（`docs/work/laiyipao/notes/2026-12-19-034-miniapp-art-asset-inventory.md`）已确认全仓 0 张贴图，
  视觉面是程序化 canvas + 内联 SVG + CSS 令牌；所以「升级美术资源」的第一期正确落点是样式层。

## 1. 选的三页与理由

| 页 | 位置 | 为什么是它 |
|---|---|---|
| 首页 | `src/pages/index/index.vue` hero 主行动卡（`:247`） | 打开游戏第一眼、唯一强调块；最值得要质感 |
| 关卡选择 | `src/pages/stage/stage.vue` 关卡网格（`:213-260`） | 玩家停留最久的选择面；锁定/首领态天然有多层次 |
| 结算 | `src/pages/battle/battle.vue` 结算 sheet（`:374`） | 一局的终点，成功/失败的情绪峰值；t443 已加表现层，正好接视觉层级 |

## 2. 改动清单

- `src/styles/tokens.css`：新增共享 polish 刻度（`--polish-sheen` / `--polish-glow` /
  `--polish-glow-gold` / `--polish-hatch` / `--polish-sheen-duration`）。页面里不再写魔法颜色。
- `src/styles/common.css`：新增 `.polish-surface` / `.polish-lift` / `.polish-lift-gold` /
  `.polish-sheen`（伪元素扫光）/ `.polish-press`（按压缩放）/ `.polish-rise`（入场）/
  `.polish-locked`（锁定纹底）/ `.polish-star`（星标高光），并带一个
  `@media (prefers-reduced-motion: reduce)` 块把全部动效关断。
  - 锁定态**只叠纹底、不降亮度**：降亮度会把本来刚过 AA 的文字压到门槛以下。
- 三页接线（只加类名，不动结构/数值/规则）：
  - `index.vue:247`：`action-card card-hero tap polish-surface polish-sheen polish-lift polish-press`
  - `stage.vue:217-224`：`level-cell polish-surface polish-press` + 条件类
    `'polish-locked': lv.id > store.unlockedLevel`、`'polish-lift-gold': lv.is_boss`；
    星标容器 `stars polish-star`（`:256`）
  - `battle.vue:374`：`sheet polish-surface polish-rise`；星标 `stars-big polish-star`（`:383`）
- 新守卫 `src/styles/polish.contract.test.ts`（8 支）：令牌存在、共享样式只引用令牌、
  三页结构性使用了新类、每个动效类都在 reduced-motion 块里被关断（括号配对解析，不靠正则偷懒）。
- 连带：`src/pages/battle/battle_r29_live_reaction_timeline.contract.test.ts:106` 的元素定位从
  `class="sheet"` 改成 `class="sheet`（去掉右引号）—— 它要定位的是结算 sheet 这个元素，
  不是 class 列表逐字不变；判据本身（入口在 sheet 内）一字未改。

## 3. 可证伪性（RED → GREEN 原文）

临时去掉结算 sheet 的 polish 类后，守卫当场红：

```
 ❯ src/styles/polish.contract.test.ts (8 tests | 1 failed)
     × 结算面板有入场动画与表面层
AssertionError: expected '<template>\n  <view class="page-root …' to contain 'class="sheet polish-surface polish-ri…'
```

恢复类名后：`8 passed`。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `npm run type-check`（vue-tsc） | EXIT=0 |
| `npm run type-check:test` | EXIT=0 |
| `npm test`（全量 vitest） | EXIT=0：Test Files 300 passed / 1 skipped；Tests **2642 passed / 2 skipped** |
| 定向（三页 + polish 守卫） | EXIT=0：24 files / 319 passed；a11y 两文件 + polish 守卫复跑 27 passed |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

如实记：中间有一次全量在 `R566.stageKeyboardA11y` / `R570.indexKeyboardA11y` 两支定位断言上红，原因是它们按
class 字符串逐字定位被本次追加的 polish 类顶开；已把定位改成类名前缀（判据仍是键盘可达性，一字未松）。
另有 `render/*` 的既有类型错误来自并行成员的未提交改动，它们在本轮收口前已由对方修好，最终 vue-tsc 全绿。

## 5. 未做 / 边界

- 不做分包（t444 已列，另立单）、不做图集贴图（需美术源）、不做音频转码。
- 不改任何游戏数值/规则、不改战斗渲染逻辑（canvas 绘制一行未动）。
- 未碰 `.local.keys`，未 git add/commit/push。
