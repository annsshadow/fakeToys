# miniapp UI 视觉 polish 第二期（T456）

- 日期：2026-12-19
- 性质：纯代码视觉 polish，零位图、零数值改动，沿用 t448（第一期）的 `.polish-*` 类与 `--polish-*` 令牌。
- 前置：t448（首页 / 关卡选择 / 结算）已提交；本文件只覆盖**剩余的主要页面**。

## 1. 页面盘点与排序（先盘点后改）

`laiyipao/miniapp/src/pages` 共 23 个页面目录。按「玩家打开频率」排，取前 4 页：

| 序 | 页面 | 频次 | 本期是否做 | 理由 |
|---|---|---|---|---|
| 1 | `me` 个人中心 | 极高 | ✅ | 每次登录都会点；有 KPI 头 + AI 养成诊断 + 多张卡 |
| 2 | `bag` 背包/养成 | 极高 | ✅ | 构筑核心面；KPI 头 + AI 构筑诊断 + 技能/装备多卡 |
| 3 | `shop` 商店 | 高 | ✅ | 消费决策面；KPI 决策台 + AI 推荐 + 商品行 |
| 4 | `rank` 排行榜 | 高 | ✅ | 每期活动都会看；KPI 头 + AI 冲榜提示 + 榜单行 |
| 5 | `skills` / `equipment` / `gems` | 高 | ⛔ | 与 `bag` 同族、结构相近，留到有实际增量时再做 |
| 6 | `battles` / `mail` / `announcements` | 中 | ⛔ | 列表型，polish 增量小 |
| 7 | `enemies` / `reactions` / `mastery` | 中 | ⛔ | 图鉴型，已在 t448 的体系外延清单里记录 |
| 8 | `login` / `signin` / `share` / `verify` / `endgame` / `skins` | 低-入口 | ⛔ | 进入即离开，不做重复劳动 |

## 2. 改动清单（复用 t448 体系，不新造）

统一落在每页的「KPI 头 + AI 卡」这两块（它们是每页真正的视觉焦点）：

| 页面 | 改动 |
|---|---|
| `src/pages/me/me.vue:18` | `r3-kpi r4-kpi r4-enter` + `polish-surface polish-lift polish-rise` |
| `src/pages/me/me.vue:27` | `r3-ai r4-ai r4-enter` + `polish-surface polish-rise` |
| `src/pages/bag/bag.vue:16` | 同上（KPI） |
| `src/pages/bag/bag.vue:25` | 同上（AI 卡） |
| `src/pages/shop/shop.vue:31` | 同上（KPI 决策台） |
| `src/pages/shop/shop.vue:52` | 同上（AI 推荐） |
| `src/pages/shop/shop.vue:101` | `shop-row list-row` + `polish-press`（可点商品行） |
| `src/pages/rank/rank.vue:4` | 同上（KPI） |
| `src/pages/rank/rank.vue:13` | 同上（AI 冲榜） |
| `src/pages/rank/rank.vue:90` | `medal` + `polish-star`（前三名奖牌高光） |

- **没有新增令牌**：t448 的 8 个类足够；`common.css` / `tokens.css` 本期的 polish 段未改。
- 锁定/不可用态没有降亮度（本期的元素都不涉及锁定态；沿用第一期「只叠纹底不降亮度」的口径）。
- 刻意**没做** `r3-ai-cta` 的按压类：`src/styles/r109PriorityCtaKeyboard.contract.test.ts` 按 `class="r3-ai-cta"`
  逐字定位 10 处 CTA 并验 handler 签名；为一次微交互去改这份跨 10 页的契约，收益不抵风险。

## 3. 契约测试扩展（不放水）

`src/styles/polish.contract.test.ts` 从 8 支扩到 **17 支**：

- 新增 `phaseTwo` 源读取（shop / rank / bag / me），逐页断言：
  KPI 头同时有 `polish-surface` / `polish-lift` / `polish-rise`；AI 卡有 `polish-surface` / `polish-rise`。
- 另加一支：排行榜奖牌 `class="medal polish-star"`、商城可点行 `class="shop-row list-row polish-press"`。
- reduced-motion 关断沿用第一期的逐类断言（同一批类，不重复新判据）。

## 4. 注入反证（精确红 + 还原 SHA 一致）

对 `src/pages/shop/shop.vue` 去掉 KPI 的 `polish-rise`：

```
× shop：KPI 头有表面 + 抬升 + 入场
AssertionError: shop: expected '<template>\n  <!-- 2026-11-16：之前根节点是全…'
  to match /class="r3-kpi[^"]*polish-rise/
```

还原前后文件 SHA256 **逐字节相同**：

```
before: E4E31F60FE3FE78C63F762282AAA22D1AA6FCDB98B895502D16B86EB66CBF32F
after : E4E31F60FE3FE78C63F762282AAA22D1AA6FCDB98B895502D16B86EB66CBF32F
```

还原后契约测试回到 17 passed。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `npm run type-check`（vue-tsc） | EXIT=0 |
| `npm run type-check:test` | EXIT=0 |
| `npm test`（全量） | EXIT=0：Test Files **300 passed / 1 skipped**；Tests **2651 passed / 2 skipped** |
| 定向（四页 + polish + R109） | EXIT=0：31 files / 179 passed；四页族 30 files / 163 passed |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 6. 未做 / 边界

- 不做分包、图集贴图、音频转码（t444 已列，另立单）。
- 不改游戏数值/规则、不改版式结构、不动战斗 canvas。
- 未碰 `.local.keys`，未 git add/commit/push。
