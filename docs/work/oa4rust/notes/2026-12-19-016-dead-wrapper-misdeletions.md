# t384 死包装删除判据复核：6 处误删已最小恢复（t395）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/frontend/packages/apis/src/`（index.ts、domainFacades.ts、deadWrappersRemoved.contract.test.ts）+ 本 note。
- 未碰服务端 / 真值 / git 写操作。

## 1. 删除清单规模

t384 的改动**在工作树**（未提交）：`git diff HEAD -- packages/apis/src/index.ts domainFacades.ts` = **484 删除行 / 40 新增行**。

用结构解析（按对象字面量栈：`service: { method: (...) => ... }`）对 HEAD 与当前文件求集合差：**263 个唯一 `(对象, 方法)` 被删**（任务描述里的 243 是包装条目数；263 是我按 `对象.方法` 去重后得到的数，含同一方法在多个对象下重名的条目）。

## 2. 逐项调用点搜索

方法：从 HEAD 文件里解析出全部 service 对象名（88 个接收者），在前端全量 614 个 `.ts/.vue` 文件（apps/desktop、mobile、packages，排除 node_modules/dist 与 apis 自身）里搜 `接收者.方法(`。

- **29 个 `(接收者, 方法)` 有调用点**。
- 与「真实删除集」求交：**只有 6 个确实被删**；其余 23 个是**误报**——同名方法还存在于**另一个对象**里（例如 `fileAdminService.createFolder` 在 `domainFacades.ts:316` 仍在），t384 删的是重名的另一处。

## 3. 后端路由核对（6 个全部命中）

| 恢复项 | 调用点（示例） | 后端路由 |
|---|---|---|
| `fileApi.fileList` | `mobile/src/pages/doc/doc.vue:57` | `/file/assemble/control/file/list/{id}/next/{count}` 等 |
| `orgApi.groupList` | `mobile/src/pages/contacts/contacts.vue:87` | `/group/list`、`/authentication/group/list` |
| `processApi.completedList` | `mobile/src/pages/process/process.vue:205` | `/processplatform/assemble/surface/taskcompleted/list/my/paging/{page}/size/{size}` |
| `orgPersonService.listLoginAccounts` | `AccountManagementView.vue:113`、`MyTeamView.vue:135`、`OrgDirectoryView.vue:488` | `/person/list/{flag}/next/{count}` |
| `orgPersonService.listTeamAttendanceExceptions` | `MyTeamView.vue:254` | `/attendance/assemble/control/attendancedetail/filter/list` |
| `orgPersonService.resetPersonPassword` | 契约测试 `R563`/`R575` | `/organization/assemble/control/person/{flag}/reset/password` |

判定：**真实调用 + 后端端点存在 ⇒ 误删**，6 个全部恢复（照 HEAD 原文插入，含注释）。

## 4. 守卫与注入反证

`deadWrappersRemoved.contract.test.ts`：
- 把 `['fileApi','fileList']` 从「应已删除」清单移回；
- 「仍被使用的包装保留」组新增 6 条 `expect(typeof ...).toBe('function')`（t392 的 unreadCount 已在）。

注入反证（`listLoginAccounts`）：

```
before sha256 edf2ce0a885c61a87d0817f4fb254b05afc6b31a0e425e1efc29e09b43f83d47
× 仍被使用的包装保留（防误删）
AssertionError: expected 'undefined' to be 'function'
after  sha256 edf2ce0a885c61a87d0817f4fb254b05afc6b31a0e425e1efc29e09b43f83d47
Tests  3 passed (3)
```

## 5. 判据的系统性缺陷（供 captain 参考，不只此一例）

1. **按方法名而不是 `对象.方法` 搜**：同名的另一处会被当成「0 调用」，本次 23 个误报全是这个原因。
2. **路径形态差异**：t392 的 unreadCount（后端真实路由与前端字面量形态不同）。
3. **测试文件算不算调用点**：`resetPersonPassword` 只有契约测试引用，按「含测试文件」口径仍算调用。
4. **typecheck 抓不到**：`pnpm typecheck` 在当前树是绿的（exit 0），因为消费方可能解析到旧的 `dist` 或对象类型宽松；不能把「typecheck 绿」当成「没有误删」。

## 6. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run packages/apis/src` | 0 | 15 files / 389 tests passed |
| `pnpm exec vitest run .../deadWrappersRemoved.contract.test.ts` | 0 | 3 passed（注入时为 1 failed，已还原） |
| `pnpm typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
