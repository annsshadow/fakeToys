# t991 · desktop 表单与提交交互审计

日期：2026-12-21 · 任务：t991（attempt af0318dd-ec13-445e-8057-2a37d054a525）
范围：`oa4rust/frontend/apps/desktop/src/views` 全部含表单/弹窗提交的视图。

## 结论

- 已修 1 处真实缺陷：`CalendarApp.vue` 新建日程把 busy 守卫放在校验之前，缺字段提交后
  按钮永久禁用（本会话内无法再建日程）。
- 其余提交路径的 busy 守卫、失败保留输入、字段级错误均逐处核对；无守卫的多为
  「先关弹窗再异步」的一次性动作（StartedWork 催办、JPush 操作），其失败有全局 toast，
  不丢用户输入，记为观察项而非缺陷。
- `Personal.vue` 保存签名为无守卫 + 吞服务端原文的观察项（最小风险，未在本次修复面内）。

## 判定表

| 视图/表单 | 路径 | 守卫/错误处理 | 判定 |
|---|---|---|---|
| CalendarApp 新建日程 | `CalendarApp.vue:508` `createEvent` | 修前 `:510 creatingEvent = true` 在 `:512-515` 校验之前，校验失败 return 时不经过 `finally` | **缺陷（已修）**：按钮 `:146 :disabled="creatingEvent"` 永久禁用 |
| CalendarApp 新建/重命名日历、留言 | `:244/:285/:413` | 守卫置真 + `finally` 复位 | 通过 |
| CalendarApp 完成/删除日程 | `:538/:554` | 守卫在 confirm 前，`finally` 复位 | 通过 |
| ApprovalTaskDetail 通过/驳回/转办/回滚/表单保存 | `:350/:436/:476/:503` | `submitting` 守卫 + finally；失败字段级/全局提示 | 通过 |
| OrgDirectory 新建/部门/关联/人员/重置密码 | `:315/:388/:497/:516/:538/:602` | busy 守卫 + finally + `*Error` 字段级 | 通过 |
| AttendanceApp 配置/分组/明细 | `:1354/:1767/:2216` | 无 busy 守卫；失败 toast 或 `groupEdit.error`，输入不清空 | 观察项（快速本地写，重复提交风险低） |
| StartedWork 催办 | `:201` `doUrge` | 先关确认框再异步，无 busy | 观察项（幂等催办，失败 toast） |
| JPushApp 操作 | `:281` `submitOp` | 先关表单再异步，无 busy | 观察项（失败 toast） |
| Personal 保存签名 | `:356-361` | 无 busy、无 disabled、catch 固定「保存失败」 | 观察项（未修） |
| Personal 头像/资料/密码 | `:335/:222/:286` | busy 守卫 + disabled/`onSettled` | 通过 |
| Settings 保存配置 | `:145` `persistConfigs` | `saving` 守卫 + finally | 通过 |
| AnnouncementAdmin / Content* / DraftBox / Collect / StartProcess | 各自 busy ref | 守卫 + finally | 通过 |

## 修复：CalendarApp 新建日程

`createEvent()` 现为：

1. `if (!activeCal.value || creatingEvent.value) return`
2. 校验 `title/startTime/endTime`，失败 `toast.error('标题与起止时间必填')` 并 return
3. 置 `creatingEvent = true`，`try { POST /calendar/event/create } finally { creatingEvent = false }`

## 证据

- 新测试 `src/views/CalendarApp.eventFormBusy.test.ts`（真挂载，mock sdk/vue-query/vue-router/toast）：
  缺字段提交 → 有提示且按钮不 disabled → 补全字段再次提交 → 创建请求恰好 1 次。
- 修前 RED：`AssertionError: 校验失败后按钮不得永久禁用: expected true to be false`（`CalendarApp.eventFormBusy.test.ts:107`）。
- 修后 GREEN：1 passed。
- 注入反证：把校验移回置位之后 → 同断言红；还原后 `CalendarApp.vue` SHA256
  `027C9BC61A3BE2A1442F2AC32CC7EBB6F1261278A142E5F4372D2F9BBA4FE7D1` 前后一致。
- 门禁：定向 vitest 1 passed；`pnpm typecheck`（apps/desktop，tsc --noEmit）EXIT=0；
  `node scripts/check-docs-integrity.mjs`（仓库根）EXIT=0，失效 0，tracked 7778。
- 既有红：`CalendarApp.business.contract.test.ts` 6 条中 5 failed，失败点
  `TypeError: Cannot read properties of undefined (reading 'value')` at `CalendarApp.vue:590`
  （该测试的 vue-query mock 未提供 error ref），与本单改动无关。
