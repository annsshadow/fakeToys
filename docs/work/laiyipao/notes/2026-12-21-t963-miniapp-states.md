# miniapp 四态一致性审计（t963）

日期：2026-12-21
范围：`laiyipao/miniapp`（不碰 laiyipao/server）
任务：t963，attempt `146d7e08-6b4d-4267-8e98-7002161d54ec`

## 结论

- 真缺陷 1 处：`src/pages/index/index.vue` 首页公告拉取失败**完全静默**（只 `console.warn`），
  模板是 `v-if="announcements.length"`，失败时公告区整块消失 —— 与「运营没发公告」不可分，
  也没有重试入口。已最小修复（错误卡 + 重试），并补 vitest。
- 同型候选（有错误文案、无重试）记录在判定表：`mail`、公告列表页、`shop`。
- 未发现可证实的「重复请求」「离开页面后 setData 竞态」新缺陷：`rank` 有 `loadSeq`、
  `me` 防线有 R278 序号守卫、首页公告有 `annInflight` 去重、分享落地页有 `handled` 一次性守卫。
- `me` / `signin` 的若干辅助加载 catch 是静默的，但源码有明确注释说明「辅助信息、不阻断主流程」，
  本轮按「有意静默」记录，不改。

## 方法与覆盖

- 枚举 `src/pages/**` 与 `src/subPackages/**` 的 23 个页面 `.vue`，grep `catch` / `重试|retry` /
  `loading` / `loadError|loadFailed`，再读主流程加载函数与模板分支。
- 判据（任务原文）：请求失败无提示（静默空白）、无重试、重复点击发起多次请求、
  离开页面后 setData 竞态、toast 文案不统一。
- 请求层单点：`src/api/client.ts` 的 `request` 已统一 20s 超时、401 刷新重试、
  断网 `ApiError(0, 'network_error', '无法连接服务器：…')`，页面不需要各自判网络。

## 判定表

| 页面 · 请求 | 加载 | 空 | 错误 | 重试 | 判定 |
| --- | --- | --- | --- | --- | --- |
| `pages/index` · 登录/配置 | `configLoading` 文案 | n/a | `store.loginError` 卡片 | 「重试」按钮 | 通过 |
| `pages/index` · 公告 | 无（卡片不出现） | 有意不画空卡 | **修前仅 console.warn** | **修前无** | 已修 |
| `pages/battle` · 开局 | 画布/面板 | n/a | `startError` 面板（含原因） | 无页内重试（返回选关可重进） | 部分 |
| `pages/battle` · 结算 | 结算中 | n/a | 失败文案 + 「重试上报」（429 倒计时） | 有 | 通过 |
| `pages/battle` · 放弃 | 按钮态 | n/a | toast + 服务端原文 | 守卫后可再点 | 通过 |
| `subPackages/extra/pages/rank` · 榜单 | 加载卡 | 「暂无数据」 | 「榜单加载失败：…」 | 「重试 →」 | 通过（t614） |
| `pages/me` · 防线 | 有 | 有 | `defensesLoadError` + 重试 | 有（R278 序号守卫） | 通过 |
| `pages/me` · 战报/购买/兑换/订单/挑战历史 | 无 | 无 | 静默（注释：辅助信息） | 无 | 有意静默 |
| `pages/me` · 战报详情 | 无 | n/a | 静默清空 | 再点可重试（序号守卫） | 辅助 |
| `pages/battles` · 列表 | 有 | 有 | `loadError` + 重试 | 有 | 通过 |
| `pages/battles` · 详情/加载更多 | 展开态 | n/a | 保留展开态 / toast | 再点 / 按钮保留 | 通过 |
| `pages/bag` · 宝石/预设 | 有 | 有 | 原因 + 重试 | 有 | 通过 |
| `pages/bag` · 装备数据 | 无 | n/a | 静默（辅助） | 无 | 有意静默 |
| `subPackages/extra/pages/mail` · 邮件 | 「加载中…」 | 「暂无邮件」 | 「邮件加载失败…」 | 无 | 候选 |
| `subPackages/extra/pages/announcements` · 公告 | 加载卡 | 有 | 失败块 | 无 | 候选 |
| `subPackages/extra/pages/shop` · 商品 | 加载卡 | 无专门分支 | `loadError` 文案 | 无 | 候选 |
| `subPackages/extra/pages/signin` · 日历/状态/离线 | 无 | 缺省兜底 | 静默（注释：辅助） | 无 | 有意静默 |
| `subPackages/share/pages/share` · 分享码 | 「分享解析中…」 | n/a | tip + toast | 无（`handled` 一次性） | 候选（低） |
| share 旧链接壳 · 重定向 | 「正在打开分享…」 | n/a | toast | 无 | 通过 |

未逐一列出的页面（`login` / `stage` / `reactions` / `equipment` / `gems` / `enemies` / `skills` /
`skins` / `verify` / `endgame` / `mastery`）：静态 grep 显示有 toast/错误文案或属于 `/config` 只读图鉴；
本轮没有逐请求深查，按同一方法可继续补表。

## 真缺陷与修法（首页公告）

- 取证：`src/pages/index/index.vue` 的 `loadAnnouncements()` catch 只 `console.warn`；
  模板 `v-if="announcements.length"` 让失败与空态不可分；`annInflight` 只防并发，不提供重来入口。
- 修法：新增 `annError` ref；`loadAnnouncements()` 成功时清空、失败时记录原因（保留已有公告内容不变）；
  模板在公告卡后新增 `role="alert"` 的错误卡，含「重试 →」（`@click` / `@keydown.enter` /
  `@keydown.space.prevent` 都调 `loadAnnouncements()`）。
- 测试：`src/pages/index/index.test.ts` 新增「公告拉取失败且无内容 → 显示失败原因与重试入口；
  重试成功后错误消失并渲染公告」：先 `mockRejectedValueOnce`，断言错误卡文本与无「全部 0 条」；
  再点重试，断言请求第 2 次、错误卡消失、公告渲染。

## 注入反证

把 catch 里的 `annError.value = (e as Error)?.message || '请稍后重试'` 改成 `annError.value = ''`
（等价于修前的用户可见行为：不显示任何失败信息）：

- 结果：`index.test.ts` 28 条中 **1 failed | 27 passed**，只有新用例红，
  原文 `AssertionError: expected false to be true`（`.ann-error` 不存在）。
- 还原后 `src/pages/index/index.vue` SHA256 前后一致：
  `1CEE870DB6F0A69CB4C1680E74263D9A833A16524E2A7615C9076408DBF3B5FF`。

## 验证

- 定向：`npx vitest run src/pages/index/index.test.ts` → 28 passed。
- `npm run type-check` → EXIT=0。
- `npm run type-check:test` → EXIT=0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → 58 份 solutions、失效 0、tracked 7738、EXIT=0。
- 未做 git 操作；未触碰 `.local.keys`。
