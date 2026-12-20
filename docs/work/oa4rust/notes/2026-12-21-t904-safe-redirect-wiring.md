# safeRedirect 接线断言转行为断言（T904）

- 日期：2026-12-21
- 范围：`oa4rust/frontend/packages/core/src/safeRedirect.contract.test.ts`（只改这一份测试）
- 选行：**note 152 第 33 行** `packages/core/src/safeRedirect.contract.test.ts`
  （S 档：61 行 / 2 断言 / 0 变异 / node 纯逻辑）。
- 选它的理由：前 3 支本来就是真调用行为断言，只剩第 4 支对 `LoginScreen.vue` 的源码接线断言；
  `packages/core` 不在当前在途改动里（工作树在途的是 `packages/apis` 与 `packages/sdk`），风险低。

## 0. 顺带记录（未改 note 152，按纪律只记录）

复查清单时实读发现两行已陈旧：第 29 行 `OrganizationSelector.ariaState.contract.test.ts`
（t840 已整族行为化）与第 30 行 `LoginScreen.passwordA11y.contract.test.ts`（已是 SSR 渲染 + DOM 断言）。
建议 captain 下次追加时标注。

## 1. 逐条判断（原 4 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 外源跳转目标（`//evil.example`、`/\evil.example`、`javascript:` 等）一律回落 | 已是行为（真调用 `resolveSafeRedirect`） | 保留 |
| ② 站内深链（含 query/fragment）原样保留 | 已是行为 | 保留 |
| ③ vue-router 可重复 query 值与非字符串入参 | 已是行为 | 保留 |
| ④ 已接进登录页，且旧 `startsWith` 守卫不再存在 | 可行为化 | **改行为**（见 §2）；旧源码断言删除，覆盖者 = 本支挂载用例 |

## 2. 新行为断言

真挂载 `LoginScreen`（jsdom；`vue-router` 替身提供受控 `route.query.redirect` 与记录用的 `replace`，
`@oa4rust/sdk/vue` 的 `login` 替身成功），填用户名口令提交后看**路由实际收到的替换目标**：

- `//evil.example`、`/\evil.example`、`https://evil.example/login` ⇒ 全部 `/dashboard`；
- `/bbs?board=1#top` ⇒ 原样。

旧守卫 `candidate.startsWith('/') && !candidate.startsWith('//')` 恰好会放行 `/\evil.example`
（它以 `/` 开头且不是 `//`），所以这一支同时证明「新 helper 已接线」与「旧守卫已不在」，
不是只测了一个正向包含。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `LoginScreen.vue:210` 的 `resolveSafeRedirect(route.query.redirect)` 注入成
`String(route.query.redirect ?? '')`（旧的裸取值）：

```
× is wired into the login screen: off-origin redirect falls back, in-app deep link kept
AssertionError: unexpected navigation for //evil.example:
  expected [ '//evil.example' ] to deeply equal [ '/dashboard' ]
```

还原后 `LoginScreen.vue` SHA256 前后一致：

```
CFDDA736FCF0E724EB65EBCAFC26D517150DD12EE3DBC92F3355467898EB94B6
```

## 4. 格式无关证明（只改空白）

把 `resolveSafeRedirect(route.query.redirect)` 改成 `resolveSafeRedirect( route.query.redirect )`：

- 挂载行为用例仍 **4 passed**；
- 旧 needle `toContain('resolveSafeRedirect(route.query.redirect)')` 命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `CFDDA736…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/packages/core/src/safeRedirect.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过（首跑曾因 core 的 tsconfig 不认 `.vue` 报 TS2307，已用带理由的 `@ts-expect-error` 收口） |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未编辑 note 152；未碰 `.local.keys`；未 git add/commit/push。
