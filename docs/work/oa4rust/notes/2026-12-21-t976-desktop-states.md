# t976 · desktop 四态一致性审计（加载 / 空 / 错误 / 重试）

日期：2026-12-21　范围：`oa4rust/frontend/apps/desktop/src/views`　类型：work

## 背景与判据

miniapp 已做四态审计（t963/t971/t975），desktop 尚未系统审过。本轮按任务判据枚举
登录后工作台、待办、我发起、消息中心、个人中心等主要视图的每个数据请求：

- 请求失败无提示（静默空白）—— 候选
- 无重试 —— 候选
- 错误文案不统一 —— 候选
- 离页状态竞态（无请求序号）/ 重复点击多次请求 —— 候选

产品口径由 captain 拍板：修最小面、复用既有统一错误卡，不引入第二套约定。

## 判定表（desktop 主要视图数据请求）

| 视图 / 请求 | 加载 | 空 | 错误 | 重试 | 请求序号 | 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| `ApprovalTodo`（待办） | AsyncState | EmptyState | loadError→AsyncState role=alert | ✅ reload | vue-query | 四态齐全，保留 |
| `ApprovalDoneView`（已办） | AsyncState | EmptyState | loadError→AsyncState | ✅ reload | vue-query | 齐全，保留 |
| `ApprovalCcView`（待阅/抄送） | AsyncState | EmptyState | loadError + markError | ✅ reload/reloadDone | vue-query | 齐全，保留 |
| `StartedWorkView`（我发起） | AsyncState | EmptyState | loadError→AsyncState | ✅ reload | vue-query | 齐全，保留 |
| `MessageCenterView`（消息中心） | AsyncState | EmptyState | loadError + markReadError | ✅ 重新加载 | vue-query | 齐全，保留 |
| `WorkbenchToday`（工作台） | AsyncState | EmptyState | loadError | ✅ reload | vue-query | 齐全，保留 |
| `ContentDetailView` / `PersonDetailView` | 内联 isLoading | isEmpty | 内联 role=alert + 重试按钮 | ✅ 重试 | vue-query | 齐全，保留 |
| `AccountManagementView` | AsyncState | EmptyState | loadError + loadMoreError | ✅ reload | vue-query | 齐全，保留 |
| `LogViewerApp` / `RecycleApp` | 内联 loading | ListLoadError empty | ListLoadError banner | ✅ 重试 | vue-query | 齐全，保留 |
| `Personal.vue` —— **个人签名** `useQuery(['personal','signature'])` | 无独立加载态 | textarea 空白 | **失败被静默丢弃**（只解构 data，error 不用；watch 把 signature 置空串），与「没设置签名」不可分 | **无** | vue-query | **真缺陷，本轮修复** |

补充说明：

- desktop 已有共享基建：`AsyncState`（role=alert + 重试）、`EmptyState`、
  `ListLoadError.vue`（props message / mode='empty'|'banner'，emit retry）、
  `describeListError(label, error)` 统一中文文案。**不新建第二套错误卡**。
- `grep` 全视图 `requestGuard.ts` 的 `createRequestGuard(abort 上个)` /
  `latestOnly.ts` 的 `createGeneration` 在 `.vue` 中零调用：各列表页的竞态防护由
  vue-query 的 queryKey/取消与组件内序号承担，未发现「离页后旧请求覆盖新态」的实证缺口。
- `AccountManagementView.vue:206` 一处 `console.warn`（单位名列表失败回退 unitId）
  是有意降级、不影响页面可用性，保留。

## 修复（最小面，仅 Personal.vue）

签名查询从「只取 data」改为同时解构 `error` / `refetch`：

```ts
const { data: sigData, error: sigError, refetch: refetchSig } = useQuery({
  queryKey: ['personal', 'signature'],
  queryFn: async () => { /* 不变 */ },
})
const sigLoadError = computed(() => (sigError.value ? describeListError('签名加载失败', sigError.value) : ''))
```

模板签名卡 textarea 下复用既有 `ListLoadError`，不新增组件、不动 signature 保存逻辑：

```html
<ListLoadError v-if="sigLoadError" mode="banner" :message="sigLoadError" @retry="() => void refetchSig()" />
```

失败时展示中文「签名加载失败：<原因>」+「重试」按钮；成功态不渲染，签名回填 textarea。

## 先红后绿与注入反证

新增 `Personal.signatureLoadError.contract.test.ts`（jsdom 真挂载 Personal.vue，3 条）：

1. 签名加载失败 → 签名区出现 `role=alert` 错误卡，文案含「签名加载失败」「网络中断」，且有「重试」按钮；
2. 点重试 → 重新拉取成功 → 错误卡消失、签名渲染进 textarea；
3. 签名加载成功 → 不出现错误卡（防误报对照，缺它则「永远显示」也会全绿）。

| 阶段 | 结果 |
| --- | --- |
| 接线前跑新测试 | **红**：2 failed / 1 passed，`AssertionError: 失败时签名区应出现错误卡，不得静默空白: expected null not to be null` |
| 接线后 | **绿**：4 文件 24 passed（新测试 3 + 既有 Personal.business 12 / R489 5 / R506 4 全部回归通过） |
| 注入（模板错误卡条件 `sigLoadError` → `false`） | **红**：同 2 条断言 failed，测试能精确抓住回归 |
| 还原 | SHA-256 `808DBEFCA0292E269A5428FEE47A5893FFA7514585C5FC66AB0F8F024A8F0D18` 与修复后一致 |

## 门禁

| 命令 | 退出码 | 说明 |
| --- | --- | --- |
| `npm run typecheck`（desktop） | 0 | `tsc --noEmit`；desktop 只有单一 tsconfig，`include: src` 已覆盖源码与新测试文件 |
| `type-check:test`（desktop） | 不适用 | desktop 无此独立脚本（模板从 miniapp 套来）；测试文件类型由上面 `tsc --noEmit` 一并覆盖，无遗漏 |
| `npx vitest run <4 个 Personal 定向文件>` | 0 | 24 passed |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 失效 0 |
| server go test / miniapp 测试 | 不涉及 | 未改服务端与 miniapp |

## 纪律

未碰 `.local.keys`；未做任何 git 操作。改动文件：修改
`oa4rust/frontend/apps/desktop/src/views/Personal.vue`（签名查询解构 error/refetch +
sigLoadError computed + 模板一行 ListLoadError）；新增
`oa4rust/frontend/apps/desktop/src/views/Personal.signatureLoadError.contract.test.ts`；
新增本 note。
