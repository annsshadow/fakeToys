# miniapp 分包第五批：mastery / shop / announcements 迁入 subPackages/extra

- 任务：t568（attempt `c500c84b-daf5-42da-b84f-62d0f4203d73`）
- 前序：t537 mail、t539 rank/skins/verify、t548 share、t560 endgame/signin

## 只读盘点

主包剩余页面的外部路径引用（`src` 内除本页目录外的 `/pages/<name>/<name>` 命中数）与页面 `.vue` 的 import 数：

| 页面 | 目录文件 | 路径引用 | 被 import |
| --- | ---: | ---: | ---: |
| `pages/login/login` | 2 | 17 | 0 |
| `pages/mastery/mastery` | 3 | 22 | 1（仅测试） |
| `pages/shop/shop` | 5 | 24 | 1（仅测试） |
| `pages/announcements/announcements` | 2 | 26 | 0 |
| 其余 | | 29–65 | |

## 选择

迁：`mastery`、`shop`、`announcements`。

- `login` 引用最少，但未登录冷启动第一步就可能 `reLaunch` 到登录页，放主包避免首启先下载分包 → 不迁，理由记录在此。
- 三个被迁页面都没有被主包组件 import（只有测试 import 页面组件），无需解耦。
- gems / enemies / skills / reactions / equipment / me 等引用更多，留待后续批次。

## 改动

- 三个目录整体迁入 `src/subPackages/extra/pages/`（含各自测试），测试内 `../../test/*`、`../../testkit/*` 相对深度 +2。
- `src/pages.json`：主包移除三条，分包 `subPackages/extra` 增加三条（标题不变）。
- 全仓路径同步（36 个文件）：`pages/<name>/<name>` → `subPackages/extra/pages/<name>/<name>`，含 `index.vue` 菜单与 `_shared/r12GrowthPriority.ts` 的跳转目标、styles 契约、feature 测试、`pageSourcePath.ts` 与守卫 `MOVED`。
- 分包下载失败不静默：`index.vue` 公告入口、`bag.vue`/`gems.vue` 商城入口的 `navigateTo` 补 `fail` toast（守卫要求指向分包页的 `navigateTo` 必须带 `fail`）。`gems.vue` 用「网络异常，请稍后重试」，避免与 R3 空态文案契约里的裸「加载失败」字面冲突。

## 守卫与注入反证

`subpackage_batch2_closure.test.ts` 的 `MOVED` 现为 9 页（rank/skins/verify/share/endgame/signin/mastery/shop/announcements），继续断言：主包/分包注册归属、页面文件只在分包、无残留旧地址、指向分包页的 `navigateTo` 必须带 `fail`、主包不得反向 import 分包、共享组件位置、`preloadRule` 形状（只 `pages/index/index`）。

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
- `login` 留在主包（首启路径），其余高引用页留待后续。
