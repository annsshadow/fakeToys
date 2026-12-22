# 契约测试弱断言排查（第二批）（t578）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 判据不变：断言在「把被测实现改坏」后仍通过 = 弱断言。
- 本批覆盖 5 个文件：ApprovalTaskDetail.assign、R515、R488、R486、R487。

## 1. 每个文件的结论

| 契约文件 | 被断言标签在视图中的出现次数 | 结论 |
|---|---|---|
| `ApprovalTaskDetail.assign.contract.test.ts:46` | `ConfirmDialog` **×2**（转办 :134、退回 :160） | **弱 → 已收紧** |
| `R515.collectPage.contract.test.ts:131/133/136` | `AsyncState` ×1、`DataTable` ×1、`ConfirmDialog` ×1（CollectView.vue） | 合格（最低限度）：删掉标签必红；prop 级注入未跑 |
| `R488.contentWrites.contract.test.ts:71/88` | `ConfirmDialog` ×1（ContentChannelsView / ContentFilesView） | 同上 |
| `R486.contentDocumentsWrite.contract.test.ts:219` | `ConfirmDialog` ×1（ContentDocumentsView） | 同上 |
| `R487.startProcess.contract.test.ts:85` | `XformRuntime` ×1（StartProcessView） | 同上 |

> 出现次数用 `<Tag\b` 实测；同一标签出现多次时，裸断言「删掉一个」仍然绿，是确定的弱断言。

## 2. ApprovalTaskDetail.assign 的收紧（本批唯一实证）

注入：把转办对话框的 `:open="transferConfirmOpen"` 改成 `:open="false"`（该确认框被改坏）。

```
注入后 R:  Tests 全过（exit 0）  ⇒ 原断言 toContain('<ConfirmDialog') 是弱断言
收紧为：
  expect(SRC).toContain(':open="transferConfirmOpen"')
  expect(SRC).toContain('confirm-text="确认指派"')
同一注入下： Tests  1 failed | 2 passed (3)   ⇒ 收紧后能抓到
还原视图后：SHA256 前后一致（sha256_equal=True），3 passed
```

## 3. 本批统计

- 覆盖文件：5
- 已收紧：**1 个文件 / 2 条断言**
- 合格（按最低限度）：4 个文件（标签唯一，删除型注入必红；prop 级注入待下一批）
- 剩余待查：t575 note §1 列表里除上述 5 个之外的文件。

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 全量 `pnpm exec vitest run` | 0 | 2669 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
