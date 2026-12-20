# RecycleApp.business：模板文本断言转行为断言（t794）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 134 第 2 行（第 1 行 R491 正由 oa4rust-oc3 处理，按要求避开）：
  `apps/desktop/src/views/RecycleApp.business.contract.test.ts`（RecycleApp.vue，1 条源码断言，S）。
- 断言行号：it1 :13-21、it2 :23-26、it3 :28-35、it4 :37-44。
- git status：无同文件冲突。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| it1 四业务区块 testid + 文案 | 可行为化 | **已转换**（behavior ①②） |
| it2 副标题语义 + 不暴露 `/api/` | 前半可行为化，后半源码级 | 副标题 → **行为**；`/api/` 负向 → 保留（源码级） |
| it3 表头/行/恢复/永久删除按钮 | 可行为化 | **已转换**（behavior ③） |
| it4 刷新/清空按钮 + `loadRecycleTwin` 不存在 + 无「孪生端点」 | 前半可行为化，后半源码级 | 按钮 → **行为**；两项源码级负向 → 保留为独立 it |

## 2. 新行为用例（RecycleApp.business.behavior.test.ts，4 passed）

真挂载 `RecycleApp.vue`（mock `@oa4rust/sdk` 传输层、vue-query、vue-router）：
1. 四个 `data-testid` 区块存在且「回收站/回收概览/批量操作/回收项目」可见；
2. 副标题含「已删除项目的恢复与永久清理」且不出现 `/api/`；
3. 回收列表区展示条目内容与「恢复 / 永久删除」两个操作按钮；
4. 批量操作区含「刷新列表」「清空回收站」。

## 3. 注入证明

删掉视图里的「清空回收站」：

```
AssertionError: expected '批量操作全部类型已删除待恢复清除筛选显示 1 / 1 项刷新列表批量恢复（…' to contain '清空回收站'
Tests  1 failed | 3 passed (4)      INJECTED=1
视图 SHA256 还原一致，复跑 4 passed
```

## 4. 格式无关证明（成对）

把 `data-testid="recycle-list"` 改成单引号：

```
旧断言红：默认视图提供回收概览/批量操作/回收列表业务区块
行为用例绿 → Tests 1 failed | 7 passed (8)
视图 SHA256 还原一致
```

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（RecycleApp 两文件） | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
