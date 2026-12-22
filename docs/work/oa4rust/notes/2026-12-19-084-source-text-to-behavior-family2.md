# 源码文本断言第二批：R143 PersonDetailView 邮箱渲染转行为断言

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t666（同 t663 判据，见 note 083）
- 范围：`oa4rust/frontend/apps/desktop/src/`
  （新 `views/PersonDetailView.email.contract.test.ts`、`contracts/R143.personDetailEmail.contract.test.ts`）

## 1. 判据（沿用 note 083）

一条源码文本断言可以行为化，当且仅当：被保护的是**前端可观测行为**，且能用「挂载组件 + 交互 + 断言 DOM/回调」
替代旧断言；只删被替代的条目，同族其它条目不动；无法行为化的（断言的是后端源码或文件本身、无 harness）
如实写下理由并跳过。

## 2. R143 逐条判断

`contracts/R143.personDetailEmail.contract.test.ts` 共 5 条：

| 条目 | 断言对象 | 能否行为化 | 处置 |
|---|---|---|---|
| 1 后端真列交叉核对 | 迁移 DDL 文本 | 否：断言的是迁移文件本身 | 保留 |
| 2 `person_detail_flag` SELECT 含 email + `row_to_map` 投影 | 后端 Rust 源码 | 否：前端 harness 触达不到；要行为化需后端带库集成测试（另一条线） | 保留 |
| 3 两视图渲染邮箱真值 | 从 .vue 源码 indexOf 出表达式再 `new Function` 执行 | **PersonDetailView 能**（可挂载）；OrgDirectoryView 无 harness | **PersonDetailView 一半已转换**；OrgDirectoryView 一半保留并注明理由 |
| 4 CAS1-5 双向反证 | 依赖上一格的源码文本提取 | 否：它是「断言自身不可同义反复」的自检 | 保留 |
| 5 模板/style SHA 基线 + 路由注册 | 文件哈希 / 路由源码 | 否：SHA 基线本来就是文件级契约 | 保留 |

另外 R80 contentReviewList、R55 logViewer 等族本轮**未动**（清单见 note 083 §7）。

## 3. 转换

新 `views/PersonDetailView.email.contract.test.ts`（jsdom，真挂载 `PersonDetailView.vue`，
`vi.mock` sdk / `@tanstack/vue-query` / `vue-router`）：

1. 后端给 `email = 'user@example.com'` → 「邮箱」行渲染真值；
2. 缺 `email` 字段 → 「—」；
3. `email = null` → 「—」。

R143 第 3 条改为只覆盖 OrgDirectoryView，并加注释指向新测试。
（实现细节：该视图通过门面调的是 `api.post('/person/detail/{id}')` 而不是 `api.get`，第一次 mock 错了方法导致 3 条全红，修正后通过。）

## 4. 注入反证（改坏行为，不是格式）

`PersonDetailView.vue` 的 `textOrDash(detail.email)` 改成 `textOrDash(detail.mobile)`：

```
 ❯ PersonDetailView.email.contract.test.ts (3 tests | 1 failed)
     × 后端给出 email 真值时渲染真值
AssertionError: expected '—' to be 'user@example.com'
```

还原后 `restored_sha256=D6DCA0D295E8B5333B4957D2D461A5E576049A366687BB5AE58A2C1086FFAA60 matches_original=True`。

## 5. 格式无关证明（只改空白）

把 `textOrDash(detail.email)` 改成 `textOrDash( detail.email )`：

```
contains_expression_before=True
needle_present_after=False      ← 旧断言（indexOf('textOrDash(detail.email')）必红
 Test Files  1 passed (1)        ← 新行为族仍绿
      Tests  3 passed (3)
```

文件已还原（SHA 同上）。

## 6. 未做的族（如实）

- **OrgDirectoryView**：详情抽屉 + 主从列表 + 组织树的挂载 harness 不存在，且它的邮箱渲染在抽屉模板里，需要先造一套组织数据/交互桩。按判据 §4 跳过，不硬转。
- **R80 / R55 / R516 / R515 / R91 等**：本轮只做一个族（任务 1–2 个），其余留给后续。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/contracts/R143 apps/desktop/src/views/PersonDetailView.email` | 0（2 files / 8 tests） |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test`（全量） | 0（360 files / 2679 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 只做了一个族（R143 的 PersonDetailView 一半）。
- 行为断言依赖 jsdom 挂载与 mock；R143 的其余条目仍是源码级。
