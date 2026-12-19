# miniapp 分包第二批：rank / skins / verify 迁入 + share 暂缓（t539）

- 日期：2026-12-19
- 任务：t539（attempt 2，attempt_id dd185ad5-b868-4d56-bd48-b8f4091efec5）
- 范围：`laiyipao/miniapp`
- 结论：rank / skins / verify 三页全部迁入 `subPackages/extra`；share 本轮明确暂缓（原因见 §4）；降级路径补齐提示；新增结构守卫与注入反证。

## 1. 重新核验引用数（以当前工作树为准）

`pages/<name>/` 在其它文件里的命中行数 / 命中文件数：

| 页面 | refs / files | 说明 |
|---|---|---|
| share | 2 / 2 | `battle.vue` import `ShareChallengeCard` + `shareInvite.ts` 落地路径 |
| rank | 17 / 13 | 运行时 2 处：首页菜单、`utils/share.ts` 分享路径 |
| skins | 23 / 15 | 运行时 1 处：首页菜单 |
| verify | 24 / 17 | 运行时 3 处：首页菜单、`battles.vue`、`me.vue` |

引用的大头是测试里对页面源码路径的硬编码，不是页面之间的 import；三页都没有被主包模块 import，因此可以整体迁走。

## 2. 迁移改动

- 物理移动（页面 + 页面自带测试）：
  - `src/pages/rank/{rank.vue,rank.test.ts}` → `src/subPackages/extra/pages/rank/`
  - `src/pages/skins/{skins.vue,skins_fresh_load.test.ts}` → `src/subPackages/extra/pages/skins/`
  - `src/pages/verify/{verify.vue,verify.test.ts,verify_inflight.test.ts,verify_r17_diff.test.ts,verify_build_element_label.test.ts}` → `src/subPackages/extra/pages/verify/`
- 页面自带测试的相对 import 深了两层：`../../test/*` → `../../../../test/*`。
- `src/pages.json`：三页从主包 `pages` 移除，加入 `subPackages[0].pages`（root 仍是 `subPackages/extra`）。
- 跳转点全部改到 `/subPackages/extra/pages/...`：首页菜单（rank/skins/verify）、`battles.vue` 的 `goVerify`、`me.vue` 的 `goVerify`、`utils/share.ts` 的排行分享路径。
- preloadRule：**只保留** `pages/index/index → subPackages/extra` 一条。rank/skins 只从首页进；verify 的入口页（首页/战报/我的）在到达时包已预载，或本身就是按需下载，再挂规则只会增加无谓下载。

## 3. 降级路径（不白屏）

- 首页 `go()`：`navigateTo` 失败 → `uni.showToast('页面加载失败，请检查网络后重试')`，停留原页。
- `battles.vue` / `me.vue` 的 `goVerify()`：失败 → `uni.showToast('验真页加载失败，请检查网络后重试')`，停留原页。
- 分享路径直达分包页时不经过客户端跳转（微信直接落地），客户端无法接管；未额外处理。

## 4. share 暂缓（本轮不做）

`battle.vue`（主包）直接 `import ShareChallengeCard from '@/pages/share/ShareChallengeCard.vue'`。只要这个 import 还在主包，把 share 目录整体迁入分包会把组件重新打回主包，迁移没有收益。正确顺序是先把 `ShareChallengeCard` 提升为主包共享组件（放 `src/components/`），再迁 share 页；本轮聚焦 rank/skins/verify，故记录暂缓。

## 5. 测试同步与新增守卫

- 新增 `src/test/pageSourcePath.ts`：`MOVED_PAGES` + `pageSourcePath(name)`，后续批次只改这一处。
- 新增 `src/test/subpackage_batch2_closure.test.ts`（5 条）：
  1. 三页只在分包注册、主包不再注册；
  2. 首页 preloadRule 预载分包；
  3. 页面文件只在分包路径存在、旧主包目录已删除；
  4. 没有残留指向主包旧地址的跳转/分享路径（扫描全部非测试源码）；
  5. 指向分包页面的 `navigateTo` 都带 `fail` 提示（括号配平后逐段检查）。
- 路径同步：`R564/R566/R568/R570/R572/R574` 键盘契约的 `new URL('./rank/rank.vue')` → `../subPackages/extra/...`；`r104`、`r4SecondaryPages`、`r5H5Pages`、`r6PersonalizedRec` 改为按 `pageSourcePath` 取源码；`visual_system` 改为按 pages.json（主包 + 分包）枚举页面；`micro_interaction_feature`、`z_audit_feature` 的动态循环加映射；`skins_feature` 改为解析 pages.json 的分包注册；`share.test` 的路径不变量从「必须以 /pages/ 开头」改为「必须是 /pages/ 或 /subPackages/ 开头的已注册路径」；`index.test` 三处精确 `toHaveBeenCalledWith({url})` 改为 `objectContaining`（go 现在多了 fail 回调）；`R570` 的 go 函数体守卫改为断言 `url: path` + `fail` 提示。

## 6. 注入反证

删除 `pages.json` 的 `preloadRule` 后，只有守卫的第 2 条红：
`AssertionError: expected undefined to be truthy`（`subpackage_batch2_closure.test.ts`，1 failed / 4 passed）。
还原后 SHA256 前后一致：`1792E3F6D84B7C463FA2C218F0ABA46E2B7D4687442D062E051E5AE5E59EB68D`。

## 7. 门禁

| 命令 | 退出码 |
|---|---|
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test`（全量） | 0（306 passed \| 1 skipped；2718 passed \| 2 skipped） |
| `npm run build:h5`（uni 编译器校验 pages.json 结构） | 0（`DONE Build complete.`） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未 git add/commit/push，未触碰 `.local.keys`。
