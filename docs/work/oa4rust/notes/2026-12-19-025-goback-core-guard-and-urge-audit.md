# goback_core 归属门收口 + urge 三处审计（t414）

- 日期：2026-12-19
- 来源：t407 note §3.2/§3.3（`docs/work/oa4rust/notes/2026-12-19-020-approval-actions-server-contract.md`）
- 范围：`oa4rust/backend/crates/processplatform_service_processing`

## A. work_v2_id_goback_core 归属门

**改前核查（不是只信任务描述）**：核心 `work_v2_id_goback_core` 的签名确实只有 `pool + id`，但两个调用点（`work_v2_id_goback`、`work_v2_id_goback_p2`，`lib.rs`）**各自已经调用** `u4_require_work_owner(&pool.0, session, &id)`，并带注释；`security_gate_tests.rs` 里也有带库用例「陌生会话回退他人 work 必须 403 / 发起人回退自己的 work 应放行」。也就是说「任何人可按 id 回退」在当前字节上**不成立**（t407 的 note 记录的是更早的状态）。

**仍做的收口（defense-in-depth）**：把归属门移进核心，按 terminate/retract 同型写法：

- `work_v2_id_goback_core(pool, session: &shared::session::Session, id)`：事务内先 `SELECT creator FROM x_work WHERE id = $1 FOR UPDATE`，再 `u4_require_actor(&pool.0, session, creator)`（空 creator 仅 admin，与原 `u4_require_work_owner` 同口径）；
- 两个调用点改为 `u4_session(session)?` 后传入。语义等价，并把「新增调用点忘门」从这个核心里消除。

**验证**（容器 + 一次性 PG + 全量迁移）：
```
cargo test --release -p processplatform_service_processing --lib ppsvc_r7_data_and_work_v2_writes_require_owner_and_admin -- --ignored
test ... ppsvc_r7_data_and_work_v2_writes_require_owner_and_admin ... ok
test result: ok. 1 passed; 0 failed; 0 ignored
```
注：该用例在 HEAD 上本来就通过（门在调用点），所以**没有 RED 可留**；本次是等价收口，不是行为修复。

## B. urge 三处核对

| 实现 | 是否注册 | a) 权限/归属 | b) 幂等（重复通知） | c) 事务 | d) 已完成 | 结论 |
|---|---|---|---|---|---|---|
| `task_id_urge`（lib.rs:1478） | 是（`task/{id}/urge`、`task/urge/{id}`） | 会话必填 + `u4_require_actors(Task)`（本人或 admin） | 每次调用插一条 `x_record(urge)`；只是日志事件，无站内信发送 | tx：读行（无 FOR UPDATE）→ 插入 → 提交 | 显式 `BadRequest("该任务已结束（当前状态：…），无需催办"）`，不写记录 | 无阻断缺陷；重复催办=多条日志（可接受，日志语义） |
| `u2::touch_urge`（u2.rs:2092，**唯一注册的 touch/urge**） | 是（routes.rs:206） | `require_admin_opt`（无会话 401、非 admin 403，已有测试） | SQL 带 `NOT EXISTS`（同 work 已有 urge 记录则不再插）→ 每个 work 至多一条，幂等 | 单条 `INSERT … SELECT`，原子 | 只选 `task_status='active'` | 行为正确；观察：`creator` 硬编码 `'system'`（与 t148 修过的 task_id_urge 不同，属可追溯性小缺陷） |
| `touch_urge`（lib.rs:2383） | **否**（全仓无注册） | **无 session、无门** | 无（每次插一条） | tx 但无锁 | 无 | **死代码 + 危险模式**：它 `UPDATE x_task SET task_status='urged'`，正是 t157 修掉的「一催办待办就消失」缺陷；一旦被接线就是漏洞 |

**修复选择**：本轮只做 A 的收口（任务要求「必须做」），B 未改代码：
- `u2::touch_urge` 的 `creator='system'` 是低危可追溯性问题，修它需要带库测试夹具（admin 会话 + 24h 前 active task），收益低于风险；
- `lib.rs:2383` 的死代码建议删除（或接线前先补齐门与 t157 语义），已在此如实列出交给后续单。

## 门禁与退出码

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p processplatform_service_processing --all-targets` | exit 0 |
| `cargo +1.100.1 fmt -p processplatform_service_processing -- --check` | exit 0 |
| 容器内 `cargo test --release -p processplatform_service_processing --lib ppsvc_r7_data_and_work_v2_writes_require_owner_and_admin -- --ignored` | exit 0（1 passed） |
| `python scripts/field_inventory_snapshot.py --check` | exit 0（handlers=693, selects=547, unbacked=97, unused=65, unparsed=157。快照文件与 HEAD 无 diff：任务期间仓库被并发提交推进，我的变更没有改变该文件） |
