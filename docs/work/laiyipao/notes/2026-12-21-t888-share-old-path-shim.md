# share 旧路径兼容 shim（t881 迁移的 30 天 TTL 风险）

- 日期：2026-12-21
- 任务：t888（attempt 3，attempt_id `2cdb39ae-866e-4cd3-9934-6d8c750466e1`）
- 前置：t881（share 落地页独立分包，见 `2026-12-21-t881-miniapp-share-subpackage.md` §5 的未决项）

## 1. 只读取证（改动前）

| 项 | 证据 |
| --- | --- |
| pages.json 分包结构 | 主包 9 页；`subPackages` 为 `subPackages/extra`（13 页）与 `subPackages/share`（1 页 `pages/share/share`）；`preloadRule` 仅 `pages/index/index → subPackages/extra` |
| 新落地页入参 | `src/subPackages/share/pages/share/share.vue` 的 `onLoad(query)` 只消费 `query.share_code`（`shareLanding.ts` 形状校验后调 `POST /share/resolve`） |
| 旧路径原有行为 | t881 之前（t548 起）`/subPackages/extra/pages/share/share` 就是同一个完整落地页；t881 把它整目录移入 `subPackages/share` 并从 extra 取消注册 |
| 谁还在生成路径 | `src/components/share/shareInvite.ts:21` 的 `SHARE_LANDING_PATH` 是唯一拼接点，已是新路径；旧卡片是**历史产物**，30 天 TTL 内仍会打开旧地址 |

结论：旧地址 404 只影响迁移前发出的分享卡片；修复不必恢复落地页，只需旧地址可路由并把 query 交给新页面。

## 2. 方案与决策

- 旧路径必须是**极简重定向壳**：`onLoad` → `uni.redirectTo(新路径 + 原 query)`，不做解析/登录/请求。
- 新路径复用 `SHARE_LANDING_PATH`（`@/components/share/shareInvite`），不另写一份字符串，避免两条路径漂移。
- query 逐项 `encodeURIComponent` 重新编码（uni 的 onLoad 值已解码），保留全部键值与原顺序；数组值逐项展开；无 query 时不拼 `?`。
- `redirectTo` 带 `fail` 提示：分包下载失败或路由异常时不静默白屏。
- shim 注册回 `subPackages/extra`（旧 URL 的 root 决定了它只能在这里），因此同步修订 t881 的闭环守卫：extra 允许且必须保留旧路径，但断言其源码只能是重定向壳（含 `redirectTo`，不得出现 `@/api/client`、`@/store/game`、`shareLanding`）。

## 3. 实际改动

| 文件 | 改动 |
| --- | --- |
| `laiyipao/miniapp/src/subPackages/extra/pages/share/share.vue` | 新增极简 shim 页面：onLoad 取 query → `redirectTo` 新路径，失败 toast |
| `laiyipao/miniapp/src/subPackages/extra/pages/share/shareRedirect.ts` | 新增纯函数 `buildShareLegacyRedirect(query)`：query 原样透传 + 复用 `SHARE_LANDING_PATH` |
| `laiyipao/miniapp/src/subPackages/extra/pages/share/shareRedirect.test.ts` | 新增单测：share_code 透传、未知参数/顺序/编码、无 query、数组值；页面 onLoad 调 redirectTo、失败 toast |
| `laiyipao/miniapp/src/pages.json` | extra 分包新增 `pages/share/share`（标题「分享落地」），与新路径两条路由并存 |
| `laiyipao/miniapp/src/test/subpackage_batch2_closure.test.ts` | t881 断言「share 不应留在 extra」改为「旧路径必须保留 shim，且只能是重定向壳」 |

未改：新落地页 `share.vue`/`shareLanding.ts`、`shareInvite.ts`、`pageSourcePath.ts`（share 的规范位置仍是独立分包）。

## 4. 验证

| 项 | 结果 |
| --- | --- |
| 定向 vitest（shim 测试 + 分包闭环守卫 + share 落地两组既有测试） | 0（4 files / 28 passed） |
| `npm run type-check`（vue-tsc） | 0 |
| `npm run type-check:test`（tsc） | 0 |
| `npm run build:h5` | 0（`DONE Build complete.`） |
| H5 产物两条路由 | `subPackages-extra-pages-share-share.IhOYYenf.js`（shim）+ `subPackages-share-pages-share-share.qiW8hImu.js`（落地页） |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0（58 份 solutions、失效 0、tracked 7593、`.tmp-*` 0、规模指标 5 项） |

## 5. 人工检查清单（真机/开发者工具未验证）

- [ ] 用迁移前生成的分享卡片（旧路径 + `?share_code=...`）打开，应重定向到新落地页并正常跳关。
- [ ] 旧路径无 query 时打开，应落到新页面并提示「无分享码」，而不是 404。
- [ ] 分包 `subPackages/share` 下载失败时，shim 的 fail toast 可读且不白屏。

## 6. 纪律

只改 miniapp 分包相关文件与本 note；未碰 `.local.keys`；未做任何 git 操作。
