# R615 已办应用列：源码接线与元测试删除（t815）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #24：`apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts`（ApprovalDoneView.vue，169 行）。
- 断言行号：① :108-112、② :114-118、③ :120-124、④ :126-130、⑤ :132-136、⑥ :138-143、反证① :147-152、② :154-160、③ :162-168。
- git status 无同文件冲突。按要求**未编辑 note 088 / note 134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ①~⑤ 运行时：机器键→中文、空串/缺失→「—」、未知/中文原样 | 真挂载行为 | 保留 |
| ⑥ 模板接线（应用：{{ applicationLabel(row) }}、不直出 row.applicationName、两个函数签名） | 模板行为已被 ①~⑤ 覆盖；签名是静态代码 | **删除**，覆盖者 = ①~⑤ + typecheck |
| 反证①~③（内存源码变异 + ts 转译求值） | 内存变异元测试 | **删除**（连同 jsOf/extractBlock/displayFn/replaceOnce、`typescript` import、DisplayFn 类型），覆盖者 = **外部注入证明** |

## 2. 外部注入证明（替代 反证①~③）

把视图模板的 `applicationLabel(row)` 改成直出 `String(row.applicationName ?? '')`：

```
AssertionError: expected '应用：' to be '应用：—'   （② 与 ③）
AssertionError: expected '<!-- Copyright ...' to contain '应用：{{ applicationLabel(row) }}'   （⑥）
Tests  4 failed | 5 passed (9)
视图 SHA256 还原一致，复跑 5 passed
```

⇒ ②③ 精确守护了「空/缺失回落 —」这一行为。

## 3. 格式无关证明（成对）

只改模板插值里的空白：`{{ applicationLabel(row) }}` → `{{  applicationLabel(row)  }}`：

```
旧断言（⑥）红；运行时 ①~⑤ 全绿 → Tests 1 failed | 8 passed (9)
视图 SHA256 还原一致
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R615） | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
