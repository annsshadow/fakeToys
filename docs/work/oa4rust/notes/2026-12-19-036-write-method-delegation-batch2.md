# 只读假成功第一批：核实与 workcompleted 删除语义修复

- 日期：2026-12-19（工作树取证时间）
- 任务：t450（承 t438 审计 §4 / §6）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（`src/workcompleted.rs`、
  `src/dto/idtime.rs`、新 `tests/workcompleted_delete_manage.rs`）

## 1. 第一批清单逐项核实（结论：大部分已在 t440/t446 收敛）

先按 t438 §3/§4 的清单读了每个「干净路径」与它的真实别名，结果如下（file:line 为当前树）：

| 干净路径 | 现状 | 证据 |
|---|---|---|
| `DELETE workcompleted/{id}/delete/manage` | 已委托 `_mockdeletetoget` | `src/workcompleted.rs:615-623`（注释写 t440） |
| `PUT/POST read/{id}/reset/manage` | 已委托 `_mockputtopost` | `src/read.rs:1154-1162` |
| `PUT/POST task/{id}/reset/manage` | 已委托 `_mockputtopost` | `src/task.rs:1408-1416` |
| `POST sign/save/task/{taskId}` | 会话门 + `Err(NotImplemented)`（无真实写库语义） | `src/sign.rs:53-65` |
| `POST review/create/work` | 委托 `processplatform_service_processing::u2::review_create_work` | `src/review.rs:56-69` |
| `POST review/create/workcompleted` | 同上（委托 service_processing 同族实现） | `src/review.rs:84+` |
| `POST correlation/update/job/{job}` | 会话门 + `Err(NotImplemented)`（无真实写库语义） | `src/correlation.rs:119-130` |
| `v2/list/create/{id}/{next,prev}/{count}` 系列 | 已有 `u4_require_session`，但仍是「POST 只读」 | 例：`src/read.rs:686+`；属 t438 §6 优先级 2 的**路由形状**问题（读操作却用 POST），本轮不动、留待人工 |

即：第一批里**没有**再需要「干净路径 → 委托」的条目。按任务要求不重复已收敛的项，也不为空清单编语义。

## 2. 本轮新发现并修复的真缺陷（workcompleted 删除返回错信封）

`workcompleted_id_delete_manage_mockdeletetoget` 里 DELETE 写了两遍，SELECT 夹在两次 DELETE 之间：

1. 第一次 DELETE 成功（1 行）；
2. SELECT 同一行 → 已经没了 → `None`；
3. 第二次 DELETE → 0 行 → `return error("workcompleted not found")`。

净效果：**数据删了，但客户端收到 error 信封**（`ExceptionEntityNotExist`），会以为失败而重试。

修法（`src/workcompleted.rs`）：先 SELECT 取行（不存在 → error），再 DELETE 一次（0 行 → error），
最后 `ActionResult::success(IdTimeRow::from_row(&row))`。响应形状不变（`ActionResult<IdTimeRow>`）。

### RED 原文（旧实现，带库）

```
assertion `left == right` failed: 成功删除必须回成功信封：
{"count":0,"date":"...","message":"workcompleted not found","position":0,
 "prompt":"com.x.base.core.project.exception.ExceptionEntityNotExist","size":-1,"spent":0,"type":"error"}
  left: String("error")
 right: "success"
```

### GREEN

`test delete_manage_really_deletes_and_reports_success ... ok`（1 passed）。

测试 `tests/workcompleted_delete_manage.rs`（scratch 库，按 `tests/pp_paging_order.rs` 的模式）：

- 匿名调用 → `Err(Unauthorized)`，且行数不变（一个字节都没写）；
- 授权（admin session）→ 成功信封且行真的被删除；
- 重复调用 → error 信封，且不误删别的行。

## 3. 账本计数重钉（只改数字，不改判据）

`src/dto/idtime.rs` 的「窄三键投影数量」逐文件清单有 5 处陈旧值（另有 correlation 一处我在本轮先改），
全部是此前「委托真实实现」的提交把 handler 里的 SELECT 挪走后留下的漂移：

| 文件 | 旧期望 | 实测 |
|---|--:|--:|
| correlation.rs | 5 | 4 |
| read.rs | 36 | 35 |
| review.rs | 17 | 15 |
| sign.rs | 7 | 6 |
| task.rs | 46 | 45 |
| workcompleted.rs | 23 | 22 |

判据（逐文件精确计数）一字未改，只把期望值对齐到当前代码；对账脚本见 §5 的说明（临时脚本，不入库）。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p processplatform_assemble_surface`（Linux 容器 + 一次性 PG 55463，已删除，先 `--migrate-only`） | **0**：lib 784 passed / 10 ignored；集成 `batch_download_gate` 2、`form_null_process_definition` 1、`pp_paging_order` 2、`workcompleted_delete_manage` 1 |
| `cargo +1.100.1 fmt --check` | 0（先 `cargo fmt -p processplatform_assemble_surface`） |
| `cargo +1.100.1 clippy -p processplatform_assemble_surface --all-targets` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未做 / 留待人工

- 其余 326 条只读假成功：本单只做第一批，且第一批已由前序任务收敛。
- 449 条「无法判定」族：无法从别名推断语义，不动。
- `v2/list/create` 系列：读操作挂在 POST 上，属路由形状问题（t438 §6 优先级 2），需产品/契约拍板。
- `path_lock`/多 worker 等并发限制不在本单。
- 计数对账用临时脚本完成，未入库；快照与生成物无路由变化，未重跑生成器。
