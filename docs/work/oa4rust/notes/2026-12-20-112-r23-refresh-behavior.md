# R23 续：刷新按钮转行为断言（t791）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 :64 `apps/desktop/src/views/R23.logViewerSections.contract.test.ts`（接 t777 的部分处理）。
- 本轮只做 it2 的 `@click="loadData"` 一条。

## 1. 断言与行号

- it2 :55-62：`@click="loadData"`、`o2-brand`、`b5-title`、根 testid。
- it4 :71-89（四态相邻链、六列按名、禁位置拆分）、it5 :91-108（脚本/样式锚点）、it6 :110-117（守卫锚点、`/api/` 负向）本轮未动。

## 2. 逐条判断与处置

| 断言 | 判断 | 处置 |
|---|---|---|
| `@click="loadData"` | **可行为化**（点击 → 真的重新取数） | **已转换并删除**，覆盖者 = behavior 用例④ |
| `o2-brand` / `b5-title` / 根 testid | 可行为化（DOM 类名） | 已由 behavior 用例② 覆盖（t777） |
| it4 四态链 / 六列 | 部分可行为化 | 保留（本轮未做） |
| it4 `item[0]` / `parts[0]` 负向 | 源码级（看不到「按位置拆分」的写法） | 保留并写理由 |
| it5 脚本逻辑 / 样式令牌 | 不可行为化（实现细节、jsdom 不算样式） | 保留并写理由 |
| it6 `/api/` 负向 | 源码级 | 保留并写理由 |

## 3. 行为用例④（新增）

`R23.logViewerSections.behavior.test.ts`：把 `useQueryClient().invalidateQueries` 改成真的触发各 query 的 `refetch`（否则刷新不可观测），然后点 `.btn-refresh`，断言 `api.get` 调用次数增加。实跑：4 passed。

## 4. 注入与格式无关证明

**成对格式证明**（`@click="loadData"` → 单引号）：

```
旧断言红：标题刷新分区真消费：刷新 @click=loadData ...
行为用例绿 → Tests 1 failed | 7 passed (8)
视图 SHA256 还原一致
```

**注入证明**（删掉 `@click="loadData"`）：

```
AssertionError: 刷新必须重新请求: expected 1 to be greater than 1
Tests 1 failed | 3 passed (4)
视图 SHA256 还原一致，复跑 4 passed
```

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R23 两文件） | 0（8 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
