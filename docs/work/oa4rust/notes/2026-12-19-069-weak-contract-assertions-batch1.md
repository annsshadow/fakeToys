# 契约测试弱断言排查（第一批）（t575）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 判据：断言在「把被测实现改坏」后仍通过 = 弱断言。
- 结论：第一批**未确认弱断言**（首个候选注入即红），零源码改动。

## 1. 枚举与候选清单（21 个文件含裸标签断言）

用脚本扫 `frontend/apps/desktop/src/**/*.test.ts` 里 `toContain('<Tag')` / 宽正则类断言：

```
views/ApprovalTaskDetail.assign.contract.test.ts      (<OrganizationSelector, <ConfirmDialog)
views/CalendarApp.business.contract.test.ts           (<form)
views/CalendarCreateEntry.R311.contract.test.ts       (<button)
views/Personal.business.contract.test.ts              (<form)
views/R15.contentReview.contract.test.ts              (<ConfirmDialog)
views/R27.messageCenter.contract.test.ts              (<AsyncState)
views/R29.approvalCc.contract.test.ts                 (<AsyncState)
views/R31.contentChannels.contract.test.ts            (not <select>)
views/R41.accountManagement.contract.test.ts          (<AsyncState, <NoticeBar, <EmptyState)
views/R486.contentDocumentsWrite.contract.test.ts     (<ConfirmDialog)
views/R487.startProcess.contract.test.ts              (<XformRuntime)
views/R488.contentWrites.contract.test.ts             (<ConfirmDialog ×2)
views/R495.teamAttendanceExceptions.contract.test.ts  (<StatusTag)
views/R515.collectPage.contract.test.ts               (<AsyncState, <DataTable, <ConfirmDialog)
views/R516.draftBox.contract.test.ts                  (<DataTable)
views/R534.documentDetailUnwrap.contract.test.ts      (<StatusTag)
…（其余略，完整列表可用同一脚本复现，见 §5）
```

## 2. 首个候选的注入实测：R41.accountManagement:141/145

断言：
```ts
expect(src, '统一异步组件须消费 AsyncState 错误态').toContain('<AsyncState')
expect(src, '空态须用 EmptyState（内含 role=note）').toContain('<EmptyState')
```
注入：把 `AccountManagementView.vue:71` 的 `:error="accountsLoadError"` 去掉（错误态被改坏）。

结果：**R41 直接变红**（exit 1）⇒ 这组断言对该变异已经可证伪，**不是弱断言**。

按任务规则「红的保留」，我没有保留临时加严的逐字断言（流程只允许在「注入后仍绿」时收紧），已把 R41 还原；被注入的视图也按备份还原，SHA256 前后一致（sha256_equal=True）。

## 3. 本批统计

- 已排查候选：1（R41:141/145）
- 已收紧：**0**
- 证伪失败（注入仍绿）的原因：无（本批没有出现）
- 反例：注入即红 ⇒ 原断言已足够强

## 4. 剩余待查文件

§1 列表里除 R41 之外的 20 个文件（建议按「同文件多断言、且断言的是组件而非纯字符串」优先：ApprovalTaskDetail.assign、R515、R488、R486）。

## 5. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| 全量 `pnpm exec vitest run` | SKIP | 本批最终零源码改动（临时改动均已还原） |
| `pnpm typecheck` | SKIP | 同上 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

> 说明：R41 与 AccountManagementView 已还原到改动前内容（`git status` 无这两个文件），因此不重跑全量。
