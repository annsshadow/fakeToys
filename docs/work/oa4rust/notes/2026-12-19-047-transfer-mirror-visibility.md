# 转办残留核查：PP_C_TASK 兼容端点不会让原办理人仍可见

- 日期：2026-12-19
- 任务：t490（来源：t487 note §4）
- 结论：**无风险，不改代码**。下面给出带库断言与静态证据；另附 work 级读端点授权结论（含一条既有、与本单无关的缺口）。

## 1. 枚举：按 PP_C_TASK（及其它镜像表）读待办/详情的兼容端点

`processplatform_assemble_surface/src/task.rs` 里读 `PP_C_TASK` 的 handler 与其路由（节选，完整列表见脚本口径）：

| 面 | handler | 代表路由 |
|---|---|---|
| 待办总数 | `task_count_filter`（:15） | `GET /processplatform/assemble/surface/task/count/filter` |
| 属性过滤项 | `task_filter_attribute`（:63-75） | `GET .../task/filter/attribute` |
| 按人列表 | `task_list_person_person_exclude_draft_isExcludeDraft_manage`（:265/:371） | `GET .../task/list/person/person/exclude/draft/manage/{isExcludeDraft}` |
| keyset 翻页 | `task_list_id_next_count` 等（:416-662） | `GET .../task/list/{id}/next/{count}` 家族 |
| v2 列表/计数 | `task_v2_list` / `task_v2_count`（:682-718） | `GET .../task/v2/list`、`/task/v2/count` |
| 其它 | `task_list_job_job`、`task_list_work_work`、`task_list_date_...` | 各自路由 |

镜像表另一族：`PP_C_TASK_PROCESS_MODE`（`mode.rs`）、`PP_C_TASKCOMPLETED`（已办投影，新栈有写入口）。

**前端是否在用**：`grep 'task/(list|v2|count|filter)'` 在 `oa4rust/frontend`（排除测试）只命中
`/processplatform/assemble/surface/task/list/my/paging/{page}/size/{size}`（`domainFacades.ts:82/85/96`、
`index.ts:144`）——它读的是 canonical `x_task`（`surface/src/task.rs:321` `AND t.person = $3`）。
**没有任何前端调用** PP_C_TASK 那批兼容端点。第三方是否在用：本仓没有证据（如实标注）。

## 2. 判定：「仍可见」是否真实发生（带库断言，不靠读代码猜）

关键事实：**PP_C_TASK 在 Rust 侧没有写入方**。
`INSERT INTO PP_C_TASK` 全 backend 0 命中（唯一命中是 `pp_c_taskcompleted` 的已办投影，
`processplatform_service_processing/src/lib.rs:632`）；`migrations/*.sql` 也没有 seed `PP_C_TASK`。
也就是说它不是 `x_task` 的镜像，同一任务不会同时存在于两表。

在已迁移的一次性 PG（postgres:16-alpine，55465，用完已删）上实跑（原文节选）：

```sql
INSERT INTO x_work (id, title, process, work_status, creator) VALUES ('t490-work','t','p','pending','t490-creator');
INSERT INTO x_task (id, work, person, task_status, title) VALUES ('t490-task','t490-work','t490-old','active','t');
SELECT COUNT(*) FROM PP_C_TASK WHERE xperson = 't490-old';            -- legacy_old_before = 0
UPDATE x_task SET person = 't490-new' WHERE id = 't490-task';          -- 转办的实质写
INSERT INTO x_record (...) VALUES (...,'transfer',...,'t490-old',NOW());
SELECT COUNT(*) FROM PP_C_TASK WHERE xperson = 't490-old';            -- legacy_old_after = 0
SELECT COUNT(*) FROM PP_C_TASK WHERE xperson = 't490-new';            -- legacy_new_after = 0
SELECT COUNT(*) FROM x_task t
 WHERE t.deleted_at IS NULL AND t.task_status IN ('active','pending','processing')
   AND t.person = 't490-old';                                          -- canonical_old = 0
SELECT COUNT(*) FROM x_task t
 WHERE t.deleted_at IS NULL AND t.task_status IN ('active','pending','processing')
   AND t.person = 't490-new';                                          -- canonical_new = 1
```

结论：老路径对**原人和新人都是 0 行**（因为镜像里根本没有这行任务），canonical 待办则原人 0、新人 1。
所以「转办后原人在兼容端点仍可见」**不会真实发生**。

前提（可证伪）：如果将来有人给 `PP_C_TASK` 加写入方（把新栈任务镜像进去），上述断言就会失效，
届时必须在转办事务里同步镜像（或让兼容端点改读 `x_task`）。本 note 就是这条前提的记录。

## 3. work 级读端点的授权（只给结论，不扩面）

| 端点 | 门 | 转办后原人 |
|---|---|---|
| 任务详情 `GET /task/{id}` | `u4_require_actors(Task)`（processing lib.rs:1973；列 = x_task.person ∪ x_work.creator ∪ admin） | 403（除非他是发起人/admin） |
| work 详情/流水 `worklog/list/...` | `u4_work_read_access`（surface guards.rs:130 = admin ∪ x_work.creator ∪ 当前 x_task.person） | 403（同上） |
| work 处理态 `work_id_processing` | `u4_require_actor(x_work.creator)` | 403（同上） |
| 附件列表 `attachment_u2_list_work_work_id`（surface attachment.rs:18） | **无会话、无归属门** | 可读（任何人按 work id 都可读） |

最后一行是**既有缺口、与转办无关**（它连 session 都不取），按任务「不扩面」只记录，不修。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p processplatform_service_processing`（一次性 PG 55465，已删） | 0（lib 273 passed / 23 ignored；集成 1/1/1 passed） |
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0（该 crate 含 printpdf，Windows GNU 无法链接测试，如实记录，改用 check） |
| `cargo +1.100.1 fmt --check` | 0 |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test` | 0（357 files / 2659 tests passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 限制

- 第三方客户端是否使用兼容端点无法证明（仓库外）。
- 带库断言的转办写是用等价 SQL 复现（同一 `UPDATE x_task SET person` 与 `INSERT x_record`），
  没有起完整服务走 HTTP；结论依赖的是「PP_C_TASK 无写入方」这一静态事实，而不是转办实现细节。
- 仅核查 PP_C_TASK / 其读端点；其它镜像表（PP_C_TASK_PROCESS_MODE 等）同理不在转办写入范围内。
