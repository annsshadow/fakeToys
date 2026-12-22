# mocked e2e：公告编辑/删除写操作闭环（t544）

- 日期：2026-12-19
- 扩展：`oa4rust/e2e-mocked/announcement.write.spec.ts`（＋4 条：编辑成功/失败、删除成功/失败）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/announcement.write.spec.ts`

## 1. 取证（AnnouncementAdmin.vue）

| 动作 | 入口 | 端点 / body | 错误出口 |
|---|---|---|---|
| 编辑 | 行内「编辑」（`:80`）→ `#ann-edit-title` / `#ann-edit-content` → 「保存修改」（`:53`，`:disabled="saving"`） | `POST /ai/assemble/control/ann/update` `{id,title,content}`（`:210`） | `editError` → `[data-testid="announcement-edit-error"]`（`:51`） |
| 删除 | 行内「删除」（`:81`）→ 确认面板（`:89`）→ 「确认删除」（`:94`，`:disabled="deleting"`） | `POST /ai/assemble/control/ann/delete/{id}`（`:174`） | `writeError` → `[data-testid="announcement-write-error"]`（`:86`） |

守卫：`saving`（`:208-217`）、`deleting`；列表 `GET /ai/assemble/control/ann/list`（`:133`）。

## 2. 新增断言

- 编辑：在途按钮禁用（用 `.announcement-edit button[type="submit"]` 选择器，避开「保存中…」导致的按名定位漂移）；`expect.poll` 恰好一次 update；body `matchObject({id:'ann-1', title})`；失败显示服务端原文且按钮恢复；成功面板关闭并提示「公告已更新」。
- 删除：确认前 **零请求**；确认后在途禁用；恰好一次 `POST …/ann/delete/ann-1`；失败显示服务端原文。

## 3. 结果

GREEN：`6 passed (7.2s)`（原有 create-ok/create-fail + 新增 4 条）。

**观察（非本改动引入）**：一次全文件跑里 `create-ok` 曾失败，单跑与重跑均通过（时序抖动）；全套 e2e-mocked 里 `content.write` 也出现过同类抖动（单跑 2 passed），以及 `pages.usability.spec.ts`（`test.fixme` 的隔离巡检）因 trace 工件 ENOENT 被报 failed（30 条路由在 mock 下 `#app > *` 8s 未挂载，属既有隔离项，与本改动无关）。

## 4. 注入反证（还原 SHA 一致）

去掉 `saving` 守卫与编辑提交按钮的 `:disabled`（随后按 SHA256 还原一致）：

```
Error: 写请求在途时按钮必须禁用
expect(locator).toBeDisabled() failed
> 201 |     await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
2 failed
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/announcement.write.spec.ts` | EXIT=0（6 passed） |
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
