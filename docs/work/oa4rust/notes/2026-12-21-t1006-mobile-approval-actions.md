# t1006 · 移动端审批动作面对齐（mobile 缺失但后端支持的动作）

日期：2026-12-21 · 任务：t1006（attempt 3ac45767-2eb2-4b50-ace5-f9844b63850e）

## 一端一名

- **desktop**：`oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.vue`
- **mobile**：`oa4rust/mobile/src/pages/process/process.vue`（uni-app H5/小程序；`laiyipao/miniapp` 是游戏端，没有任何审批页面）
- **后端**：`oa4rust/backend/crates/processplatform_service_processing/src/routes.rs`

## 取证

| 动作 | desktop | mobile | 后端 routes.rs |
|---|---|---|---|
| 通过 | `ApprovalTaskDetail.vue:105` `submit('approve')` → `:350` | `process.vue:357`/`:424` `act(row,'approve')` → `:280` | `:62 POST /task/{id}/complete` |
| 驳回 | `:104` `submit('reject')` | `:356`/`:423` | `:63 POST /task/{id}/reject` |
| 退回 | `:146` 退回面板 `:154` 提交 → `:476 submitRollback` → 门面 `rollbackTask(workId, reason)` | 无 | `:230 PUT /processplatform/service/processing/work/v2/{id}/rollback`（另有 `:135 GET /v2/rollback/{work}/{id}` 空壳路由） |
| 转办 | `:113` 指派/转办面板 `:128` → `:436 submitTransfer` → `transferTask(taskId, person)` | 无 | `:64 POST /task/{id}/transfer/{person}` |
| 催办 | `StartedWorkView.vue` `doUrge` | 无 | `:115 GET /task/urge/{id}` |
| 终止 / 撤回 | `StartedWorkView.vue` `doTerminate` / `doRetract` | 无 | `:55 POST /work/{id}/terminate`、`:56 POST /work/{id}/retract`（v2 空壳；真实撤回走 v3 `:136`） |
| 认领 | 无 | 无 | `:61 POST /task/{id}/claim` |
| 加签 | 无 | 无 | `:121 POST /task/v3/add/{id}` |

后端还有 `task/{id}/will`、`task/v2/{id}/pause|resume|reset`、`v2/goback`、`v2/reroute` 等管理端点，desktop 与 mobile 都没有入口。

## 判定表：mobile 缺失且 desktop 已有的动作

| 动作 | 是否应补 mobile | 理由 |
|---|---|---|
| 退回 | **应补（本单已补）** | 后端有状态机守卫 + 归属门；交互只需一个必填原因输入框，mobile 已有 `uni.showModal({showInput})` 模式；当前办理人权限与通过/驳回相同。 |
| 转办 | 暂不补 | 需要人员选择器（desktop 有人员目录下拉）；mobile 无人员选择组件，用 id 输入框体验差且易错，应单独设计并复用组织目录接口。 |
| 催办 / 终止 / 撤回 | 不补 | 它们作用于「我发起」的 work，入口属于已发起列表而非审批详情；真实撤回在 v3 且 desktop 已有专门页面，mobile 应先做列表级入口，另立单。 |
| 加签 | 不补 | desktop 也没有入口，不满足「桌面端已有」；产品口径未定。 |

## 实施

1. `oa4rust/mobile/src/services/index.ts`：`processApi.rollbackTask(workId, reason)` →
   `mapi.put('/processplatform/service/processing/work/v2/${workId}/rollback', { reason }, { discardResponse: true })`，与 desktop 门面同一端点/方法/请求体。
2. `oa4rust/mobile/src/pages/process/process.vue`：
   - `actRollback()`：详情里取 `workIdOf(row)`，busy 守卫，`uni.showModal` 收集必填原因；空原因提示「请填写退回原因」且不发请求。
   - `runRollback(workId, reason)`：`onceAction` 防重，成功后「已退回上一节点」→ `closeDetail()` → `loadFirst()`；失败原样展示服务端 `message`。
   - 详情动作栏（仅待办页签）新增「退回」按钮（`role=button tabindex=0`，tap/Enter/Space）。
3. 顺带修复 `runAction`：`onceAction` 节流命中时原先直接 `return`，`busy` 不会复位，会永久禁用所有审批按钮；现在命中时也释放 busy。

## 证据

- 为什么不是真挂载：`oa4rust/mobile/vitest.config.ts:21` 环境是 `node`，工作区未安装 jsdom / happy-dom / @vue/test-utils，且本单不得新增依赖。沿用本包既有约定（`process.detailSection.test.ts`）：从 `process.vue` 抽取真实脚本片段，在 vm 沙箱里用真实 `processApi` 桩、uni 桩和真 `feedback` 模块驱动，断言运行时行为。
- 新测试 `oa4rust/mobile/src/pages/process/process.rollback.test.ts`：
  ① 成功：`rollbackTask('work-1','材料不全')`（原因去空白）→ 成功提示 → 关闭详情 → 刷新；
  ② 空白原因：不发请求、提示「请填写退回原因」、busy 释放；
  ③ 失败：服务端原文透传、详情不关闭、busy 释放；
  ④ 取消：不发请求；
  ⑤ `services.rollbackTask` 精确命中端点/方法/请求体。
- 先红后绿：对 HEAD `process.vue`（无 `actRollback`）运行 = **5 failed（5）**，抽取断言即失败；恢复后 5 passed。`process.vue` SHA256 `2EB1D3EB1A66DFF2928816A7662E31D1C1767D5C51D321078D191A196925F718` 前后一致。
- 注入反证：把 `feedback.error(e instanceof Error ? e.message : '退回失败')` 改成固定「退回失败」→ 仅 ③ 红（1 failed | 4 passed）；还原后 SHA256 同上，前后一致。
- 门禁：`pnpm typecheck`（tsc --noEmit）EXIT=0；定向 vitest 5 passed；docs-integrity EXIT=0（失效 0，tracked 7809）。
