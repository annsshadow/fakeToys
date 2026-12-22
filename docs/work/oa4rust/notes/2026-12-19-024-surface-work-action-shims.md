# surface 兼容面 retract/rollback/terminate 收口（绝不再假成功）

- 日期：2026-12-19（工作树取证时间）
- 任务：t413（来源：t407 note §3.1）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（`work.rs`、`dto/idtime.rs`、
  `security_gate_tests.rs`、`tests/batch_download_gate.rs`、`Cargo.toml`）+ 本文件

## 1. 事实复核

`src/work.rs`（迁移前）：

| handler | 行号 | 行为 |
|---|--:|---|
| `work_v2_id_retract` | 1096 | 只 `SELECT xid, xcreateTime, xupdateTime FROM PP_C_WORK` 就 `ActionResult::success(IdTimeRow)`；无 session 参数 |
| `work_v2_id_rollback` | 1156 | 同上 |
| `work_v2_id_terminate` | 1216 | 同上 |
| `work_v2_id_terminate_manage` | 1239 | 同上（GET） |
| `..._retract_mockputtopost` | 1119 | 反而有 `u4_require_work_actor` + `UPDATE xupdateTime` |

即：**匿名请求得到 200**，看起来动作成功，实际一行都没写。

### 1.1 调用方核查

全仓 grep 路径字面量与函数名（`frontend/`、`mobile/src/`、`e2e/`）：

```
work/v2/.../(retract|rollback|terminate)|work_v2_id_(retract|rollback|terminate)
→ 只有两条测试文件里的注释命中：
  frontend/apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts
  frontend/apps/desktop/src/views/StartedWorkView.retract.contract.test.ts
```

没有产品调用方，也没有 mobile 调用方。

## 2. 决策：委托真实实现

### 2.1 依赖图

- `processplatform_assemble_surface/Cargo.toml`：只依赖 `shared`，**不依赖** processing；
- `processplatform_service_processing/Cargo.toml`：只依赖 `shared`，**不依赖** surface。

⇒ 给 surface 加 `processplatform_service_processing = { path = "../processplatform_service_processing" }`
不产生环，可以委托。

### 2.2 真实实现（`processplatform_service_processing/src/lib.rs`）

| surface 端点 | 委托到 | 行号 | 真实行为 |
|---|---|--:|---|
| `PUT .../work/v2/{id}/retract` | `work_v2_id_retract` | 946 | `u4_session` 401 门 → 锁 work 行 → `u4_require_actor` 归属门 → 事务：work 置 `retracted`、该 work 全部 task 置 `cancelled` → commit → 回读 |
| `PUT .../work/v2/{id}/rollback` | `work_v2_id_rollback` | 1027 附近 | `u4_require_work_owner` 归属门 → `work_v2_id_rollback_core`（事务回滚） |
| `POST .../work/v2/{id}/terminate` | `work_v2_id_terminate` | 892 | 401 门 → 锁行 → 归属门 → `work_actions::validate_work_action(Terminate, work_status)` 状态机 → 事务写 `terminated` + x_record → commit |
| `GET .../work/v2/terminate/manage/{id}` | **无对应物** | — | 见 §2.3 |

### 2.3 `terminate/manage` 没有真实对应物

processing 里只有 `GET /work/v2/{id}/terminate`，没有 `terminate/manage`。按「宁可明确失败，绝不假成功」：

- 先 `u4_require_work_actor`（无会话 401、非属主且非 admin 403）；
- 再返回 `AppError::NotImplemented` → **501** `ExceptionNotImplemented`。

### 2.4 响应形状

信封不变（`ActionResult`），`data` 从 `IdTimeRow {id, createTime, updateTime}` 变成 `x_work` 的完整行
（`row_to_json`，snake_case 字段）。因为**没有任何调用方**（§1.1），这不会破坏客户端；
严格兼容需要把真实响应再裁回三键，但那会丢掉真实结果，未做。若 captain 要求，可在本次之上再加一层投影。

