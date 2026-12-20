# R585 通讯录「关联登录账号」：源码切片断言转挂载行为断言（T752）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R585.orgPersonLinkAccount.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；冗余删除并注明覆盖者。
- Harness：沿用 `R575.orgPersonLoginAccount.contract.test.ts` 的 OrgDirectoryView 挂载（`createApp` + jsdom；
  模块边界替身 `@oa4rust/sdk` / `@tanstack/vue-query` / `vue-router`）。

## 1. 逐条判断（原 9 个 it）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 1 七个 testid 结构齐全 + 候选账号复用 `listLoginAccounts` | 可行为化 | **改行为**：打开人员抽屉与关联表单后，断言常驻 testid（link / toggle / form / unlink）、账号输入框、`datalist` 选项数 = 候选数，且 `/person/list/-/next/100` 恰好请求 1 次。`error` / `notice` 是条件渲染，分别由 3 / 4 / 5 覆盖。 |
| 2 提交关联调用 `updatePerson(id, { person: account })` | 可行为化（原为切函数体执行） | **改行为**：填 `alice` 提交 ⇒ 恰好一条 `PUT /organization/assemble/control/person/p-1`，body `{ person: 'alice' }`。 |
| 3 空账号不发请求且提示 | 可行为化 | **改行为**：填空白提交 ⇒ 零 PUT，错误区显示「请输入登录账号」。 |
| 4 成功后提示、关表单、刷新视图 | 可行为化 | **改行为**：提示「已关联登录账号 alice」、表单从 DOM 消失、人员列表与详情请求各 +1。 |
| 5 解除关联传 `{ person: null }` 并提示 | 可行为化 | **改行为**：点解除 ⇒ `PUT …person/p-1` body `{ person: null }`，提示「已解除登录账号关联」。 |
| 6–9 变异反证元测试（改源码再执行） | 元测试 | **删除**：覆盖者 = 外部注入证明（见 §2，改坏行为 → 2 精确红 → 还原 SHA 一致）。 |

**不可行为化：0 条。保留：0 条。** 旧源码切片判据整族删除。

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把视图里 `updatePerson(selectedPersonId.value, { person: account })` 注入成 `{ person: 'x' }`：

```
× 2 提交关联调用 updatePerson(id, { person: account })
AssertionError: expected [ { method: 'put', …(2) } ] to deeply equal [ { method: 'put', …(2) } ]
```

还原后 `OrgDirectoryView.vue` SHA256 前后一致：

```
2F0DAC2A1E6C7FD17EA506904E9C28AFC089BE1994C61CA9E11F517CF36A949F
```

## 3. 格式无关证明（只改引号）

把 `data-testid="org-person-link-toggle"` 改成单引号：

- 新行为用例仍 **5 passed**（`querySelector('[data-testid=…]')` 按属性值取）；
- 旧 needle `toContain('data-testid="org-person-link-toggle"')` 命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `2F0DAC2A…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R585.orgPersonLinkAccount.contract.test.ts` | 0 | 5 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
