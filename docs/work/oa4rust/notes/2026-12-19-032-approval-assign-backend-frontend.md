# 转办扩成「指派/转办」：发起人可指派 + 当前处理人 + 人员选择（t441）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-031-approval-return-assign-options.md`（选项 C 已拍板）
- 范围：`processplatform_service_processing`（task_transfer）、`apps/desktop` 的审批详情页与相关契约测试。未加迁移、未做退回语义、未引入新依赖。

## 1. 后端：`task_transfer`（POST /task/{id}/transfer/{person}）

改前：会话门 + 锁 task + `u4_require_actor(x_task.person)` + 状态守卫 + 改 person + `x_record(creator='system')` + 返回 `{id,newPerson}`。

改后（最小语义增量）：
- **授权面**（写进代码注释）：
  `admin` ∪ `当前办理人（x_task.person）` ∪ `发起人（x_work.creator）` ∪ `上游办理人（x_workcompleted 里 creator=本人 的已办记录）`；
  不满足 → 403（不是「任何登录用户都能指派」）。
- **状态守卫**沿用 `active/pending/processing`，终态 400 明确文案：`task status is {}，无法指派/转办`。
- **响应**：`{id, fromPerson, toPerson, person, newPerson}`（`person`/`newPerson` = 新处理人，保留旧键兼容）。
- **审计** `x_record(record_type='transfer')`：
  `content={"action":"assign","fromPerson":…,"toPerson":…,"operator":<会话人>}`，`creator=<会话人>`（不再写 `system`）。

## 2. 后端带库测试

新增 `security_gate_tests::ppsvc_r441_assign_authorization_and_record`：
陌生会话 403、发起人可指派、上游办理人可指派、record 的 action/fromPerson/toPerson/operator 与 creator、终态 4xx。

GREEN：
```
test security_gate_tests::security_gate_tests::ppsvc_r441_assign_authorization_and_record ... ok
test result: ok. 1 passed; 0 failed; 295 filtered out
```

注入反证（三次，每次还原并校验 SHA256 一致）：
```
# A 发起人授权失效
thread '…ppsvc_r441_assign_authorization_and_record' panicked at …/security_gate_tests.rs:3305:
发起人应可指派（实际 Err(Forbidden)）

# B 上游授权失效 → test result: FAILED. 0 passed; 1 failed

# C x_record creator 改回 system
assertion `left == right` failed
  left: "system"
 right: "u441-upstream-…"
```

## 3. 前端：`ApprovalTaskDetail.vue`

- **可见性按角色**：`canAssign = actionable || isAdminRole || initiator === me`（`useSession`；发起人取 `basic.creator`）。只有 `canAssign` 才渲染指派面板。
- **当前处理人**：`data-testid="transfer-current-person"`，展开面板时用 `orgPersonService.getPersonDetail(id)` 解析姓名（失败退回显示 id）。
- **目标人选择**：`<OrganizationSelector>` + `searchAssignPersons`（`orgPersonService.searchPeople` 真目录；过滤自己与当前处理人），不再手输 id。
- **按钮文案**「指派/转办」；**二次确认**（`ConfirmDialog`，`askTransfer` 只开框，`@confirm="submitTransfer"`）；**busy 防重复**（`submitting`）；**错误透传**（`describeFailure` 保留服务端原文）；**成功后 invalidate** 详情 + 待办 + 工作台。

## 4. 前端契约测试（3 例）与 RED→GREEN

新增 `views/ApprovalTaskDetail.assign.contract.test.ts`：①可见性按角色（含 `basic.value.creator` 与 `v-if="canAssign"`、当前处理人姓名解析）；②目录选人 + 二次确认 + 真实端点 + busy 守卫；③成功后刷新三条 queryKey + 失败透传。

RED（把视图临时还原成 HEAD，随后还原、SHA256 一致）：
```
RED exit = 1
Test Files  1 failed (1)
Tests  2 failed | 1 passed (3)
AssertionError: expected '…' to contain 'from \'@oa4rust/sdk/vue\''
AssertionError: expected '…' to contain '<OrganizationSelector'
```
（③ 在改前已绿，因为它钉的是 t418 已有的刷新与错误透传；①② 是本轮新增语义。）

GREEN：
```
✓ frontend/apps/desktop/src/views/ApprovalTaskDetail.assign.contract.test.ts (3 tests)
Tests  3 passed (3)
```

## 5. 既有测试同步（未放宽任何断言）

视图新增 `useSession` 依赖后，10 个挂载它的既有测试因 `setup function` 报错。只在它们里补一行 mock：
`vi.mock('@oa4rust/sdk/vue', () => ({ useSession: () => ({ state: { user: { unique: 'u-…', roles: [] } } }) }))`
（R547、R538、approvalDetailReturnState、R500、R532、R546、R78、R51、R53b、R526、R83）。断言本身一字未改。

## 6. 门禁退出码

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p processplatform_service_processing --all-targets` | 0 |
| `cargo +1.100.1 fmt --check`（相关 crate） | 0 |
| 容器内带库 `cargo test --release -p processplatform_service_processing --lib ppsvc_r441_assign_authorization_and_record -- --ignored` | 0（1 passed） |
| `cd oa4rust && pnpm exec vitest run`（全量） | 0（见任务回报） |
| `cd oa4rust && pnpm typecheck` | 0 |
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
