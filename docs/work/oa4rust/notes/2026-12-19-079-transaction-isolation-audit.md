# 事务隔离级别一致性审计：多读快照与 check-then-act（t630）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`（排除测试/生成文件）
- 结论：**未确认到真缺陷；零代码改动**（本 note 之外未写仓库）。

## 1. 枚举：显式事务与隔离级别

- `.transaction()` 调用点：**75** 个。
- 显式隔离级别设置（`REPEATABLE READ` / `SERIALIZABLE` / `SET TRANSACTION` / `isolation_level` / `IsolationLevel` / `build_transaction`）：**0 处**。
- 结论：全部事务跑 PostgreSQL 默认的 **READ COMMITTED**（每条语句取新快照）。

## 2. 候选与逐个判定

| 候选类 | 例子 | 判定 | 理由 |
|---|---|---|---|
| 分页「先 count 再 list」两次查询 | `organization_assemble_control/u2_person.rs::person_list_filter_paging`（count_sql 与 data_sql 两条语句，无事务） | **良性，记录** | 只影响分页总数与当前页可能差一行；不参与授权/写入决策。并发下最坏是页尾多/少一行，前端可刷新。 |
| 详情「先读主行再读关联」 | 如 person detail / work detail 的多条读 | **良性，记录** | 每条读独立且各自带门；响应字段可能来自相邻快照，但没有跨读的一致性决策。 |
| 写事务 check-then-act（普通 SELECT 判存在 → INSERT） | 全仓 | **排除** | 已在 t615（note 074）逐个扫过：无「存在性判断 → 无 ON CONFLICT 的 INSERT」。插入都有唯一键或 `ON CONFLICT` 兜底。 |
| 写事务内的读改写 | 例 task_complete / work_delete | **排除** | 已在 t612（note 073）与 t615 审计：读在 `FOR UPDATE` 内，或 SQL 侧原子更新，或有条件写 + RowsAffected。 |
| 授权链多读（会话 → 人员状态 → 角色） | `shared_http/src/middleware/*` | **良性，记录** | 权限撤回的最坏效果是「本请求看到混合快照」，下一次请求即收敛；标准 Web 语义，不值得为它加 SERIALIZABLE。 |

## 3. 为什么没有改

- 没有任何一条读依赖「另一次读的快照必须相同」才能正确：授权决策不跨读拼装，写入用锁/条件写/唯一键守。
- 改成 REPEATABLE READ 或 SERIALIZABLE 会引入序列化失败重试面（411–413 行需处理），代价大于收益，且不解决任何已证实的问题。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

无代码改动，未起带库 PG。未碰 `.local.keys`，未 git add/commit/push。
