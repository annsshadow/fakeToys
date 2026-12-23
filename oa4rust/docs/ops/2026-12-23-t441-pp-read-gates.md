# t441 pp 快照与 work/job/instance 读口归属门

## 背景

t437 只读普查发现：`GET /processplatform/assemble/surface/snap/{id}`、
`GET /processplatform/service/processing/instance/{executionId}`、
`GET /processplatform/service/processing/work/list`、
`GET /processplatform/service/processing/process/{id}/complex`
以及 `data/work/{id}`、`data/job/{job}` 系列既不取 Session 也不校归属，
任一调用者可按键值读取他人的快照、流程、任务、工作数据（含 `activity_token`、
办理人）以及全表 work 分页。

## 范围

- `crates/processplatform_assemble_surface/src/snap.rs`
- `crates/processplatform_service_processing/src/lib.rs`
- 路由表未改（方法/路径不变）；未动相邻的 `data_work_id_path`、`data_work_id_delete`。

## 改动

- snap：`snap_u2_get` 增加 `Option<Extension<Session>>`，先 `u4_require_session`
  （401 先于任何 SQL）；取行后按 `row.work` 走 `u4_work_read_access`
  （admin 旁路；work 发起人或 task 参与人；其余 403）。`snap_id_mockdeletetoget`
  代理同步透传 Session。行不存在保持原 `snap not found` 语义。
- service：新增 `u4_require_work_read_access(pool, &Session, work_id)`，与 surface
  `u4_work_read_access` 同口径（admin 旁路；`x_work.creator` 或 `x_task.person`；
  其余 403）。六个 handler 先 `u4_session`（无会话 401 先于 DB），id 型端点再校
  work 归属；`work_list` 非 admin 追加「creator 或 task 参与人」过滤，count 与
  rows 使用同一条件。
- 测试：service 新增 `t441_read_gate_tests`（dead_pool 证明无会话 401 不触库）；
  surface 新增 `t441_snap_gate_tests`（同）。

## 验证

- `cargo check -p processplatform_service_processing -p processplatform_assemble_surface`：通过。
- `cargo test -p processplatform_service_processing --lib t441_read_gate_tests`：1 passed。
- `cargo test -p processplatform_assemble_surface --lib t441_snap_gate_tests`：
  未能链接。本机 mingw ld 报 `export ordinal too large: 78491`（printpdf.dll 的已知
  PE ordinal 上限），与本次改动无关；该 crate 的 `cargo check` 已通过。
- 真库臂（非属主 403、属主/admin 200）未执行：本环境无 PostgreSQL/DATABASE_URL。

## 风险与后续

- 归属口径为「creator 或 task 参与人」，与 surface 既有读门一致；比仅 creator 宽，
  可避免审批人保存表单（`PUT data/work/{id}`）被误 403。若产品要求仅 creator，
  可在 helper 中收窄。
- `data_job_job` 在 surface 的单段路由与 `Path<(String, String)>` 不匹配
  （t437 C5），不在本次范围。
- 相邻 `data_work_id_path`（lib.rs:2809）仍是按 id 读口无门，建议下一批。
- 空 creator 且非 task 参与人的行：非 admin 一律 403（与 surface 同口径）。
