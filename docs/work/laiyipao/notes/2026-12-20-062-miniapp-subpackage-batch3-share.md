# miniapp 分包第三批：ShareChallengeCard 解耦 + share 页迁入分包

- 任务：t548（attempt `d6d43a30-d972-4fe5-bb19-66f574fd0ff8`）
- 来源：t539 的第二批暂缓项（`docs/work/laiyipao/notes/2026-12-19-059-miniapp-subpackage-batch2.md`）

## 背景

share 目录里混着两类东西：

- `ShareChallengeCard.vue`（+ `shareInvite.ts`）：主包 `battle.vue` 结算面板直接 import；
- `share.vue`（+ `shareLanding.ts`）：分享码落地页，只从外部链接进入。

直接把整个目录迁进分包，会把组件打回主包（主包 import 分包页 = 反向依赖）。所以顺序必须是先解耦、再迁页。

## 解耦

| 文件 | 去向 | 理由 |
| --- | --- | --- |
| `ShareChallengeCard.vue` | `src/components/share/` | 主包与 share 页都可用的共享组件 |
| `shareInvite.ts` | `src/components/share/` | 只被 ShareChallengeCard 使用，跟着组件走 |
| `ShareChallengeCard.test.ts`、`shareInvite.test.ts`、`t394ShareEntry.contract.test.ts` | `src/components/share/` | 与被测源码同目录；相对 `../../test/*` 深度不变 |

`battle.vue` 改为 `import ShareChallengeCard from '@/components/share/ShareChallengeCard.vue'`。共享组件不 import 任何分包页面。

## 迁页

| 文件 | 去向 |
| --- | --- |
| `share.vue`、`shareLanding.ts`、`shareLanding.test.ts`、`share.test.ts` | `src/subPackages/extra/pages/share/` |

- `src/pages.json`：主包移除 `pages/share/share`，分包 `subPackages/extra` 增加同名条目（标题仍为「分享落地」）。
- `preloadRule` 不变：只 `pages/index/index → subPackages/extra`。
- `SHARE_LANDING_PATH` 改为 `/subPackages/extra/pages/share/share`（`buildShareInviteUrl` 唯一拼接点）。
- 全仓搜 `/pages/share/share`：代码侧只有上述常量与两条测试断言（已同步）；`utils/share.ts` 与后端没有该路径（`git grep` 无命中）。文档里的旧记录按历史保留不动。
- `src/test/pageSourcePath.ts` 的 `MOVED_PAGES` 增加 `share`。

## 守卫与注入反证

扩展 `src/test/subpackage_batch2_closure.test.ts`：

1. `MOVED` 增加 `share`：主包不注册、分包注册；
2. 页面文件只在分包路径存在，旧 `src/pages/share` 目录已删除；
3. 无残留主包旧地址；
4. 指向分包页的 `navigateTo` 都带 `fail`；
5. 新增「主包源码不得反向 import 分包页面」；
6. 新增「ShareChallengeCard 留在主包共享位置，battle 从共享处引用」；
7. preloadRule 形状：键只有 `pages/index/index`。

反证：把 `battle.vue` 的 import 临时改回 `@/subPackages/extra/pages/share/ShareChallengeCard.vue` ⇒ 第 5、6 条变红；还原后 `battle.vue` SHA256 `DEEBC9BA5B7EADDF2F554535FE363EB500FCFD11CE595791C00B56A5E5B6E721` 前后一致。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（306 passed \| 1 skipped；2720 passed \| 2 skipped） |
| `npm run build:h5` | 0（uni 编译器校验 pages.json） |
| `node scripts/check-docs-integrity.mjs` | 0（58 份 solutions，失效 0） |

## 未做

- 未 git add/commit/push。
- 文档中的历史路径（`docs/work/laiyipao/notes/...`）不回改。
