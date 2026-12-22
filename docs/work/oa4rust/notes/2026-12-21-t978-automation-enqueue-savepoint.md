# 自动化入队改为 savepoint 事务内原子（t978）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 接 t974（note 2026-12-21-t974-automation-rule-match.md §3 记录的偏差）。

## 1. 取证与选择

`task_complete` 的事务在结尾一次性提交。两种方案：
- **A) SAVEPOINT**：入队前 `SAVEPOINT automation_enqueue`；失败 `ROLLBACK TO SAVEPOINT` 再继续 commit → 入队与业务同事务原子，且失败不会把事务打成 aborted。
- B) 保留 commit 后入队：commit 成功而入队失败时事件丢失（at-least-once 缺口）。

PG 支持 savepoint，代码路径允许（`deadpool_postgres::Transaction` 满足 `GenericClient`），**选 A**。

## 2. 实现

- `automation_outbox.rs` 新增 `enqueue_with_savepoint(tx, event_type, task_id, payload)`：
  `SAVEPOINT automation_enqueue` → `enqueue_matching_rules` →
  成功 `RELEASE SAVEPOINT` 并返回条数；失败 `ROLLBACK TO SAVEPOINT` 并把错误交还调用方。
- `task_complete`：原来在 `tx.commit()` 之后的入队块**移进事务内**（最终 commit 之前），失败只 `tracing::warn!`，不返回错误。

## 3. 带库测试（`savepoint_tests`，一次性 PG16 + 126 迁移）

```
enqueue_commits_with_the_business_transaction                          ... ok
enqueue_failure_rolls_back_to_savepoint_and_business_still_commits      ... ok
test result: ok. 2 passed
```

- 成功路径：事务内可见、提交后仍在。
- 失败路径：用 `BEFORE INSERT` 触发器注入异常 → 入队返回 Err → 事务仍可查询、可提交、outbox 无残留。

## 4. 注入反证

把 `ROLLBACK TO SAVEPOINT automation_enqueue` 改成 `RELEASE SAVEPOINT automation_enqueue`：

```
panicked at automation_outbox.rs: savepoint 回滚后事务必须仍可用:
  current transaction is aborted, commands ignored until end of transaction block
test result: FAILED. 1 passed; 1 failed
```

文件 SHA256 还原一致（restore=True），复跑 2 passed。
（复跑前要手工清理注入留下的触发器与规则行：测试在 panic 前不会执行到 DROP TRIGGER。这一点和 t974 的清理问题同类。）

## 5. 测试清理修正

`rule_match_tests` 的清理不再依赖 `rule_id LIKE 't974-%'`（rule_id 是数字 id）：改为按 `payload->>'task_id' LIKE 't-974%'` 删 outbox、按 `name LIKE 't974-%'` 删规则。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check --workspace --all-targets` | 0（39.00s） |
| 目标 crate 带库测试（savepoint 2 条） | 0 |
| surface / mcp snapshot --check | 0 / 0 |
| row_type_audit --check | 0 |
| docs-integrity | 0 |
