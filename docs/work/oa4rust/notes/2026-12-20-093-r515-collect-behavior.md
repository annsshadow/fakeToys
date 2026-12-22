# R515 收藏页：源码文本断言 → 行为断言

- 日期：2026-12-20
- 任务：t670（最终由 captain 接管收尾）
- 文件：`oa4rust/frontend/apps/desktop/src/views/CollectView.behavior.contract.test.ts`（新增）

## 1. 做法

真挂载 `CollectView.vue`（jsdom + `createApp` + `vi.mock('@oa4rust/sdk' | '@tanstack/vue-query')`），断言 DOM 与真实请求，而不是读源码文本：

1. 列表真渲染 + 分页 total 取 `rows.length`（25 行 → 「共 25 条」，第 21 行在本页外不可见）；
2. 空数据 → 空态文案；
3. 删除二次确认：确认框文案含「删除后不可恢复」，确认后真实发出 `DELETE /program/collect/delete/c-1`；
4. 403：`PermissionError` → `collectError.ts` 的专属文案「没有权限操作这条收藏」。

## 2. 注入反证（改坏行为必红）

`CollectView.vue` 的 `const total = computed(() => rows.value.length)` 改为 `pagedRows.value.length`：

```
❯ CollectView.behavior.contract.test.ts (4 tests | 1 failed)
    × 列表渲染真实行，分页 total 取 rows.length（不是当前页长度）
  Tests  1 failed | 3 passed (4)
```

还原后 SHA256 = `C08157D98F49FE560BF0E3CE6C5A1CA79AFE810122035422D4AADEB5AE2C7A70`，前后一致。

## 3. 格式无关证明

视图 `data-testid="collect-view"` 改为单引号：行为用例仍 `Tests 4 passed (4)`，文件按字节还原一致。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/CollectView.behavior` | 0（4 passed） |

## 5. 限制

- 本文件只覆盖 R515 一族；同批其它族的转换见各自 note。
