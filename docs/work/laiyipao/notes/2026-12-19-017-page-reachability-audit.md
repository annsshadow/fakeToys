# 2026-12-19 laiyipao miniapp 页面可达性 + 按钮闭环系统审计（t400）

## 结论先行

**无可执行缺口，不凑数修复。** 系统化审计覆盖全部 22 页，三类契约缺陷（不可达页、死按钮、跳转断裂）实测均为 0；动态路由 `cta.route` 全部来自服务端硬编码合法路径、自指保护完整、四类盲区扫描干净。契约背景点名的 endgame 盲区已由 t396 修复（battle.vue:1689 真实入口）。本轮零代码改动，仅产出本 note。

## 目标与边界

- 目标：读 pages.json 列全页 → 逐页入口触发点 → 产出「页面 × 入口来源 × 按钮数 × 有处理函数按钮数」矩阵 → 判三类缺陷 → 只修实证缺口中最高价值一批（2-3 处）。
- 边界：只改 `laiyipao/miniapp/`；不碰服务端 / 真值 / git；note 编号顺延 017（016 为 t396 endgame-mail-entry）。
- 去重：读最近 20 篇 notes；t386/t387/t389/t394/t396 已分别完成分享码服务端、落地页、赛季接入、玩家端分享入口、endgame 可达性，本轮不重复。

## 方法

一次性审计脚本 `laiyipao/miniapp/_audit_reachability.cjs`（跑完即删，不留仓库），静态扫描 `src/pages/**/*.vue`（排除 `*.test/*.spec`）：

1. **断裂路由**：所有 `/pages/x/y` 字面量 vs pages.json 注册集。
2. **死按钮**：`@click/@keydown` 绑定标识符 → 本文件 `function name(){}` / `const name=()=>{}` 函数体 → 去注释/空白后判空；未解析项单独列出人工复核。
3. **可达性**：`navigateTo/redirectTo/reLaunch/switchTab` 的 `url:` + `go('/pages/...')` + 首页菜单 `path:` → 目标集合；仅 index（启动）/login（auth 兜底）/share（外部分享落地）为合理隐式入口，**endgame 不豁免**（实证其真实入口）。

脚本输出用 pwsh `node` 执行，三次修正矩阵键拼接后得到完整逐页数据。

## 逐页矩阵（22 页全覆盖）

格式：页面 | 入口来源(file:line) | 按钮数 | 处理函数数

| 页面 | 入口来源 | 按钮 | 处理函数 |
|---|---|---|---|
| index | login.vue:192, me.vue:1361, signin.vue:568（+启动隐式） | 30 | 5 |
| announcements | index.vue:701 | 4 | 1 |
| stage | bag.vue:1420, battle.vue:1727, battles.vue:964, equipment.vue:418, index.vue:705/443, rank.vue:262, share.vue:54 | 17 | 5 |
| battle | battle.vue:1712, stage.vue:796 | 29 | 19 |
| bag | gems.vue:403, index.vue:444/688/692, skills.vue:528 | 37 | 19 |
| mastery | index.vue:448/690 | 6 | 4 |
| reactions | index.vue:317/320/321/463/689 | 21 | 8 |
| enemies | index.vue:464 | 8 | 3 |
| skills | index.vue:465, reactions.vue:470 | 21 | 8 |
| equipment | index.vue:466/691, stage.vue:622 | 21 | 7 |
| gems | index.vue:467 | 8 | 4 |
| skins | index.vue:468 | 4 | 2 |
| battles | announcements.vue:220, battle.vue:1702, index.vue:452, reactions.vue:535, verify.vue:304 | 38 | 12 |
| shop | bag.vue:1287, gems.vue:399, index.vue:447 | 5 | 3 |
| signin | endgame.vue:8, index.vue:449 | 22 | 6 |
| rank | index.vue:453 | 7 | 2 |
| verify | battles.vue:931, index.vue:454, me.vue:1022 | 18 | 7 |
| me | index.vue:455 | 28 | 18 |
| login | me.vue:1359（+auth 兜底隐式） | 1 | 1 |
| mail | endgame.vue:13 | 1 | 1 |
| endgame | **battle.vue:1689（t396 真实入口）** | 2 | 1 |
| share | 外部分享落地隐式 | 0 | 0 |

## 三类缺陷判定

1. **断裂路由**：`[]`。所有 `/pages/x/y` 字面量均注册。
2. **死按钮**：`[]`。handler 引用 138 / 本文件解析函数体 137 / 空函数体 0。唯一未解析项 `battle.vue unlockSfx` 是 `@/audio/sfx` 导入函数（`sfx.ts:115` 非空实现，含用户手势解锁逻辑），非死按钮。
3. **不可达页**：`[]`。22 页中仅 index/login/share 为合理隐式入口，其余 19 页均有真实业务入口；endgame 不豁免仍有 battle.vue:1689。

## 深度复核（脚本盲区，人工证据）

- **动态路由 `cta.route`**：`r6Recommendation.ts:153` 只做类型校验不过滤，但服务端赋值全部硬编码合法路径——`advice_action.go:66/177-178`、`growth_cold_start.go:80/115/137`、`recommendations.go:407/425/432/446/453/462/471/480`（stage/skills/equipment/bag/reactions/gems/shop 均注册页）、`recommendation_impact.go:438-441`。无非法值 → 非实证缺口。
- **自指保护**：`r12GrowthPriority.ts:97-101` `resolveR12Cta(priority, selfRoute)` 判 `priority.hint === selfRoute`，equipment/bag/gems/skills 四页 `r12Go()` 在 self 时执行页内动作（非死按钮）；me.vue 的 DIM_HINT 无 `/pages/me/me`，不可能 self。
- **盲区扫描**：`console.log`（src/pages *.vue）、`TODO|FIXME|待实现|暂不支持|敬请期待`、空 catch `catch{}|catch(()=>{})`、写死分页 `\(1,\s*\d+\)|pageSize|limit:\s*\d+` —— 四项均 No matches。
- **契约背景盲区复核**：t396 已在 battle.vue:478-483 成功结算面板挂「终局与日常 →」按钮 + goEndgame()（:1688-1690）打通 endgame→mail，玩家可领服务端周期补给；首页入口被 mail_closure 契约禁止故不动。本轮确认该入口真实存在且非空。

## 门禁输出

- `npm run type-check`（vue-tsc --noEmit） → EXIT=0
- `node scripts/check-docs-integrity.mjs` → 63 solutions / 失效 0 / .tmp-* 0 / 规模指标 5 项；EXIT=0
- `npx vitest run`（miniapp 全量） → Test Files 296 passed | 1 skipped (297)；Tests 2615 passed | 2 skipped (2617)；EXIT=0

## 改动清单

本轮零代码改动（审计结论为无缺口）。临时脚本 `_audit_reachability.cjs` 已删除，工作树无本任务残留。未 git add/commit/push，未碰服务端与真值文件。
