# 账号管理页改服务端 keyset 分页（M-4）

- 日期：2026-12-19
- 任务：t425（来源：t423 的 M-4 取证，note 028）
- 范围：`oa4rust/frontend/apps/desktop/src/views/AccountManagementView.vue`、
  `oa4rust/frontend/packages/apis/src/domainFacades.ts`、相关契约测试、本文件

## 1. 取证：>100 条时旧 UI 确实看不到第 101 条

- 前端旧实现：`orgPersonService.listLoginAccounts()` → `GET /person/list/-/next/100`，再 `slice` 客户端分页
  （`AccountManagementView.vue` 旧 :113/:149）。
- 后端（真正服务该路径的是 `control` crate，不是 organization 的 u2 路由）：
  `query_page` 用 `unique_id > $1 OR $1 = '-'` 做游标、`count.clamp(1, 100)`、`ORDER BY unique_id ASC`，
  并返回 `COUNT(*)` 作为总数（`control/src/person.rs`）。
- 旧测试 `R569.loginAccountCursor.contract.test.ts` 本身就把「100 行时出现 `am-truncated-note`」当成契约
  —— 即旧行为是「只显示前 100 条并提示去通讯录看」，第 101 条在账号管理页**不可达**。

## 2. 修复（最小、不改既有方法）

`domainFacades.ts` 的 `orgPersonService` **只追加**：

```ts
listLoginAccountsAfter: (flag: string, count = 100) =>
  guardEnvelope(api.get(`/person/list/${encodeURIComponent(flag)}/next/${count}`)),
```

没有改既有 `listLoginAccounts`：它被通讯录 / 账号管理 / 我的团队三个视图共用，
且有 4 份契约测试逐字钉住它的端点字面量（R41/R563/R569/R585）。

`AccountManagementView.vue`：

- 首屏查询改为 `{ rows, total }`（`total` 取信封 `count`/`total`，取不到为 `null`）；
- 追加页 `extraAccounts`：游标 = 已加载末行的 `unique_id`（回退 `uniqueId`/`id`），
  `mergeAccounts` 按账号键去重后并入；
- `hasMore`：有服务端总数时 `已加载 < 总数`；没有总数时只看「上一页是否满页」；
- 列表头提示改为 `已从服务端加载 N 个账号（共 M 个）`（`data-testid="am-paging-note"`），
  并新增「加载更多」按钮（`data-testid="am-load-more"`，只在 `hasMore` 时出现）；
- 旧的 `am-truncated-note` 删除（不再截断）。

## 3. 契约测试（先红后绿）

新增 `AccountManagementView.keysetPaging.contract.test.ts`：
首屏 `GET /person/list/-/next/100`（100 行 + count 150）→ 提示「已从服务端加载 100（共 150）」且有「加载更多」；
点击后 `GET /person/list/p-100/next/100`（第 101–150 行）→ 提示 150、按钮消失；再翻到第 6 页断言第 101 条可见、无重复键。

**RED 原文**（把视图与门面换回 HEAD 旧实现）：

```
 × 超过 100 条时可继续加载，第 101 条可见且无重复
AssertionError: expected '' to contain '已从服务端加载 100'
      Tests  1 failed (1)
```

**GREEN**：`Tests 1 passed (1)`。还原后两文件 SHA256 与改动后一致
（视图/门面均 `restored=True`）。

## 4. 同步更新的旧契约测试（都是被本次语义变更影响的守卫）

| 文件 | 改动 |
|---|---|
| `R569.loginAccountCursor.contract.test.ts` | 旧守卫断言「`am-truncated-note` 绑定 `accounts.length >= 100`」；改为断言「`am-paging-note` 绑定 `accounts.length > 0`」+「`am-load-more` 绑定 `hasMore`」，运行时⑥改为 100 行显示已加载数且有加载更多、14 行无按钮 |
| `R613.workbenchTodoTotal.contract.test.ts` | t423 引入「缺 count 且整页满显示 `20+`」后该守卫仍要求「缺 count 一律 `—`」且「取值行不得含 length」；本次改为「有 total 用 total；只有整页满才允许不等式 `20+`；精确 rows.length 仍禁止」。注：这是 t423 时没跑全量测试留下的漂移，本次全量跑出来并一并修正 |

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/AccountManagementView.keysetPaging` | 0（1 test） |
| `pnpm test`（全量） | 0（352 files / 2640 tests passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 关键字搜索仍只过滤**已加载**的集合（服务端该端点没有 name 过滤参数）；加载更多后搜索面自然变大。
- 未在真实后端上点过页面（本机没有起后端）；端点与参数由契约测试与后端源码对账钉住。
- `unique_id` 作为游标依赖后端排序键；若后端换排序字段，需要同步改这里（已在代码注释里写明）。
