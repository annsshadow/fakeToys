# 审批动作面服务端契约核对：retract / terminate / rollback / urge（t407）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 性质：只读核对 + 一处最小修复（状态机判据）。与 t406（前端接线）并行、独立。
- 方法：对每个动作找「路由 → handler → service → 存储读写」，两套端点都看：
  - `processplatform_assemble_surface`（surface，旧兼容面）
  - `processplatform_service_processing`（processing，真实业务面）

## 1. 五问表

| 动作 | 端点（file:line） | a) 权限 | b) 状态机 | c) 幂等 | d) 事务 | e) 契约 | 结论 |
|---|---|---|---|---|---|---|---|
| **retract** | surface `PUT /work/v2/{id}/retract` → `work.rs:1096-1116` | **无**：不带 session，按 id 直接 `SELECT PP_C_WORK` 返回 `{xid,xcreateTime,xupdateTime}` | 无状态判据（只读） | 天然幂等（不写） | 无写 | 返回 IdTimeRow | **有缺口（surface 是未鉴权的只读重复端点）** |
| **retract** | processing `PUT /work/{id}/retract` → `lib.rs:925-966` | 有：`u4_session` + `u4_require_actor(creator)`；非发起人/非 admin 403 | **修前无**：终态上仍会重复 retract | **修前无**：重复取消任务 | 是：`FOR UPDATE` + 同事务写 work/task | ActionResult<Value> | **已修状态机**（见 §2） |
| **terminate** | surface `POST /work/v2/{id}/terminate` → `work.rs:1216-1236` | **无**（同 retract）。`/terminate/manage` `:1239-1259` 同样无鉴权 | 无 | 不写 | 无 | IdTimeRow | **有缺口（surface 未鉴权）** |
| **terminate** | processing `POST /work/{id}/terminate` → `lib.rs:881-922` | 有：session + `u4_require_actor(creator)` | **修前无**：重复 terminate 会重复写 `x_record` | **修前无** | 是：`FOR UPDATE` + work 更新 + x_record 同事务 | ActionResult<Value> | **已修状态机** |
| **rollback** | surface `PUT /work/v2/{id}/rollback` → `work.rs:1156-1176` | **无**（mockputtopost 变体 `:1179-1213` 才有 `u4_require_work_actor`） | 无 | 不写 | 无 | IdTimeRow | **有缺口** |
| **rollback** | processing `work_v2_id_goback_core` → `lib.rs:968-1003` | **无 session / 无归属门**（函数签名只有 pool + id） | 无 | 重复执行会把 work 反复置 pending | 是（work/task/x_record 同一事务） | 内部函数 | **有缺口（权限）** |
| **urge** | surface：无路由 | — | — | — | — | — | 不存在于 surface |
| **urge** | processing `task_id_urge` `lib.rs:1478`、`touch_urge` `lib.rs:2362` / `u2.rs:2092` | 未逐行核对（本轮预算内只到定位） | — | — | — | — | **未核对** |

## 2. 本轮修复（最小改动 + 注入反证）

新增 `crates/processplatform_service_processing/src/work_actions.rs`：
- `validate_work_action(action, work_status)`：终态（completed/terminated/retracted/cancelled）上一律返回 `AppError::Forbidden`（403），非终态放行；
- 接入 `work_v2_id_terminate`（lib.rs）与 `work_v2_id_retract`：两者原本 `SELECT creator ... FOR UPDATE`，现在同一条锁查询带回 `work_status`，在归属门之后、写之前判定；
- 接线守卫 `handlers_call_the_state_machine_guard`（source-grep：lib.rs 必须出现 `WorkAction::Terminate` / `WorkAction::Retract`）。

注入反证（删掉 terminate 的判据调用）：

```
before sha256 39bda13f0a9822f10fb028263d0bb77b0daf9d60ff29d78e4ff7278ab2530897
injected exit 101      （work_actions 测试红）
after  sha256 39bda13f0a9822f10fb028263d0bb77b0daf9d60ff29d78e4ff7278ab2530897
```

## 3. 未修 / 需产品拍的缺口（只列不实施）

1. **surface 的 retract/rollback/terminate 是未鉴权的只读重复端点**（`work.rs:1096/1156/1216`）：任何人按 id 就能拿到 `PP_C_WORK` 的 id/时间戳。两种修法都超出「最小」：
   - 加 `u4_require_work_actor`（与 mockputtopost 变体一致）；
   - 或删掉这些重复路由——会改 `routes.rs` 并触发 openapi/mcp/parity/tests_generated 四类生成物重跑。
   **需 captain/产品拍**：这些端点是否仍在用、该保留还是删。
2. **`work_v2_id_goback_core` 无权限门**（`lib.rs:968`）：它是 rollback 的核心写路径，当前只靠调用方把关；若某个路由直接调它，任何人都能把任意 work 置回 pending。建议补 `u4_require_actor`（与 terminate/retract 同型），但需先确认所有调用方语义。
3. **urge 未核对**：`task_id_urge` / `touch_urge` 的权限、幂等（催办会不会重复发站内信）、事务未逐行读完。

## 4. 门禁与退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo +1.100.1 check -p processplatform_service_processing --all-targets` | 0 | Finished |
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| `cargo +1.100.1 test -p processplatform_service_processing --lib work_actions` | 0 | 3 passed（终态全拒 / 非终态放行 / 接线守卫） |
| `field_inventory_snapshot.py --check` | 未重跑（本轮预算） | 默认只扫 surface crate，本改动在 processing，预期无影响 |
| clippy | 未跑（本轮预算） | 该包是否已在 CI 启用 clippy 未确认 |
| 带库定向测试 | 未跑（本轮预算） | 状态机用例是纯函数，不依赖库 |

## 5. 未验证项

- 没有在带库环境里跑 handler 级用例（状态机判据是纯函数测试 + 接线 grep，不是端到端）。
- urge 三处未核对。
- surface 未鉴权端点的影响面（谁在调、是否公网可达）未评估。
