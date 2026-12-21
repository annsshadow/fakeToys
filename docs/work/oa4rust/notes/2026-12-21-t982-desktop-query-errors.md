# t982 · desktop 全部 useQuery 调用点失败静默排查与修复

日期：2026-12-21　范围：`oa4rust/frontend/apps/desktop/src/views`　类型：work

## 背景与判据

t976 在 Personal.vue 发现 useQuery 只解构 `data`、失败静默的模式。本轮把该模式推广到 desktop 全部数据视图的每个 `useQuery`/`useMutation` 调用点，按任务判据筛选：

- 只取 `data`、失败时无错误/重试提示 → 候选；
- 已有 `AsyncState` / `loadError` / `ListLoadError` 错误卡 → 非候选；
- mutation 只取 `mutate` 但无 `onError` → 候选（本轮未发现此类新缺陷）。

产品口径由 captain 拍板：修最小面、复用既有统一错误卡，不引入第二套约定。

## 取证：`apps/desktop/src/views/*.vue` 全量调用点判定表

`grep useQuery|useMutation` 覆盖全部视图（排除 `.test.ts`）。逐 query 变量核对 `error`/`isError` 是否被模板消费。绝大多数页面四态齐全（共享 `AsyncState` role=alert + `EmptyState` + `ListLoadError` + `describeListError` 统一文案）。下表列关键判定；「非候选」项多为正则漏判的数组聚合写法（`.find(q => q.isError)`）或辅助数据优雅降级。

| 视图 / 请求 | 错误处理现状 | 判定 |
| --- | --- | --- |
| `WorkbenchToday`（工作台） | `:101 loadError` 聚合 5 个 query + `:15 AsyncState` | 非候选（聚合写法，齐全） |
| `MessageCenterView`（消息） | `:60 loadError` 聚合 unread/messages | 非候选（齐全） |
| `ApprovalCcView`（待阅） | `:97/:132 loadError` + markError | 非候选 |
| `ApprovalDoneView` / `StartedWorkView` | `loadError → AsyncState` | 非候选 |
| `Personal.vue` 签名 `sigQuery` | t976 已修 `error/refetch` + `ListLoadError` | 非候选（前序已修） |
| `ApprovalTaskDetail` `attachmentsQuery` | `:69 attachmentsQuery.isError.value` → role=alert | 非候选（有提示） |
| `ApprovalTaskDetail` **`flowQuery`** | `:295` 只解构 data → `:301 flowLogs`，模板 `:81 EmptyState「暂无流转记录」`，失败被误判成「无流转记录」 | **真缺陷，本轮修复 A** |
| `CalendarApp` 当月 **`events` query** | `:572` 只解构 `data: events`，失败时日历网格空格、无任何提示；同文件 `:148-149/:190/:351/:406/:501` 的 calEvents/留言/日历列表错误卡属**别的请求**，不能替它兜底 | **真缺陷，本轮修复 B** |
| `AttendanceApp` **`recs` query** | `:574` 副作用写 `records`，无 catch，模板 `:147` 仅空态 CTA，失败与「无记录」不可分；对照 `:600 leaves` 有 try/catch + `:610 leaveError`、`:615 apps` 有 `appealsError` | **真缺陷，本轮修复 C** |
| `Personal.vue` `profileQuery` | `:169` refs=0，但只喂编辑表单（`startProfileEdit:199` 用 `?? {name:'',...}` 兜底） | 非候选（辅助数据，降级合理） |
| `MyTeamView` `deptQuery`/`accountsQuery` | refs=0，部门名映射/登录账号判定，失败优雅降级（unitLabel 退 id） | 非候选（非静默影响） |
| `ApprovalCcView` `doneCountQuery` | refs=0，计数回退 `doneQuery.data.total` 且有 `doneLoadError` 覆盖 | 非候选 |

`grep` 全视图 `requestGuard.ts` / `latestOnly.ts` 在 `.vue` 中零直接调用，竞态由 vue-query 的 queryKey + 组件内请求序号承担；未发现「离页旧请求覆盖新态」实证缺口（与 t976 结论一致）。

## 修复（最小面，复用 ListLoadError，不新建组件）

