# miniapp 分包第四批：低引用页面迁入 subPackages/extra

- 任务：t560（attempt `b493b341-4308-47fd-9fa5-722f95366522`）
- 前序：t537 mail、t539 rank/skins/verify、t548 share（`2026-12-20-062-miniapp-subpackage-batch3-share.md`）

## 引用统计

按 `src` 内非本页目录的 `/pages/<name>/<name>` 命中数排序（越少越好迁）：

| 页面 | 目录文件数 | 外部引用 |
| --- | ---: | ---: |
| `pages/endgame/endgame` | 1 | 6 |
| `pages/login/login` | 2 | 17 |
| `pages/signin/signin` | 5 | 19 |
| `pages/mastery/mastery` | 3 | 22 |
| … 其余 | | 24–65 |

## 选择

- 迁：`endgame`、`signin`。
- 暂留 `login`：未登录用户冷启动第一步就可能 `reLaunch` 到登录页，放主包避免首启先下载分包；引用虽少但属于启动关键路径。
- `mastery` 及更后面的页面本轮不动（引用更多，收益/风险比低）。

两页都没有被主包组件直接 import（`endgame` 只被 battle 用 URL 跳转，`signin` 只被首页菜单/终局页用 URL 跳转），无需解耦。

## 改动

- 迁入 `src/subPackages/extra/pages/{endgame,signin}/`（含 signin 的 4 个测试）。
- `src/pages.json`：主包移除两条，分包增加两条；`preloadRule` 仍只 `pages/index/index → subPackages/extra`。
- 跳转/分享 path：
  - `battle.vue` 终局入口 → `/subPackages/extra/pages/endgame/endgame`，并补 `fail` toast（分包下载失败不静默）；
  - `endgame.vue` 签到入口、首页菜单签到入口 → `/subPackages/extra/pages/signin/signin`；
  - `e2e/critical-flow.spec.ts` 直接跳转同步。
- 测试路径同步：`pageSourcePath.ts` 的 `MOVED_PAGES`、`subpackage_batch2_closure` 的 `MOVED`、`micro_interaction_feature` / `z_audit_feature` 的本地映射都加 `endgame`/`signin`；R572 契约、stripComments、styles 契约、feature 测试的源码路径改为分包位置；迁走的 signin 测试内 `../../test/*`、`../../testkit/*` 相对深度 +2，`task_scope_entry` 回服务器目录的相对深度也相应修正。

## 守卫与注入反证

`subpackage_batch2_closure.test.ts` 覆盖：主包/分包注册归属、页面文件只在分包、无残留旧地址、指向分包页的 `navigateTo` 必须带 `fail`、主包不得反向 import 分包、`ShareChallengeCard` 留在主包共享位置、`preloadRule` 形状（只 `pages/index/index`）。

反证：把 `battle.vue` 的共享组件 import 临时改成 `@/subPackages/extra/pages/share/ShareChallengeCard.vue` ⇒ 「主包源码不得反向 import 分包页面」与「ShareChallengeCard 留在主包共享位置」两条变红；还原后 `battle.vue` SHA256 `F496382FEC83C33143B7163B6AE54948C30103BEFF63B50F7F7D293EF5CDB59D` 前后一致。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（306 passed \| 1 skipped；2721 passed \| 2 skipped） |
| `npm run build:h5` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0（58 份 solutions，失效 0） |

## 未做

- 未 git add/commit/push。
- `login`、`mastery` 等页留在主包，原因见上。
