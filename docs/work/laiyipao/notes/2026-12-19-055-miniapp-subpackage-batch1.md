# miniapp 首个分包 + preloadRule 落地（t537）

- 日期：2026-12-19
- 范围：`laiyipao/miniapp`（`src/pages.json`、`src/pages/endgame/endgame.vue`、`src/pages/mail/**` → `src/subPackages/extra/pages/mail/**`、两个测试）
- 结论：**第一批分包 = 1 个独立页 `mail`**（任务步骤 4 允许的降级路径），其余页面与障碍如实记录在 §4。

## 1. 只读盘点

- `src/pages.json` 共 23 页（全在主包，无 `subPackages`、无 `preloadRule`）。
- 首屏入口链：`pages/index/index`（首页）→ `pages/stage/stage`（关卡）→ `pages/battle/battle`（战斗）→ `pages/endgame/endgame`（结算）。
- 每页外部引用数（`pages/<name>/` 在其它文件里的出现次数 / 命中文件数）：

| 页面 | refs / files | 页面 | refs / files |
|---|---|---|---|
| share | 2 / 2 | rank | 17 / 13 |
| **mail** | **7 / 4** | mastery | 21 / 15 |
| verify | 24 / 17 | signin | 21 / 14 |
| skins | 23 / 15 | enemies | 29 / 19 |
| announcements | 27 / 18 | gems | 27 / 18 |
| shop | 25 / 18 | skills | 37 / 24 |
| reactions | 39 / 23 | equipment | 43 / 25 |
| battles | 44 / 29 | | |

依赖判断：各页只 import 全局的 `src/game/*`、`src/stores/*`、`src/test/*`（没有跨页面 import），所以**分包不会切断页面之间的依赖**；成本主要来自「测试里大量引用页面文件路径」和「相对 import 深度 +1」。

## 2. 实际改动（mail）

- 物理移动：`src/pages/mail/` → `src/subPackages/extra/pages/mail/`（3 个文件）。
- `src/pages.json`：
  - 从主包 `pages` 移除 mail；
  - 新增 `subPackages: [{ root: "subPackages/extra", pages: [{ path: "pages/mail/mail", style: {...} }] }]`；
  - 新增 `preloadRule: { "pages/index/index": { network: "all", packages: ["subPackages/extra"] } }`。
- 相对 import：移动后目录深了 3 层，两个测试里的 `../../test/*` 修正为 `../../../../test/*`（第一次只加了一层，被 type-check 当场抓住，已按真实深度修）。
- 引用同步：`endgame.vue` 的 `/pages/mail/mail` → `/subPackages/extra/pages/mail/mail`；`test/battle_endgame_entry_feature.test.ts`、`test/mail_closure_feature.test.ts` 的路径与断言同步。

## 3. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test`（全量） | 0（Test Files 300 passed \| 1 skipped） |
| `npm run build:h5`（仓库没有 build:mp-weixin，只有 build:h5/build 系） | 0（`DONE Build complete.`） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 4. 剩余页面与障碍（不硬来）

- 其余页面的外部引用在 17–44 次之间、分布在 13–29 个测试文件里，搬一个要把十几个测试的路径一起改；`share`（2 次引用）看似最易，但 `battle.vue` 直接 `import ShareChallengeCard from '@/pages/share/...'`，主包引用分包文件会把它重新打回主包，必须先解耦这个组件才能搬。
- 建议下一批：先把 `ShareChallengeCard` 移到主包共享组件，再搬 `share`；`mail` 之后可按引用数从低到高（rank → skins → verify …）分批。
- 每批都要重跑 `type-check`、`type-check:test`、`npm test`、`build:h5`（uni 编译器是 pages.json 结构的权威校验）。
