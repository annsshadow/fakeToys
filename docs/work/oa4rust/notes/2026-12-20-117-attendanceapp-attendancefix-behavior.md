# AttendanceApp.attendanceFix：代码块执行断言 → 真挂载行为断言（t737）

- 来源：note 088 表行 `oa4rust/frontend/apps/desktop/src/views/AttendanceApp.attendanceFix.contract.test.ts`（表里记 0 条，文件实际 8 个 `it` + 1 个写读链 `it`）。
- 真实对象：`AttendanceApp.vue` 的 R324 三处修复（D1 明细双形态解包 / D2 error 信封 / R1 建删后刷新）。
- Harness：jsdom + `createApp` 真挂载；mock `@oa4rust/sdk` 传输层、`@oa4rust/sdk/vue` 会话、`@tanstack/vue-query`（`useQuery` 的 `queryFn` 真实执行、`invalidateQueries` 真实重跑对应查询）、`../utils/toast` 与 `../utils/localPrompt`（可访问 prompt 以固定答案代替）。`flush()` 用 `nextTick` + `setTimeout(0)`。
- 同文件改写，不新增测试文件。

## 断言映射

| 旧断言 | 新行为断言 |
| --- | --- |
| D1 数组 data + count=2 → records 长度 2、totalPages≥1 | 挂载后渲染 2 行，`当月共 2 条明细，分 1 页展示。` |
| D1 {list,total} 3 条/total=45 → totalPages=3 | 渲染 3 行，分页文本 `第1/3页` |
| D1 空信封 → 空数组、totalPages≥1 | 0 行、空态 CTA 在、无分页 |
| D2 type:error → toast.error 含原文、无 success | 点「启用/禁用考勤类型」→ 捕获的 error 含 `setting not found`，success 为空 |
| D2 type:success → toast.success、无 error | 同上 → success 至少 1 条，error 为空 |
| R1 create 后 loadData 次数≥1 | 点「新建考勤明细」→ 明细列表请求 +1，且 POST 体 `{personId,date,status}` 逐字 |
| R1 delete 后 loadData 次数≥1 | 点行内「删除」→ 列表请求 +1，且 `DELETE /attendancedetail/d1` |
| 写读链 4 个 `toContain` | 真实走完三类交互后，调用日志里观察到列表、类型开关、建明细、删明细四条端点 |

- 不可行为化断言：0 条。
- 内置 mutate 反证元测试：无。

## 注入证明

把 `totalPages.value = Math.max(1, Math.ceil(total / 20))` 改成 `Math.max(1, 1)`：
只有「{list,total} 信封」用例红：`AssertionError: expected undefined to be '第1/3页'`（1 failed | 7 passed）。
还原后 `AttendanceApp.vue` SHA256 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE` 注入前后一致。

## 格式无关证明

只改空白：`async function toggleAttType()` → `async function  toggleAttType ()`、`async function createAttDetail()` → `async function createAttDetail ()`：
- 旧契约（临时从 HEAD 取出运行）：3 failed（D2 两条 + create 刷新）；
- 新行为断言：8 passed。
还原后 SHA256 仍为 `383934EE…99AE`。

## 门禁

- 定向：`pnpm exec vitest run src/views/AttendanceApp.attendanceFix.contract.test.ts` → 8 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/AttendanceApp.attendanceFix.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该行，标 t737）
- 本 note
