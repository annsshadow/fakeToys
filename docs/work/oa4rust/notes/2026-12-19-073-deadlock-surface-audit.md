# 数据库死锁面审计：加锁顺序一致性 + 并发复现（t612）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/processplatform_service_processing/src/{u2.rs, security_gate_tests.rs}`
- 结论：**复现并修了一个真死锁**（`work_delete` ↔ `task_complete` 的 x_work/x_task ABBA）。

## 1. 扫描方法

脚本（只读，未入库）对每个含 `transaction()` 的函数体做括号配对，按出现顺序抽取 SQL 字面量里的加锁事件：

- `FOR UPDATE / FOR SHARE` → 该语句第一个表（`FROM`）；
- `UPDATE / DELETE / INSERT` → 目标表。

得到 **31 个事务函数**的加锁序列，再两两比较：共享 ≥2 张表且顺序相反的 → 候选。共 **5 对**。

## 2. 候选与判定

| 候选 | 判定 |
|---|---|
| `work_delete`（x_work → x_task）↔ `task_complete`（x_task → x_work） | **真死锁，已复现并修复** |
| `touch_merge`（x_work UPDATE → INSERT x_workcompleted）↔ `wc_rollback_flag`（x_workcompleted FOR UPDATE → x_work UPDATE → DELETE x_workcompleted） | **未复现**：INSERT 的是**新行**，x_workcompleted 的 `work_id` 上没有唯一索引/FK，与对方 FOR UPDATE/DELETE 的既有行不冲突，构不成等待环 |
| `work_complete` ↔ `wc_rollback_flag` | 同上（x_workcompleted 侧是新行 INSERT） |
| `task_complete` ↔ `gateway_join`（x_record） | **未复现**：x_record 都是新行 INSERT，无冲突 |

## 3. 复现（一次性 PG16，两条 psql 会话，真实迁移后的表）

```
S1（task_complete 顺序）: BEGIN; SELECT id FROM x_task WHERE id='t1' FOR UPDATE; pg_sleep(1.5);
                         UPDATE x_work SET work_status='completed' WHERE id='w1'; COMMIT;
S2（work_delete 顺序）  : BEGIN; SELECT creator FROM x_work WHERE id='w1' FOR UPDATE; pg_sleep(1.5);
                         DELETE FROM x_task WHERE work='w1'; COMMIT;
```

原文：

```
ERROR:  deadlock detected
DETAIL:  Process 339 waits for ShareLock on transaction 2175; blocked by process 346.
CONTEXT:  while updating tuple (0,1) in relation "x_work"
```

## 4. 修复（最小）

`u2.rs::work_delete`：归属门读 `creator` 时**去掉 `FOR UPDATE`**（只是读发起人做授权判断），保持子表（x_timer_job / x_task / x_draft）先删、`x_work` 最后删（它的行锁由最后那条 DELETE 自然获得）。这样全仓的 x_task → x_work 顺序一致。

## 5. 并发测试（先红后绿）

`security_gate_tests::ppsvc_work_delete_does_not_deadlock_with_task_locks`：
并发事务 A 模仿 task_complete 锁序（先 `x_task FOR UPDATE`，睡 300ms 再写 x_work），随后调用**真实** `u2::work_delete`。

- 修复后 GREEN：`... ppsvc_work_delete_does_not_deadlock_with_task_locks ... ok`
- **注入反证**（把 `FOR UPDATE` 还原，随后 SHA256 还原一致）：

```
thread '…ppsvc_work_delete_does_not_deadlock_with_task_locks' panicked:
work_delete 不得与 task 锁构成死锁（实际 Err(InternalWithSource { … code: SqlState(E40P01),
message: "deadlock detected",
detail: "Process 369 waits for ShareLock on transaction 2193; blocked by process 368.\n
Process 368 waits for ShareLock on transaction 2194; blocked by process 369.",
where_: "while deleting tuple (0,3) in relation \"x_task\"" … })）
```

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 容器内 `cargo test -p processplatform_service_processing --lib -- --ignored`（一次性 PG） | 0（24 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push；一次性 PG 已删除。