三处都延续 t976 口径：`ListLoadError.vue`（props `message` / `mode='empty'|'banner'`，emit `retry`）+ `describeListError(label, error)` 生成中文文案（`<label>：<原因>`），失败优先于空态，附「重试」。

**A) ApprovalTaskDetail.vue — 流转记录**

```ts
const flowLoadError = computed(() =>
  (flowQuery.error.value ? describeListError('流转记录加载失败', flowQuery.error.value) : ''))
```
```html
<ListLoadError v-if="flowLoadError" mode="empty" :message="flowLoadError" @retry="() => void flowQuery.refetch()" />
<EmptyState v-else-if="flowLogs.length === 0" title="暂无流转记录" />
```

**B) CalendarApp.vue — 当月事件**

`useQuery` 多解构 `error: eventsError` / `refetch: refetchEvents`，新增
`eventsLoadError = computed(() => eventsError.value ? describeListError('日程加载失败', eventsError.value) : '')`，
在月历网格前加 `<ListLoadError v-if="eventsLoadError" mode="banner" ... @retry="() => void refetchEvents()" />`。

**C) AttendanceApp.vue — 考勤明细记录**

`recs` query 的 `.then(...)` 改为 `async`/`try`：成功写 `records` 并清 `recsError`，失败 `catch` 设 `recsError = describeListError('考勤记录加载失败', e)` 并 `return null`（保留旧记录）。表格区 `v-else-if="recsError"` 加 `<ListLoadError mode="empty" @retry="loadData" />`，优先于空态 CTA。

## 先红后绿与注入反证

新增 `t982.queryErrors.contract.test.ts`（jsdom 真挂载三组件；mock `@oa4rust/sdk` 的 `api` 按精确路径注入失败、mock `@tanstack/vue-query` 让 queryFn 真跑、`vue-router`/`localPrompt`/`toast`/`useSession` 补齐基建）。6 条用例 = 3 类 × (失败出现 role=alert 含「原因 + 重试」/ 成功不误报)。

| 阶段 | 结果 |
| --- | --- |
| 接线前跑新测试（基建修正后） | **红**：3 failed / 3 passed，三条失败态断言 `expected null not to be null`（缺错误提示）；三条成功态已绿 |
| 接线后 | **绿**：6 passed |
| 注入（A 处模板删除 `ListLoadError` 一行） | **红**：仅 A 失败态用例变红，其余 5 条保持绿 —— 测试能精确抓住该处回归 |
| 还原 | SHA-256 `70963A6CAC76724C961C1EC9D527C7CEA203F4D583B3C74CA34328D04E1578BE` 与修复后一致（MATCH=True） |

注入反证说明：三处测试共用一支文件，故用「删一处、只红对应用例」证明断言与业务改动一一绑定，而非整文件一起翻。

## 门禁

| 命令 | 退出码 | 说明 |
| --- | --- | --- |
| `pnpm --filter @oa4rust/desktop run typecheck`（`tsc --noEmit`） | 0 | desktop 单一 tsconfig，`include: src` 覆盖源码与新测试文件；首轮暴露测试内 `Element`/`HTMLElement` 类型差，已修断言后绿 |
| `type-check:test`（desktop） | 不适用 | desktop 无此独立脚本（t976 note 已记明），测试文件类型由上条 `tsc --noEmit` 一并覆盖，无遗漏 |
| `pnpm exec vitest run frontend/apps/desktop/src/views/t982.queryErrors.contract.test.ts` | 0 | 6 passed |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 59 份 solutions 校验、失效 0、临时产物 0 |

## 纪律

未碰 `.local.keys`；未做任何 git 操作。改动文件：

- 修改 `oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.vue`（flowLoadError computed + 模板一行 ListLoadError）；
- 修改 `oa4rust/frontend/apps/desktop/src/views/CalendarApp.vue`（events 解构 error/refetch + eventsLoadError + 模板一行）；
- 修改 `oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue`（recsError ref + try/catch + 模板一行）；
- 新增 `oa4rust/frontend/apps/desktop/src/views/t982.queryErrors.contract.test.ts`；
- 新增本 note。

三处业务文件修改前基线 SHA-256：`ApprovalTaskDetail=CEE2F8DA…EA90A`、`CalendarApp=1D6DDCE5…D699`、`AttendanceApp=383934EE…9AE`（注入反证仅对 A 做，已还原一致）。
