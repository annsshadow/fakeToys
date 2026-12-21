# miniapp 邮件 / 公告 / 商城错误重试统一（t971）

日期：2026-12-21
任务：t971，attempt 2 `652a9fa3-19ee-4065-8ac9-13dee5118807`
来源：t963 判定表（`docs/work/laiyipao/notes/2026-12-21-t963-miniapp-states.md`）里
「有错误文案、无重试入口」的三个候选页。

## 一、取证（修前）

| 页面 | 错误处理 | 模板 | 失败后能否重试 | 旧数据 |
| --- | --- | --- | --- | --- |
| `laiyipao/miniapp/src/subPackages/extra/pages/mail/mail.vue` | `catch` 只置 `loadFailed = true`，失败原因被吞 | 一行 `邮件加载失败，请稍后重试。` | 不能，只能退出页面再进 | 无（`items` 初始 `[]`，仅 onMounted 拉一次） |
| `laiyipao/miniapp/src/subPackages/extra/pages/announcements/announcements.vue` | `catch` 只置 `loadFailed = true`，无原因 | 失败卡（图标 + 标题 + 固定提示） | 不能 | 无（同上） |
| `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue` | `load()` 保留 `loadError` 且 toast；钱包失败仍静默 | `加载失败：{{ loadError }}` 一行 | 不能（空态反而有「重新加载商城」） | 失败时 `items = []`，旧列表不保留 |

## 二、统一方案（最小）

新增共享组件 `laiyipao/miniapp/src/components/LoadErrorCard.vue`：

- 根节点 `role="alert"`，沿用各页已有的 `.card` / `.empty-block` / `.empty-glyph` / `.card-title`，不改版式；
- props：`title`（默认「加载失败」）、`message`（可选，原样展示服务端/网络原因）；
- 「重试 →」是 `role="button"` + `tabindex="0"`，`click` / `Enter` / `Space` 都 `emit('retry')`。

三页接入：

- `mail.vue`：把 onMounted 内联加载抽成 `loadMails()`，新增 `loadError` 记录原因；
  失败分支换成 `LoadErrorCard`，`@retry="loadMails"`。
- `announcements.vue`：同样抽出 `loadAnnouncements()` 并新增 `loadError`；
  失败卡换成 `LoadErrorCard`，`@retry="loadAnnouncements"`。
- `shop.vue`：错误行换成 `LoadErrorCard`，`@retry="load"`；空态的「重新加载商城」保留。

重试期间页面先把 `loading` 置真，错误卡被加载分支替换，因此不会连点重复请求
（组件本身不再做在途互斥）。

## 三、语义差异（保留）

- 商城钱包拉取失败继续静默（价格已写在每行里，不影响下单判断）：
  `shop.vue` 的 `Promise.all` 两路错误仍独立处理。
- 分享落地页这类一次性页面不接入：`subPackages/.../share.vue` 的 `handled` 是
  一次性守卫，失败后重放同一落地链接没有意义，保留 tip + toast。
- 邮件 `claim` 的单封错误卡（`mail-error`）与本次「列表加载失败」是两层，不动。

## 四、测试

每页一条新用例（失败 → 错误卡 → 点重试 → 再请求一次 → 成功渲染）：

- `src/subPackages/extra/pages/mail/mail_load_retry.test.ts`
- `src/subPackages/extra/pages/announcements/announcements_load_retry.test.ts`
- `src/subPackages/extra/pages/shop/shop_load_retry.test.ts`

先红：组件接入前 3 个用例全红（`expected false to be true`，找不到 `.load-error-card`）；
接入后 3 passed。

既有用例回归：`mail` / `announcements` / `shop` 目录 + `src/test` 下相关文件共
16 个文件、44 条全部通过。其中 `src/test/mail_closure_feature.test.ts` 原先断言源码
`} catch {`，按新行为改为断言 `} catch (e) {` + `loadError.value = (e as Error)?.message`，
并断言全文件只有 2 处 `track(`（不新增上报）。

## 五、注入反证

把 `mail.vue` 的 `@retry="loadMails"` 改成 `@retry="() => {}"`：

- 结果：`1 failed | 2 passed`，只有邮件用例红（另有 2 页不受影响）。
- 还原后 `mail.vue` SHA256 前后一致：
  `7221F5DBF94FB918C6318AAC45B6FDD239E8E57C5CFD9D8D6ACB777702D3997C`。

## 六、门禁

- 定向：`npx vitest run` 三个新文件 → 3 passed。
- `npm run type-check` → EXIT=0。
- `npm run type-check:test` → EXIT=0。
- docs-integrity：仓库根 `node scripts/check-docs-integrity.mjs` → 58 份 solutions、失效 0、
  tracked 7743、EXIT=0。

未做任何 git 操作；未触碰 `.local.keys`。
