# miniapp 分包第六批：gems / enemies / skills 迁入 subPackages/extra

- 任务：t574（attempt `60ba9a1c-3103-4ba6-8c21-fd44ff0e7132`；首个 attempt 开工前被改派）
- 前序：t537 mail、t539 rank/skins/verify、t548 share、t560 endgame/signin、t568 mastery/shop/announcements

## 只读盘点

主包剩余页面的外部路径引用（`src` 内除本页目录外的 `/pages/<name>/<name>` 命中数）与页面 `.vue` 的 import 数：

| 页面 | 目录文件 | 路径引用 | 被 import |
| --- | ---: | ---: | ---: |
| `pages/login/login` | 2 | 17 | 0 |
| `pages/gems/gems` | 3 | 26 | 1（仅测试） |
| `pages/enemies/enemies` | 3 | 29 | 1（仅测试） |
| `pages/battle/battle` | 9 | 31 | 3 |
| `pages/skills/skills` | 5 | 39 | 1（仅测试） |
| `pages/reactions/reactions` | 5 | 41 | 2 |
| `pages/equipment/equipment` | 5 | 45 | 1 |
| `pages/battles/battles` | 3 | 48 | 0 |
| `pages/index/index` | 2 | 50 | 0 |
| `pages/stage/stage` | 3 | 51 | 0 |
| `pages/me/me` | 6 | 52 | 0 |
| `pages/bag/bag` | 4 | 65 | 0 |

## 选择

迁：`gems`、`enemies`、`skills`。

- `login` 引用最少，但未登录冷启动第一步就可能 `reLaunch` 到登录页，放主包避免首启先下载分包 → 不迁，理由记录在此。
- 三个被迁页面都没有被主包组件 import（只有测试 import 页面组件），无需解耦。
- battle / reactions / equipment / battles / index / stage / me / bag 引用更多，留待后续批次。

## 改动

- 三个目录整体迁入 `src/subPackages/extra/pages/`（含各自测试，共 11 个文件），测试内 `../../test/*`、`../../testkit/*` 相对深度 +2。
- `src/pages.json`：主包移除三条，分包 `subPackages/extra` 增加三条（标题：宝石图鉴/敌人图鉴/技能图鉴）。
- 全仓路径同步（36 个文件）：`pages/<name>/<name>` → `subPackages/extra/pages/<name>/<name>`，含 `index.vue` 菜单、styles 契约、feature 测试、`pageSourcePath.ts` 与守卫 `MOVED`。
- `gems.vue` / `skills.vue` 的 `selfRoute` 由旧主包地址改为分包地址（分享/自跳目标）。
- 分包下载失败不静默：`reactions.vue` 跳技能图鉴的 `navigateTo` 补 `fail` toast（文案用「页面加载失败：请检查网络后重试」，带冒号以避开 R3 空态契约对裸「加载失败」的禁字面）。

## 守卫与测试同步

- `subpackage_batch2_closure.test.ts` 的 `MOVED` 现为 12 页（rank/skins/verify/share/endgame/signin/mastery/shop/announcements/gems/enemies/skills），继续断言：主包/分包注册归属、页面文件只在分包、无残留旧地址、指向分包页的 `navigateTo` 必须带 `fail`、主包不得反向 import 分包、共享组件位置、`preloadRule` 形状（只 `pages/index/index`）。
- 迁移后全量首跑 12 红，逐个修复动态读源码的测试：
  - `src/pages/R568.enemiesKeyboardA11y.contract.test.ts`：敌人源码 URL 改为分包路径。
  - `src/styles/r112R7CompareKeyboard.contract.test.ts`、`r118R14CompareKeyboard.contract.test.ts`、`r7GrowthCausal.contract.test.ts`、`r7ImpactApply.contract.test.ts`：`readSrc('pages/' + X + '/' + X + '.vue')` → `readSrc(pageSourcePath(X))`。
  - `src/pages/r11NumberFormat.test.ts`：读取器改为 `resolve(process.cwd(), 'src', pageSourcePath(name))`。
  - `src/styles/r6PersonalizedRec.contract.test.ts`：`ctaRoute` 断言正则允许 `subPackages/extra` 前缀。
  - `src/subPackages/extra/pages/skills/skills_r23_coverage.contract.test.ts`：`__dirname` 深两级的路径常量 +2，源码读取改分包路径。
  - `src/test/{enemies,gems,skills}_feature.test.ts`：pages.json 断言改为分别校验 `"root": "subPackages/extra"` 与 `"path": "pages/<name>/<name>"`（分包注册是 root + path 两段，不再有连续全路径字符串）。

## 注入反证

把 `index.vue` 宝石入口临时改回旧主包地址 `/pages/gems/gems` ⇒ 「没有残留指向主包旧地址的跳转/分享路径」变红（仅此一条），报告 `src/pages/index/index.vue: /pages/gems/gems`；还原后 `index.vue` SHA256 `B8A4FCCB04934F1D83DEDF84E0355D8435A2F2C630AEF17B3AF3E178C885E577` 前后一致。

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
