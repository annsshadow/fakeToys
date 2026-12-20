# R542 人员详情「账号」列：源码断言与变异元测试收净（T767）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R542.orgPersonAccount.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。
- 选它的理由：note 088 里它已标「部分」且已有三条**运行时挂载**用例（harness 现成），剩下的源码断言与三条内存变异元测试可以一次收干净；收益是中等的判据质量提升，风险低（只改测试）。

## 1. 逐条判断（原 8 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 源码：账号行读 `personDetail.person`、保留 `credential`、不回落 `personDetail.id`、用 `textOrDash`；并断言 `import { textOrDash }` 字面量 | 冗余 | **删除**：覆盖者 = ②③④ 的挂载读数（有值显示 person、只给 credential 时回落、空值显示「—」且不显示 UUID）。import 字面量由「空值渲染成『—』」的行为本身证明。 |
| ② person 有值 → 显示真实账号、无说明 | 已是行为 | 保留 |
| ③ person 缺失但 credential 有值 → 兼容回落 | 已是行为 | 保留 |
| ④ person 空串 → 「—」且不显示 UUID + role=note 说明 | 已是行为 | 保留 |
| ⑤ 其余四行（姓名/部门/手机号/邮箱）表达式逐字 | 可行为化 | **改行为**：挂载后断言 `dl` 的五个 `dd` 恰为 `['甲','zhangsan','研发测试部','13800000000','a@example.invalid']`。 |
| ⑥⑦⑧ 内存变异元测试（改回 id 回落 / 去掉 credential / 去掉 textOrDash 再断言 helper 抛错） | 元测试 | **删除**：覆盖者 = 外部注入证明（见 §2）。 |

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把视图里账号行的 `textOrDash(personDetail.person ?? personDetail.credential)` 注入成
`textOrDash(personDetail.id)`：

```
× ② person 有值 → 显示真实账号，不显示说明
× ③ person 缺失但 credential 有值（R73 mock 形状）→ 兼容回落 credential，不显示说明
× ④ person 空串且无 credential → 显示「—」而不是 UUID，并出现 role=note 说明
× ⑤（原源码逐字断言改行为）姓名/账号/部门/手机号/邮箱五行都渲染真值
AssertionError: expected 'p-42' to be 'zhangsan'
```

还原后 `OrgDirectoryView.vue` SHA256 前后一致：

```
2F0DAC2A1E6C7FD17EA506904E9C28AFC089BE1994C61CA9E11F517CF36A949F
```

## 3. 格式无关证明（只改空白）

在账号行的 mustache 里加空格：
`{{ textOrDash( personDetail.person ?? personDetail.credential ) }}`

- 挂载行为用例仍 **4 passed**（Vue 表达式空白无关）；
- 旧的逐字 needle `{{ textOrDash(personDetail.person ?? personDetail.credential) }}` 命中 **False**
  ⇒ 原 ① 的字面断言必红。

随后还原，SHA 回到 `2F0DAC2A…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R542.orgPersonAccount.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
