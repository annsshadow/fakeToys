# 写方法只读假成功：数据破坏类第一批收口（t440）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-030-write-method-routes-audit.md`（t437）§3 全表
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（未碰其它 crate、未碰前端、未 git 写）

## 1. 本批清单（note §3 里 delete/reset/save/create/update 语义）

| 干净路径（写方法，改前只 SELECT） | 处置 |
|---|---|
| `POST /…/read/reset/manage/{id}`、`PUT /…/read/{id}/reset/manage` | 委托 `read_id_reset_manage_mockputtopost`（归属门 + UPDATE `PP_C_READ`） |
| `POST /…/task/reset/manage/{id}`、`PUT /…/task/{id}/reset/manage` | 委托 `task_id_reset_manage_mockputtopost`（归属门 + UPDATE `PP_C_TASK`） |
| `POST /…/workcompleted/delete/manage/{id}`、`DELETE /…/workcompleted/{id}/delete/manage` | 委托 `workcompleted_id_delete_manage_mockdeletetoget`（归属门 + `DELETE FROM PP_C_WORKCOMPLETED`） |
| `POST /…/review/create/work`、`POST /…/review/create/workcompleted` | 委托 `processplatform_service_processing::u2::review_create_work(completed)`（admin 门 + `INSERT INTO x_review`） |
| `POST /…/sign/save/task/{taskId}` | 无真实实现 → `u4_require_session` 后 `AppError::NotImplemented`（501） |
| `POST /…/correlation/update/job/{job}` | 同上 |

（路由注册位置：surface `routes.rs:488/489/546/547/577/594/595/722/723/854/950/951/1049/1050/1170/1171`。）

## 2. 改法

- **有真实实现可委托的**：干净路径 handler 的签名补上 `Option<Extension<Session>>`，直接调用同族 mock 别名（或 service_processing 的真实实现）。响应形状：read/task/workcompleted 仍是 `IdTimeRow`；review create 跟随真实实现变成 `ActionResult<Value>`（与 t413 对 surface retract 的处置一致）。
- **无真实对应物的**：会话门（匿名 401）后返回 `AppError::NotImplemented`（501），不再「只 SELECT 一行 xid 就 200」。
- 同族别名行为未改，无双写。

## 3. 带库测试与注入反证

新增 `security_gate_tests::surface_clean_path_write_methods_land_or_fail_explicitly`：
① workcompleted DELETE 干净路径：匿名 401、非属主 403 且行仍在、属主 200 且行**真被删除**；
② read/task 的 PUT reset/manage：匿名 401、非属主 403、属主 200 且 `xupdateTime` **真被改写**；
③ sign/correlation：匿名 401、有会话 **501**。

GREEN：
```
test security_gate_tests::security_gate_tests::surface_clean_path_write_methods_land_or_fail_explicitly ... ok
test result: ok. 1 passed; 0 failed; 792 filtered out
```

注入反证（各文件改后再按 SHA256 还原，全部一致）：

```
### 注入 workcompleted（传 None 代替 session）
assertion `left == right` failed: 非属主删除必须 403
  left: 401
 right: 403

### 注入 read（传 None 代替 session）
assertion `left == right` failed: pp_c_read 非属主重置必须 403
  left: 401
 right: 403

### 注入 sign（去掉 NotImplemented 改回 200）
assertion `left == right` failed: 有会话时必须明确 501（不得只 SELECT 一行就回 200）
  left: 200
 right: 501
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 容器内 `cargo test --release -p processplatform_assemble_surface --lib surface_clean_path_write_methods_land_or_fail_explicitly -- --ignored`（一次性 PG16 + 全量迁移） | 0（1 passed） |
| `python scripts/field_inventory_snapshot.py --check` | 0（handlers 689→685、selects 543→536、unparsed 165→173；快照已重生成，diff 51+/145−） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未做（留给第二/三批）

- `v2/list/create/{next,prev}` 分页族（第二批）。
- 326 条 mock 别名成对整理（第三批）。
- 带 Session 的 96 条只读写方法（M 级）。
