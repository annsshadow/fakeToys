# 审批自动化第二批：outbox 投递 worker（t972）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`crates/processplatform_service_processing/src/automation_outbox.rs`（新）+ `lib.rs` 注册 + 本 note。未接 ticker、未改 handler、未发真实网络。

## 1. 实现

| 关注点 | 实现 |
|---|---|
| 认领 | 单条 `UPDATE x_automation_outbox o SET lease_until = now()+300s, attempts = o.attempts+1, updated_at=now() WHERE o.id IN (SELECT id ... WHERE status='pending' AND next_attempt_at<=now() AND (lease_until IS NULL OR lease_until < now()) ORDER BY id FOR UPDATE SKIP LOCKED LIMIT $1) RETURNING o.id, o.event_key, o.payload, o.attempts` |
| 投递抽象 | `trait OutboxSender { fn send(&self, url, payload) -> impl Future<Output=Result<(),String>> + Send }`；生产实现留 TODO（不写 reqwest） |
| 结果 | 成功 → `delivered`；失败且 `attempts < 5` → `pending` + `next_attempt_at = now()+backoff`（1m/5m/30m/2h/12h）；否则 `failed` |
| 租约 | 认领时加 300s 租约；崩溃后过期即可被重新认领（认领条件含 `lease_until < now()`） |
| 一轮 | `run_outbox_once(client, sender, limit)` 返回 `(delivered, retry, failed)`；payload 缺 `url` 时按失败处理 |

## 2. 带库测试（`outbox_worker_tests`，全部 `#[ignore]`）

一次性 PG16 + 全部 125 个前向迁移后实跑：

```
success_marks_delivered            ... ok
failure_schedules_backoff          ... ok
max_attempts_marks_failed          ... ok
expired_lease_is_reclaimed          ... ok
concurrent_workers_do_not_double_claim ... ok
test result: ok. 5 passed; 0 failed
```

> 这些用例共享同一个库，用模块内 `DB_TEST_LOCK` 串行执行，避免互相清理对方的行（首次并行跑时 3 条假红）。

## 3. 注入反证

把认领 SQL 的 `FOR UPDATE SKIP LOCKED LIMIT $1` 改成 `FOR UPDATE LIMIT $1`：

```
test ... concurrent_workers_do_not_double_claim ... FAILED
canceling statement due to statement timeout
  where_: "while locking tuple (0,26) in relation \"x_automation_outbox\""
```

（B 的 `statement_timeout=500ms` 撞上 A 未提交的行锁 ⇒ 没有 SKIP LOCKED 时必然重复等待。）
文件 SHA256 还原一致，复跑 1 passed。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check --workspace --all-targets` | 0（44.67s） |
| 目标 crate 带库测试（outbox worker 5 条） | 0 |
| surface snapshot --check | 0（685/539/81/97/46/174） |
| mcp snapshot --check | 0 |
| row_type_audit --check | 0 |
| cms snapshot --check | 未重跑（t969 已确认它因**他人的已提交 cms 变更**而陈旧，非本单范围） |
| docs-integrity | 0 |
