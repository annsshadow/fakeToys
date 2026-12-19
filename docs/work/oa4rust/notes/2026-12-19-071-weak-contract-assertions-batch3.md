# 契约测试弱断言排查（第三批：prop 级注入）（t581）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 判据：把被断言组件的**属性**改坏后断言仍绿 = 弱断言（t578 只做了「删掉整个标签」的注入，那不能证明 prop 改坏会红）。
- 方法（自动化、可复现）：对每个 (契约文件, 视图, 标签)，删掉该标签块的**最后一个属性**，跑对应契约；记录退出码；无论结果如何都按原始字节还原并核对 SHA256。

## 1. 结果：5 个文件全部是弱断言，已逐条收紧

| 契约文件 | 视图 / 标签 | 被删属性 | 收紧前 | 收紧后 | 还原 SHA |
|---|---|---|---|---|---|
| `R515.collectPage.contract.test.ts` | CollectView.vue `<DataTable>` | `:rows="pagedRows"` | **绿（弱）** | 红（exit 1） | 一致 |
| `R488.contentWrites.contract.test.ts` | ContentChannelsView.vue `<ConfirmDialog>` | `@cancel="cancelWrite"` | **绿（弱）** | 红（exit 1） | 一致 |
| `R486.contentDocumentsWrite.contract.test.ts` | ContentDocumentsView.vue `<ConfirmDialog>` | `@cancel="cancelWrite"` | **绿（弱）** | 红（exit 1） | 一致 |
| `R487.startProcess.contract.test.ts` | StartProcessView.vue `<XformRuntime>` | `:errors="errors"` | **绿（弱）** | 红（exit 1） | 一致 |
| `R516.draftBox.contract.test.ts` | DraftBoxView.vue `<DataTable>` | `:rows="rows"` | **绿（弱）** | 红（exit 1） | 一致 |

收紧方式：在裸标签断言后追加一条逐字断言，例如

```ts
expect(SRC, 't581: prop 级注入证明裸标签断言不够').toContain(':rows="pagedRows"')
```

四文件收紧后一起跑：`Tests 22 passed`。

## 2. 结论

- t578 里按「标签唯一 ⇒ 删除型注入必红」判为最低限度合格的四项，在 **prop 级注入**下全部是弱的；本批另加 R516，共 **5 个文件已收紧**。
- 这说明「存在该组件」类的断言基本都不能证明属性契约；建议后续批次统一按「逐字属性」收紧。

## 3. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 全量 `pnpm exec vitest run` | 0 | 2669 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 4. 剩余待查

t575 note §1 列表里除已处理的 R41、ApprovalTaskDetail.assign、R515、R488、R486、R487、R516 之外的契约文件。
