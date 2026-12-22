# R616 待办应用列：源码接线与元测试删除（t816）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #25：`apps/desktop/src/views/R616.workbenchTodoAppName.contract.test.ts`（WorkbenchTodo.vue，177 行）。
- 断言行号：① :107-116、② :118-122、③ :124-128、④ :130-134、⑤ :136-140、⑥ :142-146、⑦ :148-152、反证① :156-160、② :162-167、③ :169-176。
- git status 无同文件冲突。按要求**未编辑 note 088 / note 134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ①~⑥ 运行时：seed 机器键→「审批流程」、空串/缺失/null→「应用：—」、未知/中文原样 | 真挂载行为 | 保留 |
| ⑦ 模板接线（插值调用 displayApplicationName、不裸渲染、函数签名） | 模板行为已被 ①~⑥ 覆盖；签名是静态代码 | **删除**，覆盖者 = ①~⑥ + typecheck |
| 反证①~③（内存源码变异 + ts 转译求值） | 内存变异元测试 | **删除**（连同 jsOf/extractBlock/displayFn/replaceOnce、`typescript` import、DisplayFn 类型），覆盖者 = **外部注入证明** |

## 2. 外部注入证明（替代 反证①~③）

模板 `displayApplicationName(row.applicationName)` 改成裸渲染 `(row.applicationName ?? '')`：

```
AssertionError: expected '应用：' to be '应用：—'   （②③④）
AssertionError: expected '<!-- Copyright ...' to contain '应用：{{ displayApplicationName(row.appl…'   （⑦）
Tests  6 failed | 4 passed (10)
视图 SHA256 还原一致，复跑 6 passed
```

## 3. 格式无关证明（成对）

只改插值空白：`{{ displayApplicationName(row.applicationName) }}` → `{{  displayApplicationName(row.applicationName)  }}`：

```
⑦ 红、①~⑥ 绿 → Tests 2 failed | 8 passed (10)   （⑦ 与反证① 依赖同一原文）
视图 SHA256 还原一致
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R616） | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
