# R14 workbenchTodo：源码文本断言改造（t684）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R14.workbenchTodo.contract.test.ts`
- 结果：5 个用例 → 4 个（删 1 条完全重复），定向 vitest 4 passed；全量 365 files / 2695 tests 绿。

## 1. 逐条判断

| 位置 | 原断言 | 判断 | 处置 |
|---|---|---|---|
| :66-73 | `row.title/source/dueTime/status` 按名取值 + 禁位置拆分 | **冗余**：与 ①（:40-43）完全相同的 needle，且「禁 split/parts[0]」由 R14 的运行时用例与字段清单门禁覆盖 | 删除，注释注明覆盖者（①） |
| :81-86 | 门面源码含参数化路径、`Object.assign` 四个键 | **可行为化**：路径已由 :80 的真实调用逐字断言；键只是「服务存在」 | 路径断言删除（:80 覆盖）；四键改为 `import(FACADE)` 后 `expect(svc).toBeDefined()` |
| :36-46, :51-56 | view 的 testid/区块/字段/空态/错误态文本 | **保留**：同文件已注明的挂载行为用例（`WorkbenchTodo.filterSortDetail.contract.test.ts`）覆盖筛选/排序/详情；这里保留结构性守卫，成本低、失败信息精确 | 保留 |
| :89-99 | main.ts 路由注册/redirect 清单/裁撤视图文件存在性 | **保留**：文件存在性与路由表文本属配置面；`/workbench/todo` 真实渲染已由 e2e-mocked 全路由巡检覆盖 | 保留 |
| :75-87 | 门面真实调用 `getMyTodos(1,20)` 断言 `GET …/task/list/my/paging/1/size/20` | **本就是行为断言** | 保留（并作为注入证明的对象） |

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把门面 `getMyTodos` 的路径改成 `…size/${size}?injected=1`（随后还原，哈希一致）：

```
× 门面 getMyTodos 命中 fixture 已注册路由与动词，Object.assign 只追加 workbench 方法
Tests  1 failed | 3 passed (4)
AssertionError: expected [ { verb: 'get', …(1) } ] to deeply equal [ { verb: 'get', …(1) } ]
```

（第一次注入把 `${page}/${size}` 写成字面量 `1/20`，行为等价、测试仍绿 —— 说明注入本身要选真正改变行为的变异。）

## 3. 格式无关证明

对 `WorkbenchTodo.vue` 只跑 `biome format --write`（空白/引号变化）后重跑 R14：**4 passed**；视图按 SHA256 还原一致。

## 4. 门禁退出码

| 命令 | 结果 |
|---|---|
| 定向 `vitest run apps/desktop/src/views/R14.workbenchTodo.contract.test.ts` | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（365 files / 2695 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git 操作。
