# 桌面端状态组件统一：WorkbenchToday / MessageCenter 迁移到共享 AsyncState / EmptyState（t454）

- 日期：2026-12-19
- 范围：`oa4rust/frontend`（desktop 两个视图 + `packages/ui` 的 AsyncState 最小扩展 + 对应契约测试）
- 行为不变：文案、显示条件、交互（重试仍调 `reload` → `invalidateQueries`）都保持；未改数据流、未加依赖、未动 o2-design.css 的 token 层。

## 1. 改动

| 文件 | 改动 |
|---|---|
| `frontend/packages/ui/src/components/AsyncState.vue` | 最小扩展：新增可选 `retryLabel`（默认 `'重试'`）与 `retryable`（默认 `true`）。既有 `AccountManagementView.vue:71-72` 用法不变。 |
| `frontend/apps/desktop/src/views/WorkbenchToday.vue` | 手写 `mc-error-banner`（错误 + 重新加载）→ `<AsyncState v-if="loadError" :error="loadError" retry-label="重新加载" @retry="reload" />`；删除 `.mc-error-banner` CSS。 |
| `frontend/apps/desktop/src/views/MessageCenterView.vue` | 两条页面级错误 banner → `AsyncState`（`loadError` 带 `retry-label="重新加载"`；`markReadError` 传 `:retryable="false"`，因为原本就没有重试按钮）；列表四态（loading / error / empty / 正常）→ `<AsyncState :loading :error @retry>` + `<EmptyState v-if="!rows.length" title="暂无近期消息" />` + `<ul v-else>`；删除 `.mc-state` / `.mc-error-banner` CSS。 |
| `frontend/apps/desktop/src/views/R27.messageCenter.contract.test.ts` | 第 5 条从「手写四态相邻链」改为断言 AsyncState 消费 `loading/error/@retry` + EmptyState 空态 + 正常态 `v-else`；第 7 条的 `role="alert"` 断言改为 `<AsyncState v-if="markReadError"`（role=alert 在共享组件内）。 |
| `frontend/apps/desktop/src/views/StateComponents.contract.test.ts`（新） | 断言两页都含 `<AsyncState` 且不含 `mc-state`/`mc-error-banner`；MessageCenter 含 `<EmptyState`；AsyncState 的默认契约（`retryLabel: '重试'`、`retryable: true`、`role="alert"`、`role="status"`）不变。 |

## 2. 注入反证（字节级还原）

把 WorkbenchToday 的错误分支改回手写 banner：

```
before 3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
 × WorkbenchToday.vue 用共享 AsyncState 且无手写状态 CSS
AssertionError: 必须使用共享 AsyncState: expected '<!-- Copyright (C) 2026 annsshadow --…' to contain '<AsyncState'
 Tests  1 failed | 3 passed (4)
after  3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE
sha256_equal=True
还原后 Tests 全绿（exit 0）
```

## 3. 门禁退出码

| 命令 | 退出码 |
|---|---|
| 受影响 7 个测试文件（StateComponents/R27/R613/R91/R527/markReadDedup/R41） | 0（42 passed） |
| `pnpm exec vitest run`（全量） | 0（354 files / 2647 tests passed） |
| `pnpm typecheck` | 0 |
| `pnpm --filter @oa4rust/desktop build` | 0（built in 2.93s） |

## 4. 未验证 / 限制

- 没有做像素级视觉对比（没有截图标准）；本轮只统一状态组件与样式来源。
- `AsyncState` 的 `retryLabel`/`retryable` 是新 API，但默认值与既有调用完全兼容，已由 `R41.accountManagement`（42 passed 之一）守住。
