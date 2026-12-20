# ApprovalTaskDetail.assign 源码断言转行为（t695）

- 日期：2026-12-20
- 任务：t695（attempt 2，`4f6ff88e-186e-4815-8500-ec80d2c1b5cb`）
- 族：`apps/desktop/src/views/ApprovalTaskDetail.assign.contract.test.ts`（note 088 Top-10 第 4 项，24 条）
- 对象：`apps/desktop/src/views/ApprovalTaskDetail.vue`
- 结果：23 条转行为（6 个用例），1 条来源约束保留。

## 做法

- 新增 `apps/desktop/src/views/ApprovalTaskDetail.assign.behavior.test.ts`（jsdom）：
  - 真挂载 `ApprovalTaskDetail`，不新增依赖；
  - mock `domainFacades`（`approvalTaskService` / `orgPersonService`）、`@tanstack/vue-query`（`useQuery` 立即执行 `queryFn`，`useQueryClient` 记录 `invalidateQueries` 的 `queryKey`）、`vue-router`（`useRoute` / `useRouter`）、`@oa4rust/sdk/vue`（`importOriginal` + 受控 `useSession`）；
  - 真实子组件：`OrganizationSelector`、`ConfirmDialog`、`AsyncState`、`StatusTag`、`EmptyState`；`RouterLink` 用最小 stub（本页只 mock 了 `useRoute`/`useRouter`）。

## 逐条判断

| 原断言 | 条数 | 判断 | 去向 |
| --- | --- | --- | --- |
| it1 可见性、当前处理人展示 | 9 | 可行为化（DOM） | 用例 1、2 |
| it2 目录选人、二次确认、端点、busy | 11 | 可行为化（DOM + 门面调用） | 用例 3、4、5 |
| it3 三类刷新、失败原文 | 4 | 可行为化（mock 的 queryClient + 错误文案） | 用例 4、6 |
| `from '@oa4rust/sdk/vue'` | 1 | 不可行为化（模块来源约束） | 保留 |

## 覆盖映射

- it1：`canAssign` 四种场景（active 时任意角色可见；completed 且非 admin 非发起人不渲染；admin 可见；发起人本人可见）由用例 1 断言 DOM；`creator` 读取由「发起人=me」场景证明；`getPersonDetail` 与 `transfer-current-person` 由用例 2；`v-if="canAssign"` 由 DOM 存在性。
- it2：`OrganizationSelector` 真渲染（`.search-input`）、`searcher` 真调用 `searchPeople({ name }, 1, 20)`、过滤自己与当前处理人（3 条候选只渲染 1 条）由用例 3；`askTransfer` → `ConfirmDialog`（`aria-label`、message 含姓名与 id）、`confirm-text`、`@confirm` → `transferTask('task-1', 'person-other')`、三类 `invalidateQueries` 由用例 4；busy 防重由用例 5（延迟响应下双击确认只发 1 次）。
- it3：invalidation 顺序与 key 由用例 4 断言；失败原文「转办失败：服务端原文：无权转办」与失败后可再次打开确认框由用例 6。
- 保留：会话必须来自 SDK 的 vue 入口（模块来源约束，不是运行时行为；行为面已由注入会话证明）。

## 证明

- 注入反证：`ApprovalTaskDetail.vue:423` 去掉「过滤自己」`(me.value !== '' && id === me.value)` → `false`。
  - 只有用例 3 红：`AssertionError: expected [ <button …>, …(1) ] to have a length of 1 but got 2`；其余 5 绿。
  - 还原后 SHA256 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A` 前后一致，`git status` 干净。
- 格式无关：`import { useSession } from '@oa4rust/sdk/vue'` 只把单引号改成双引号（仍是合法 TS）。
  - 旧 needle 红：`AssertionError: expected '<!-- Copyright (C) 2026 annsshadow --…' to contain 'from \'@oa4rust/sdk/vue\''`；行为 6/6 绿。
  - 还原后 SHA 同上，前后一致。

## 门禁 exit code

- 定向：`pnpm exec vitest run src/views/ApprovalTaskDetail.assign.contract.test.ts src/views/ApprovalTaskDetail.assign.behavior.test.ts` → 7 passed，EXIT 0。
- `pnpm typecheck`（oa4rust 根）→ EXIT 0。
- `pnpm test`（oa4rust 根，全量）→ 370 files / 2716 tests passed，EXIT 0。
  - 说明：前两次全量各有一个与本单无关的新测试偶发失败（`R488.contentWrites.contract.test.ts`、`DraftBoxView.continueEdit.test.ts`，均能被单独跑绿），第三次全量全绿；本单未改这些文件。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
