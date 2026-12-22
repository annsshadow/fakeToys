# R506 个人资料编辑：内存变异元测试收口（T773）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R506.personalProfileEdit.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。
- 选它的理由：note 088 里是 P1；①–④ 本来就是真挂载行为断言，只剩 ⑤ 一条内存变异元测试
  （切出 `dirtyProfileFields`、改源码字符串再执行），一条就能收干净、风险最低。

## 1. 逐条判断（原 5 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 资料区有编辑入口、默认收起表单 | 已是行为（真挂载） | 保留 |
| ② 只提交脏字段；成功后强制刷新会话并失效 `/personal/info` | 已是行为 | 保留 |
| ③ 信封 `type:error` 走失败分支（显示原文、不刷新不失效、表单不收起） | 已是行为 | 保留 |
| ④ 后端拒绝显示真实原因；无改动不发请求 | 已是行为 | 保留 |
| ⑤ 内存变异反证：改源码 `dirtyProfileFields` 再执行，断言只提交脏字段 | 元测试 | **删除**：覆盖者 = 外部注入证明（§2）。连带删除只服务于它的 `loadDirtyFields` 与 `readFileSync`/`VIEW_SRC`。 |

**不可行为化：0 条。保留的纯源码项：0 条。**

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `Personal.vue` 的脏字段判断 `if (name !== (original.name ?? '')) patch.name = name`
注入成无条件 `patch.name = name`：

```
× ② 只提交改动字段；成功后强制刷新会话身份并让 /personal/info 失效重拉
AssertionError: 未改动的姓名/邮箱不得随请求发出: expected { Object (name, mobile) } to deeply equal { mobile: '13800138000' }
× ④ 后端拒绝（404/401）显示真实原因；无改动不发请求
AssertionError: 无改动不得发请求: expected 1 to be +0
```

还原后 `Personal.vue` SHA256 前后一致：

```
2640782E2398D7765F7547F16FEB5C862EB81D3F31AA02AF7311B8ED8AE3E886
```

## 3. 格式无关证明（只改空白）

在锚点行里 `))` 与 `patch.name` 之间多插一个空格（纯空白）：

- 行为用例仍 **4 passed**；
- 旧 needle（`if (name !== (original.name ?? '')) patch.name = name`，原 ⑤ 的 `toContain` 锚点）命中 **False**
  ⇒ 原 ⑤ 的锚点断言必红。

随后还原，SHA 回到 `2640782E…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R506.personalProfileEdit.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
