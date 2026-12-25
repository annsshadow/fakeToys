# t416 record list 分页读族会话+归属门收口

## ① 问题

- IDOR-P2-01（t412 C1）：`GET /processplatform/assemble/surface/record/list/workorworkcompleted/{id}/paging/{page}/size/{size}`
  （`processplatform_assemble_surface/src/routes.rs:965`）匿名可读任意 work 的完成/驳回/终止记录标题与时间；
  `shared_http/src/middleware/rbac.rs:370` 把 `/processplatform/assemble/surface/record/list` 注册为 Public。
- 同族只读代码确认同形无门：`GET record/list/job/{job}`（routes.rs:966）、
  `GET record/list/job/{job}/paging/{page}/size/{size}`（routes.rs:967、541）、p4 形状（routes.rs:543）、
  `GET readrecord/list/job/{job}`（routes.rs:964）。
- work id / job id 可由其他列表端点获得，构成可枚举。

## ② 根因

- `record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core`（`record.rs:103-125`）
  只做 SELECT，无 Session/归属门；非分页同名 handler 在 t136 已加门，分页 core 被两个 wrapper 复用却漏加。
- `record_list_job_job` / `_paging` / `readrecord_list_job_job` 从未取 Session，只依赖中间件，
  而 rbac 最长前缀匹配把 `/record/list`、`/readrecord/list` 归 Public，中间件层不提供登录保证。

## ③ 改动

- `processplatform_assemble_surface/src/record.rs`：
  - 分页 core 新增 `session: Option<Extension<shared::session::Session>>`：
    `u4_require_session` → `shared::db::acquire` → `u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted)`。
  - `record_list_job_job` / `record_list_job_job_paging_page_size_size`：Session 后
    `u4_resolve_work_for_job`（`guards.rs:183`）解析 work，再 `u4_work_read_access`。
  - 两个 core wrapper（`_paging`、`_p4`）透传 session。
- `processplatform_assemble_surface/src/readrecord.rs`：`readrecord_list_job_job` 同样 Session + resolve + 归属门。
- `processplatform_assemble_surface/src/tests_u2.rs`：t136 真实库用例新增 4 条 record 路由
  （paging、p4、job、job paging，expected `t136-xrec-own`）+ `readrecord/list/job` 匿名 401/他人 403/属主 200 断言块。

## ④ 验证

环境说明：Windows GNU 工具链 `cargo test` 链接 `printpdf.dll` 失败
（`ld.exe: error: export ordinal too large: 78491`），按 `backend/README.md` 以 Linux 为判据；
本次在 `rust:1.100-bookworm` 容器（cargo 1.100.1）+ 本任务创建的 PG16 容器中验证
（`DATABASE_URL` 指向容器内 5432，宿主 127.0.0.1:15432；131 条迁移由预编译二进制 `--migrate-only` 应用）。
Docker 只承载测试基础设施，服务收尾删除。

- RED（生产代码 stash、保留新断言）：
  `cargo test -p processplatform_assemble_surface --lib t136_ppc_read_endpoints_require_session_and_work_owner_real_db`
  → FAILED；断言「无会话必须 401：GET .../record/list/workorworkcompleted/t136-work-own/paging/1/size/10」，left 200，right 401。
- GREEN（恢复改动）：同命令 → 1 passed; 0 failed; 0 ignored。
- crate 全量 lib：801 passed; 2 failed; 12 ignored。
  - `dto_contract_id_time_row_other_modules_match_select`：既有失败（t397 台账已记录；读取 control.rs/keylock.rs/datarecord.rs，本 diff 未触碰）。
  - `t102_process_core_updates_require_owner_real_db`：既有失败。routes.rs:675 已由 GET 改 POST，
    测试仍以 GET 期望 401、实际 405；把本任务生产改动 stash 后单跑仍 FAILED，证明与本任务无关。
- `cargo check -p processplatform_assemble_surface --all-targets --locked`：通过。
- 未跑项（不是通过）：Windows 宿主 `cargo test` 无法链接（工具链限制，非测试失败）。

## ⑤ 结果与遗留风险

- 结果：`record/list` 与 `readrecord/list` 前缀下全部已盘点路由（536/541/542/543/964/965/966/967）
  现在均为「Session + work 归属门」：匿名 401、非属主 403、参与者/admin 200。

- 遗留风险：
  - rbac 仍把 `/record/list`、`/readrecord/list` 注册为 Public（中间件层不拦匿名），当前靠 handler 门；
    是否降为 Authenticated 需确认没有其他匿名产品流，未在本任务擅改。
  - `record_id_manage`（`record/manage/{id}` 与 `record/{id}/manage` 的 GET/PUT/DELETE 别名，`record.rs:180-200`）
    仍是无 Session 的只读 SELECT（P3 元数据 + t282 假写别名维度），未扩围。
  - `record/job/{job}/manage` POST 等 manage 变体按 t282 维度另行处理。

## 元数据 6 项

| 项 | 值 |
|---|---|
| 任务与尝试 | t416 / attempt 2 `06f04427-c1fb-4242-81fb-3b5fcf249926` |
| 范围 | 仅 `oa4rust/backend/crates/processplatform_assemble_surface` 与 `oa4rust/docs/ops`（未触碰浏览器令牌与其他子项目） |
| 依据 | t412 C1（IDOR-P2-01，IDOR register） |
| 红绿证据 | RED：匿名 200（期望 401）；GREEN：1 passed |
| 定向测试计数 | t136 用例 1 passed；crate 全量 801 passed / 2 failed（均既有）/ 12 ignored |
| 提交分组 | 代码+测试一个提交；台账文档追加提交 |
