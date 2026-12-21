# t988 · desktop 列表分页边界审计（越界/竞态/重复请求/筛选重置）

日期：2026-12-21　范围：`oa4rust/frontend/apps/desktop/src/views`　类型：work

## 背景与判据

t957 服务端分页口径统一后，本轮审计 desktop 列表分页边界的 5 类风险，按任务判据逐项取证：

- **越界空页**：服务端结果集缩小（删末条/筛选）后 `total` 变小，页码停留在越界页 → 空列表无提示；
- **竞态**：离页旧请求覆盖新态；
- **重复请求**：翻页/加载更多重复发同一页；
- **筛选重置**：改筛选/搜索/页尺寸时页码未归 1；
- **注入反证**：至少一处删除业务守卫后测试精确变红，还原 SHA-256 一致。

产品口径由 captain 拍板：修最小面、复用既有 `clampPage`，不新增分页器或第二套约定。

## 取证：`apps/desktop/src/views/*.vue` 全量分页判定表

全量 grep 列表/分页视图的 `offset`/`limit`/`page`/`pageSize` 状态，逐处核对守卫。绝大多数视图已具备对应防护，下表列关键判定：

| 视图 / 请求 | 分页边界现状 | 判定 |
| --- | --- | --- |
| `CollectView`（收藏） | `:125` 删末条 `if (page>1 && rows.length-1<=(page-1)*pageSize) page-=1` | 非候选（有回退） |
| `DraftBoxView`（草稿箱） | `:119` 同上守卫 | 非候选 |
| `AccountManagementView` | `loadingMore` 去重 + `mergeAccounts` 合并 | 非候选（防重复请求） |
| `MyTeamView` | `watch(totalPages)` 越界回退 | 非候选 |
| `OrgDirectoryView` | `watch(data)` 越界回退 | 非候选 |
| `AttendanceApp` | queryFn 内 `clampPage` | 非候选 |
| `LogViewerApp` | `watch(filtered)` 越界回退 | 非候选 |
| `ApprovalDoneView` / `ApprovalCcView` | `onPageSizeChange` 重置 page=1 | 非候选 |
| `WorkbenchTodo` | `onSearch` 重置 page=1；`sortBy` 不改变页 | 非候选（本地排序影响小，记明） |
| `ContentDocumentsView` **`listQuery`** | `:38 total` 取后端独立 COUNT；`:87-91` 搜索/清空/状态/翻页/页尺寸均重置或翻页；**唯独删末条（`:256-261 confirmWrite` delete 分支 invalidate 后）无 `total` 缩小后的页码回退** → 停在越界空页 | **真缺陷，本轮修复** |

服务端分页的 `ContentDocumentsView` 与本地分页的 Collect/DraftBox 不同：它无法用本地 `rows.length` 判断末条被删，必须用后端 `count` 的 `watch` 做幂等回退。

## 修复（最小面）

`oa4rust/frontend/apps/desktop/src/views/ContentDocumentsView.vue`：

- `:4` `import { computed, ref, watch } from 'vue'`（新增 `watch`）；
- `:8` `import { clampPage } from '../utils/paging'`（复用既有纯函数，位于 `utils/paging.ts:19-24`：`clampPage(page, totalPages)` 对空结果/非法值归一到 1、超界夹到 `totalPages`，幂等）；
- `:40-45` 在 `total` computed 之后新增守卫：

```ts
// 删除末条/筛选后服务端 count 缩小，页码不得停留在越界空页（t988）。复用 clampPage 保持幂等。
watch(total, (n) => {
  const lastPage = Math.max(1, Math.ceil(n / pageSize.value))
  const safe = clampPage(page.value, lastPage)
  if (safe !== page.value) page.value = safe
})
```

`total` 变化时才回退，`clampPage` 幂等保证回退后不再触发新请求，`if (safe !== page.value)` 避免无谓赋值。

## 先红后绿与注入反证

新增 `t988.paginationBoundary.contract.test.ts`（jsdom 真挂载 `ContentDocumentsView`；mock `@tanstack/vue-query` 的 `useQuery` 让 queryFn 真跑、`useQueryClient.invalidateQueries`；mock contentCenterService 的 `listMyDocuments`/`deleteDocument`；mock `@oa4rust/ui` 的 `Pagination` 暴露翻页触发器）。2 条用例：

1. `total 21→20 且已翻到第 2 页` → 页码回退到第 1 页，不停在越界空页；
2. `total 21→25（未越界）` → 页码保持第 2 页，不误回退。

| 阶段 | 结果 |
| --- | --- |
| 接线前跑新测试 | **红**：用例 1 `expected '2' to be '1'`（停在越界空页）；用例 2 已绿 |
| 接线后 | **绿**：2 passed |
| 注入（删除 `:40-45` 整段 watch 守卫） | **红**：用例 1 精确变红 `expected '2' to be '1'`，用例 2 保持绿 —— 断言与该守卫一一绑定 |
| 还原 | SHA-256 `819FB9EEDCA5009C8A932331857C41E6EF788780D8001EFD53490450EB8505B3` 与修复后一致（MATCH=True），临时备份已清除 |

注入反证对整段业务守卫做删除，证明「越界回退」断言不是空断言；反向用例 2 全程绿，证明未把合法页码误回退。

## 门禁

| 命令 | 退出码 | 说明 |
| --- | --- | --- |
| `pnpm --filter @oa4rust/desktop run typecheck`（`tsc --noEmit`） | 0 | desktop 单一 tsconfig，`include: ["src","vite.config.ts","../../packages/ui/src/**/*.vue"]` 覆盖源码与新测试文件 |
| `type-check:test`（desktop） | 不适用 | desktop 无此独立脚本（t976/t982 note 已记明），测试文件类型由上条 `tsc --noEmit` 一并覆盖，无遗漏 |
| `pnpm exec vitest run frontend/apps/desktop/src/views/t988.paginationBoundary.contract.test.ts` | 0 | 2 passed（还原后重跑确认） |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 文档完整性校验通过 |

## 纪律

未碰 `.local.keys`；未做任何 git 操作（未 add/commit/push）。改动文件：

- 修改 `oa4rust/frontend/apps/desktop/src/views/ContentDocumentsView.vue`（import `watch` + `clampPage`，新增 `:40-45` 的 `watch(total)` 守卫）；
- 新增 `oa4rust/frontend/apps/desktop/src/views/t988.paginationBoundary.contract.test.ts`；
- 新增本 note。

修复后基线 SHA-256：`ContentDocumentsView=819FB9EE…8505B3`（注入反证还原后一致）。
