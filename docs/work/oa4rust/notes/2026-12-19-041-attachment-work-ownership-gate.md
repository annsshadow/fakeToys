# 附件列表 job/workcompleted/flag 端点补归属门（t496）

- 日期：2026-12-19
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface/src/attachment.rs`、`tests_u2.rs`、`security_gate_tests.rs`
- 拍板规则（captain）：先由 job/workcompleted/flag 解析所属 work id，再复用 `u4_work_read_access`（admin ∪ work creator ∪ 当前任务 person），不新造权限规则。

## 1. 取证：外键与可空性

| 表 | 到 work 的外键 | 证据 |
|---|---|---|
| `x_job` | `work_id VARCHAR(255) NOT NULL` | `migrations/020_create_processplatform_tables.sql` 的 `CREATE TABLE x_job` |
| `x_workcompleted` | `work_id VARCHAR(255) NOT NULL` | 同文件 `x_workcompleted` |
| `flag` 端点 | 查询本身是 `"xwork" = $1 OR "xworkCompleted" = $1`（attachment.rs 原实现），所以 flag 既可能是 work id 也可能是 workcompleted id | 原 SQL 与注释 |

## 2. 改动

三个 handler 都改为：`u4_require_session` → 取连接 → 解析所属 work → `u4_work_read_access` → 再走原有列表查询：

- `attachment_u2_list_job_job`：`SELECT work_id FROM x_job WHERE id = $1`
- `attachment_u2_list_workcompleted_work_completed_id`：`SELECT work_id FROM x_workcompleted WHERE id = $1`
- `attachment_u2_list_workorworkcompleted_flag`：
  `SELECT COALESCE((SELECT id FROM x_work WHERE id = $1), (SELECT work_id FROM x_workcompleted WHERE id = $1))`

悬空 id 的口径（与同 crate 惯例一致）：`guards.rs` 的 work 解析注释明确「行不存在返回 None，由调用方按非 admin 统一 403、不做 404 存在性泄露处理」。因此新增本地 helper `u4_require_work_of`：解析到 work → 走 `u4_work_read_access`；解析不到 → 非 admin 403，admin 放行（列表自然为空）。

## 3. 带库测试（先红后绿）

新增 `security_gate_tests::surface_attachment_lists_require_work_access`：
- 匿名 → 三个端点均 401；
- 无关会话 → 403；
- 发起人（x_work.creator）→ job / workcompleted / flag 均 200；
- 当前办理人（x_task.person）→ flag 200；
- 悬空 id → 非 admin 403。

GREEN：`test security_gate_tests::security_gate_tests::surface_attachment_lists_require_work_access ... ok`（1 passed）。

**注入反证**（去掉 job 端点的 `u4_require_work_of` 调用，SHA256 还原一致）：

```
thread '…surface_attachment_lists_require_work_access' panicked at …security_gate_tests.rs:2097:
无关会话 job 必须 403（实际 Ok(()))
```

## 4. 既有测试同步（未放宽）

`tests_u2.rs` 的两条可达性用例按 t491 同法更新：三族附件列表现在都先过会话门，匿名期望从 `SERVICE_UNAVAILABLE`（mock 池）改为 `UNAUTHORIZED`（更严格，不是放宽）；注释同步。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 容器内 `cargo test --release -p processplatform_assemble_surface --lib`（一次性 PG16 + 全量迁移） | 0：784 passed; 0 failed; 11 ignored |
| 容器内 `… --lib -- --ignored`（带库用例） | 0：11 passed; 0 failed |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push；一次性 PG 已删除。