## 3. 删除选项（评估，不在本轮做）

删掉 4 条 surface 路由的代价：

- `routes.rs` 4 行（`:1142`、`:1144`、`:1153`、`:1154`）；
- 需要重跑并检查 4 类生成物：openapi（`gen_openapi_paths.py` + `check_openapi_up_to_date.py`）、
  parity（`generate_parity_tests.py` + `check_generated_tests_up_to_date.py`）、
  mcp（`gen_mcp_tools.py`）、`tests_generated.rs`；
- 还要同步 `dto/idtime.rs` 的契约表（本轮已同步）与 `security_gate_tests.rs`。

本轮按任务要求**不删除**，供 captain 拍板：委托之后这 4 条已经是真实动作的别名，
删除的收益只剩「少 4 条重复路由」，成本是四类生成物重跑 + 兼容面缩小。

## 4. 测试（可证伪）

### 4.1 匿名不得假成功（RED 原文，迁移前）

```
assertion `left == right` failed: PUT /processplatform/assemble/surface/work/v2/r413-work/retract:
匿名必须 401（不得假成功），实际 200 OK
{"type":"error","message":"work not found","date":"2026-12-18 16:40:58","spent":0,"size":-1,"count":0,"position":0,
 "prompt":"com.x.base.core.project.exception.ExceptionEntityNotExist"}
  left: 200
 right: 401
```

（行不存在时是 200 + error 信封；行存在时是 200 + success + 数据。）

### 4.2 迁移后（GREEN）

- `work_action_shims_reject_anonymous`：四条端点（PUT retract / PUT rollback / POST terminate /
  GET terminate/manage）匿名全部 401。
- 带库 `work_action_shims_owner_writes_stranger_forbidden_manage_501`：
  - 非属主 `r413-stranger` → **403**；
  - 属主 `r413-owner` → **200**，且库中 `x_work.work_status = retracted`、`x_task.task_status = cancelled`
    （**真实写入**，不是 success 却无写）；
  - 属主调 `terminate/manage` → **501** 且响应含 `NotImplemented`。

### 4.3 既有陈旧守卫（顺手修，与本任务无关）

`tests/batch_download_gate.rs` 只读 `src/lib.rs`，而 `u2_att_batch_zip` 已被早前重构搬到
`src/u2_support.rs:672`、两个下载 handler 在 `src/attachment.rs:802/812`，所以该守卫在 HEAD 上一直红。
本轮把它改成同时读三份源码（语义不变），crate 测试门禁才全绿。

## 5. 门禁（exit code）

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 |
| `cargo +1.100.1 test -p processplatform_assemble_surface`（Linux 容器 + 一次性 PG 55462，已删） | 0（lib 783 passed / 9 ignored；集成 2 / 1 / 2 passed） |
| `cargo +1.100.1 fmt --check` | 0 |
| `python scripts/check_openapi_up_to_date.py` | 0（生成物与路由源码一致） |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 |
| `python scripts/check_generated_tests_up_to_date.py` | **1（既有陈旧，与本改动无关）** |

最后一项的原文是生成物与生成器输出不一致（例如 `committed: async fn test_touch_urge()` vs
`generated: async fn test_review_create_work()`）。本轮没有增删任何路由，也没有改
`generate_parity_tests.py`，所以不是本改动造成的；没有重跑生成器（会把别的在途改动一并写进生成物）。

## 6. 限制 / 后续

- `*/mockputtopost` 变体仍只 `touch xupdateTime`（有 actor 门，但不执行动作）。本轮未改，建议后续一并委托。
- 委托后 surface 侧不再读 `PP_C_WORK`（真实实现用 `x_work`）。两张表本来就是分开的模型，
  旧代码只是读而不写，所以没有数据迁移问题。
- 未在浏览器里实点；`terminate` 的状态机判据由 processing 侧既有测试与本次带库用例共同覆盖。
