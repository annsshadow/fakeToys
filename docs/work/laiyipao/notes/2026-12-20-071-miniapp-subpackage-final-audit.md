# miniapp 分包收口：主包终态、体积证据、preloadRule 与守卫终态

- 任务：t586（attempt `c9dd266f-cb28-41e1-a1c9-b075c6dbee0e`）
- 背景：分包六批（t537 mail / t539 rank-skins-verify / t548 share / t560 endgame-signin / t568 mastery-shop-announcements / t574 gems-enemies-skills）已完成并提交

## 1) 主包终态盘点

`src/pages.json` 主包剩 9 页：

| 页面 | 留下的理由 | 证据 |
| --- | --- | --- |
| `pages/index/index` | 启动首页 + reLaunch 目标 | pages.json 首项；`login.vue:192`、`me.vue:1365` reLaunch 到它 |
| `pages/login/login` | 未登录冷启动/reLaunch | `me.vue:1363`、`game.ts:312` reLaunch 到它 |
| `pages/stage/stage` | 核心战斗会话入口 | `bag.vue:1423`、`battles.vue:864/865/970`、推荐模块跳它；每局必经 |
| `pages/battle/battle` | 核心循环、最高频 | `stage` 进入；承载分享/终局入口 |
| `pages/me/me` | 主枢纽 | `index.vue:455` 进入；`me.vue` 自身发起 reLaunch |
| `pages/bag/bag` | 次级页，主包内被 `index.vue:444/688/692` 与推荐模块引用 | 也可从 `bag` 自身进入 |
| `pages/equipment/equipment` | 次级页 | `index.vue:466/691`、`stage.vue:627` 进入 |
| `pages/reactions/reactions` | 次级页 | `index.vue` 多处、`r12GrowthPriority.ts:42` 进入 |
| `pages/battles/battles` | 次级页 | `index.vue:452`、`reactions.vue:538`、分包内 `announcements.vue:220`/`verify.vue:304` 进入 |

结论：首启/reLaunch/核心会话页（index、login、stage、battle、me）必须留主包；其余 4 页是次级页，技术上可迁，但见第 3 节的 preload 口径，迁移并不减少首启总下载，留待 preload 策略变化后再迁。**核心路径主包已最小化。**

## 2) 体积证据

口径：源码统计，页面目录内 `.vue`/`.ts`/`.css`/`.json` 且排除 `*.test.ts` 的字节数（mp-weixin 按 `subPackages` 拆包，页面目录是最贴近拆包粒度的口径）。基线取第一批提交 `b8ea91995` 的父提交（第一批前），用 `git ls-tree -r -l` 汇总。

| 指标 | 第一批前 | 现在 |
| --- | ---: | ---: |
| 主包页面源码（`src/pages`） | 829,306 | 594,222 |
| 分包页面源码（`src/subPackages/extra/pages`） | 0 | 241,166 |
| `src` 非测试源码总计 | 1,447,660 | 1,467,948 |
| 分包占 `src` 比例 | 0% | 16.4% |

- 主包页面源码减少 235,084 字节（−28.3%），13 个页面移入分包。
- `src` 总量略增 20,288 字节：六批迁移期间新增守卫/测试同步与少量修复，不是回退。
- 构建产物参考：`dist/build/h5` 共 1,044,933 字节。H5 不按 `subPackages` 拆包，该数只能作总量参考，不能用于主/分包对比；小程序端体积以页面源码口径为准。
- 067、070 note 只记录路径引用数与迁移清单，没有字节数；因此基线用 git 历史重建，而不是引用旧 note 的数字。

## 3) preloadRule

现状：只有一条 `"pages/index/index": { network: all, packages: ["subPackages/extra"] }`。

- 全仓只有一个分包 `subPackages/extra`，不存在“冷门分包”可排除。
- 进入该分包的跳转来源统计（主包源码）：`index.vue` 9 处（菜单 8 + 公告 1），`reactions.vue` 2 处（skills），`me.vue`/`battle.vue`/`battles.vue`/`bag.vue`/`r12GrowthPriority.ts` 各 1 处。
- `index` 是启动首页且是最大入口，从它预载符合访问概率；从其它页预载覆盖更差。
- 代价必须写明：预载意味着每次冷启动都会下载整个 extra（约 241KB 源码口径），即使用户从不打开分包页。若不预载，首次进入任一分包页会多一次下载等待。这是产品取舍，当前保持“预载”，理由是分包页入口多且分散。

## 4) 守卫终态

- `subpackage_batch2_closure.test.ts` 的 `MOVED` 原为 12 页，缺 `mail`（mail 属第一批，早于该守卫，之后一直没补）。本次补为 13 页，与 `pages.json` 分包页数一致。
- `src/test/pageSourcePath.ts` 的 `MOVED_PAGES` 同步补 `mail`。
- 守卫 7 条约束全部通过：分包注册归属、preloadRule 形状、页面文件只在分包、无残留旧地址、指向分包页的 `navigateTo` 带 `fail`、主包不得反向 import 分包、共享组件位置。
- 067–070 note 的批次描述与现状一致（070 记 12 页是当时守卫口径；本 note 说明补齐 mail 后的 13 页）。

## 5) 是否继续迁移

本轮不迁。理由：在 preload 策略下，迁更多次级页只会把字节从主包挪到启动时同样会下载的分包，首启总下载不变，还增加会话中途跨分包边界的次数。若后续决定不预载 extra，则 `bag`/`equipment`/`reactions`/`battles` 可再迁，届时按既有纪律（测试同步 + 注入反证）执行。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（2721 passed \| 2 skipped） |
| `npm run build:h5` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0（58 份 solutions，失效 0） |

## 未做

- 未 git add/commit/push。
- 未迁移更多页面（理由见第 5 节）。
