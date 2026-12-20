# miniapp 分包第二批：share 落地页独立分包

- 日期：2026-12-21
- 任务：t881（attempt 2，attempt_id `82739254-76df-4d30-8315-3b1bb23fa7f3`；attempt 1 被改派）
- 来源：round4 调研候选 #3 `docs/work/cross/research/2026-12-21-next-evolution-candidates/round4-full-repo-and-online.md`

## 1. 只读盘点（改动前）

| 项 | 证据 |
| --- | --- |
| pages.json | 主包 9 页；`subPackages` 只有 `subPackages/extra`（13 页）；`preloadRule` 只有 `pages/index/index → subPackages/extra`（network all） |
| share 当前归属 | 已在 `subPackages/extra/pages/share/`（t548 迁入，`c8c3d9946`）；ShareChallengeCard 已提升为主包共享组件 |
| 主包是否还含 share | 否。主包 `pages` 无 share；`src/pages/share/` 目录不存在（守卫测试 `src/test/subpackage_batch2_closure.test.ts` 持续校验） |
| share 依赖闭包 | `share.vue` 只 import `vue`、`@dcloudio/uni-app`、`@/api/client`、`@/store/game`、`./shareLanding`；无自定义组件。测试只依赖 `@/test/*` |
| share 体积 | 页面目录非测试源码 5,317 字节（note 072 口径：`.vue`/`.ts`，排除 `*.test.ts`） |
| extra 体积 | 241,166 字节（note 072） |
| 进入场景 | 分享卡片链接（外部）→ 落地页 → `redirectTo('/pages/stage/stage?level=N')`（stage 在主包）。应用内没有任何跳转到 share 的入口 |

结论：round4 候选 #3 的原始障碍（share 被主包 battle.vue 直接 import）已在 t548 解除；主包体积下降这一目标已由既有批次达成，本单能做的进一步优化是把 share 从 extra 中独立出来。

## 2. 规划与决策

- 独立分包 `subPackages/share`，只放 share 页及其本地纯函数。
- 收益：分享卡片是唯一「从站外直接进入」的入口。share 留在 extra 时，这类用户要下载整个 extra（13 页）才能解析一个分享码；独立后只需主包 + 一个几 KB 的包。
- 与 note 072（第二分包评估：不拆）的冲突：072 的门槛是「某域冷门且体积明显」，按源码体积算 share 只有 5,317 字节。本单的不同点是：share 的下载成本不是它自己的体积，而是它所在整包 extra 的体积，且它从不经过首页（无法靠 index 预载规避）。按 captain 本单的明确指派，对 share 单独执行。
- preloadRule：不新增。share 没有应用内入口可供预载；给 `pages/index/index` 预载 share 只会让所有普通启动多下一个小包。保留 `index → extra` 不变。
- 不拆 rollback/其它页；不动 extra 的其余 12 页。

## 3. 实际改动

| 文件 | 改动 |
| --- | --- |
| `src/subPackages/share/pages/share/{share.vue,shareLanding.ts,share.test.ts,shareLanding.test.ts}` | 从 `src/subPackages/extra/pages/share/` 原样移入（相对 import 深度不变） |
| `src/pages.json` | extra 中删除 share 项；新增 `subPackages` 根 `subPackages/share` 注册 `pages/share/share`（标题「分享落地」不变） |
| `src/components/share/shareInvite.ts` | `SHARE_LANDING_PATH` → `/subPackages/share/pages/share/share`；注释同步 |
| `src/components/share/ShareChallengeCard.test.ts` | 剪贴板 payload 断言同步新路径 |
| `src/test/pageSourcePath.ts` | `MOVED_PAGES` 去掉 share；新增 `INDEPENDENT_PAGES` 映射到独立分包 |
| `src/test/subpackage_batch2_closure.test.ts` | extra 的 MOVED 去掉 share；新增 share 独立包的存在/不重复注册断言；残留路径检查改为「必须紧跟在某个已注册分包 root 之后」（不再写死 extra） |

未改：`src/test/micro_interaction_feature.test.ts`、`src/test/z_audit_feature.test.ts` 里的本地 MOVED 集合——它们从未读取 share，改动只会扩大 diff。

## 4. 验证

| 项 | 结果 |
| --- | --- |
| pages.json 可解析 | `node -e "JSON.parse(...)"` → OK |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（307 passed \| 1 skipped；2727 passed \| 2 skipped） |
| `npm run build:h5` | 0（`DONE Build complete.`） |
| H5 产物含 share 页面 | `dist/build/h5/assets/`：`subPackages-share-pages-share-share.BNgNM7V_.js`、`share.BR1zFSUv.js`（uni 编译器按 pages.json 解析成功） |
| docs-integrity | 0（58 份 solutions，失效 0，tracked 7587） |

`npx uni build -p mp-weixin` 失败（在本改动之前就失败）：`src/pages/reactions/reactions.vue` 的 `v-aria-native` 是 H5 专用自定义指令，mp 编译器不识别。因此本仓无法产出微信分包产物；分包结构只能由 pages.json + H5 编译器 + 守卫测试验证。这与 note 055 的既有约定一致（「uni 编译器是 pages.json 结构的权威校验」）。

## 5. 人工检查清单（真机/开发者工具未验证）

- [ ] 用微信开发者工具构建 mp-weixin（本仓无 `project.config.json`/appid，且当前源码 mp 构建失败，需先解决 H5-only 指令）后，确认 `subPackages/share` 目录存在、share 页可解析。
- [ ] 从新生成的分享卡片打开落地页：解析分享码并跳到对应关卡。
- [ ] **旧分享链接兼容**：迁移前生成的卡片路径是 `/subPackages/extra/pages/share/share`，30 天 TTL 内打开会 404。本单未加兼容跳转（保持最小改动），需产品决定是否要一个旧路径 shim。
- [ ] 分享码过期（410 / `share_expired`）、无效码（400）、断网三种提示在真机上可读。
- [ ] 亚包并行下载：微信文档（2026-07-04）称支持，但本仓无基础库版本配置，无法核实本环境版本；需在开发者工具/真机确认。
- [ ] 首页启动仍预载 extra，首进 extra 页面速度不变。

## 6. 纪律

只改 miniapp 分包相关文件与本 note；未碰 `.local.keys`；未做任何 git 操作。
