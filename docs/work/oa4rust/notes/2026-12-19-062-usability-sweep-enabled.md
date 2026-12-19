# 可用性 sweep 转正：登录前置 + 真实断言（t554）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/e2e-mocked/`（新增 `support/session.ts`，重写 `pages.usability.spec.ts`）+ 本 note。零产品代码改动。

## 1. 做了什么

1. **共用登录 helper** `e2e-mocked/support/session.ts`：
   - `mockBackend(context)` 注册在 **context** 级（后开的新页共享），`who` 返回带 `roleList` 的 admin 用户；
   - `loginAsAdmin(page)`：UI 登录（与 `login.write.spec.ts` 同一套），token 落 localStorage，同 context 的新页共享。
2. **sweep 转正**（去掉 `test.fixme`）：先登录，再对 main.ts 的 30 条真实路由逐条**独立开页**，断言：
   - 无 5xx、未被踢回 `/login`、挂载点非空；
   - 无「真实类别」控制台 error（未捕获异常、`TypeError` 等 JS 异常、响应式死循环、重复 key、Vue 未处理错误）；
   - 噪声白名单逐条带理由（静态资源 404、Vue Devtools 提示）；
   - 点击级：主区域首个可见 `button|a` 点击后不得新增真实错误。

## 2. 排查出来的三个真实原因（都是测试脚手架问题，不是产品缺陷）

| 现象 | 根因 | 依据 |
|---|---|---|
| 所有路由 `#app > *` 超时 | 挂载点是 **`#o2-app-root`**，不是 `#app` | `frontend/apps/desktop/index.html:13`、`main.ts:332 app.mount('#o2-app-root')` |
| 所有路由 `goto` 后仍是空页 | `baseURL` 带子路径 `/oa4rust/`，以 `/` 开头的 path 会解析成**站点根**（vite 回「did you mean /oa4rust/...」） | 探针实测 HTML 原文 |
| `/content/recycle`、`/calendar` 报 `TypeError: ...filter is not a function` | catch-all mock 对**列表端点**返回了 `{}`；真实后端返回数组。属 mock 形状噪声，已在 helper 里按路径返回 `[]` 并注释理由 | `allItems.filter` / `allEvents.value.filter` |

⇒ 没有确认任何产品缺陷，因此零产品代码改动、无需 RED→GREEN。

## 3. 注入反证（还原 SHA 一致）

在 `WorkbenchToday.vue` 的 `<script setup>` 首行注入 `throw new Error('t554 injection')`：

```
before 3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
1 failed                         INJECTED=1
after  3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
sha256_equal=True；还原后 1 passed   RESTORED=0
```

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0 | **30 passed** |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2664 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 未确证 / 限制

- 未知类别 error 在更丰富的数据形状下才可能出现；当前 catch-all 下为 0。
- 点击级断言只要求「不抛真实错误」，没有断言每页的可见反馈内容。
- mocked 契约用例不替代真实后端集成（Rust 测试与 live e2e 负责）。
