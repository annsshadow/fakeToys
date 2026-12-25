# t629 processplatform documentversion/snap 跨用户读口 Session 与归属门（修 t625-1）

## 元数据（6 项）

- 任务: t629（attempt 2，修 t625 只读巡检候选 1）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + lib 318/0/68 串行 + check --tests + rustfmt）
- 范围: 仅 `oa4rust/backend/crates/processplatform_service_processing/` 与本台账
- 提交: 追加提交（不改写历史）
- 关联: t625 只读巡检、t352 内容读门契约（同 crate 范式）
- 修正: t653 按 t650 复核订正同族读口审计行号为函数头（`2379→2377`、`2400→2397`、`4125→4103`、`3072→3007`、`2849→2857`）

## 依据

- t625 巡检：`documentversion_work_work`、`snap_work_workId_type_snap`、
  `snap_workcompleted_workCompletedId_type_snapworkcompleted` 三读口返回
  `x_document_version.content` / `x_snap.snap_data`，无 Session、无归属门；
  写端 `documentversion_create`（u2.rs:2322）与 `x_snap` 写端已用
  `u4_require_actor_of` / `u4_require_work_owner`；未认证 `list/{category}`
  （lib.rs:191）可枚举 `x_work.id`，据此可越权取他人全文。
- 路由：`routes.rs:92` GET `/documentversion/{work}/{work}`、
  `routes.rs:108` GET `/snap/snap/{work}/{workId}/{type}`、
  `routes.rs:111` GET `/snap/workcompleted/snapworkcompleted/{workCompletedId}/{type}`，
  `src/lib.rs:138` 整表 merge 挂载；RBAC 未命中 Public 前缀 → 默认 Authenticated，
  缺陷为登录用户跨用户读。

## 改动

- `src/lib.rs` `documentversion_work_work`：加
  `session: Option<Extension<shared::session::Session>>`，进入后先
  `u4_require_work_owner(&pool.0, session, &work_id).await?`，再执行原
  显式投影 SQL（`SELECT id, work_id, version, content, creator, create_time`）。
- `src/lib.rs` `snap_work_workId_type_snap`：同加 Session + 同一 owner 门。
- `src/lib.rs` `snap_workcompleted_workCompletedId_type_snapworkcompleted`：加
  Session；先按显式投影读 `x_workcompleted.work_id`（不存在仍 404），再以父
  work 调 `u4_require_work_owner`，最后读 `x_snap`。
- `u4_require_work_owner`（lib.rs:474）：内部 `u4_session` → 匿名 401；creator 非空
  → 本人或 admin；creator 空/行不存在 → 仅 admin。三处均复用，无新增门实现。
- 顺带修复 HEAD 既有编译断裂：`tests/nullable_create_time.rs` 以 2 参调用
  `work_list`（HEAD 已要求 `session` 3 参），补
  `Some(Extension(shared::testing::test_session("p1")))` 使 `cargo check --tests`
  可过、用例真跑（属同一 crate 测试编译修复，不涉及业务逻辑）。
- 未改 `routes.rs`（路径/方法/门中间件不变）；无 `SELECT *`。

## 验证

- RED（父版 lib.rs + 新契约）：`T629_documentversion_work_work_ANON status=200
  leaked=true`，匿名取到 canary → 断言 401 失败。
- GREEN（修复后真库，`DB_REQUIRED` 不设、`DATABASE_URL` 指向本地 loopback 容器库、
  `MIGRATIONS_DIR=backend/migrations`）：
  `t629_docver_snap_read_gates_contract` `1 passed; 0 failed; 0 ignored`，
  3 路由 × 4 臂：匿名 401 无 canary、B 403 无 canary、A 200、admin 200。
- 回归：
  - `cargo test -p processplatform_service_processing --lib -- --test-threads=1`
    → `318 passed; 0 failed; 68 ignored`（串行；并行下 `t140_2/t140_3` 为
    `test_pool` 共享表互扰的既有 flake：父版同套件 `316 passed; 2 failed`，
    修复后 `317 passed; 1 failed`，非本次引入）。
  - `t352_content_read_gate_contract` → `1 passed`。
  - `tests/nullable_create_time.rs` → `1 passed`。
  - `cargo check --tests -p processplatform_service_processing` → 0 error
    （workspace 根为 `oa4rust/backend`；合约字面 `cd oa4rust` 无 Cargo.toml）。
  - `rustfmt --edition 2024 --config skip_children=true --check` 本次 3 文件 0 diff；
    `security_gate_tests.rs` 的既存 rustfmt 漂移非本次改动，未触碰。
- 同族读口排查（只记录）：`x_snap` 其余读口已收口——`snap_id`(:2377)、
  `snap_id_restore`(:2397)、`workcompleted_flag_rollback`(:4103) 走
  `u4_require_actors`，`process_id_complex`(:3007) 走
  `u4_require_work_read_access`；`data_work_id_path`(:2857，读 tasks/reviews/
  snapshots) 当前未在 routes.rs 挂载，仍无门，列入遗留。

## 结果

- t625 候选 1 的三条 P1 内容读口收口：匿名 401、非属主 403 且响应不含
  `content`/`snap_data`、发起人/admin 200；无 SELECT *，信封与路由形状不变。
- 独立验收待办：按 t629 契约在干净检出演绿/红并核对计数。

## 遗留风险

- `data_work_id_path`（lib.rs:2857）无门但未挂载；若未来挂载需同批加
  `u4_require_work_read_access`。
- `nullable_create_time.rs` 的 arity 断裂说明 crate 的 `cargo check --tests`
  未被 CI 覆盖（HEAD 即失败），建议纳入门禁。
- 并行 lib 套件的 `t140_2/t140_3` 既有 flake 未修（共享 `test_pool` 表互扰），
  本次以串行计数为准并在本条注明。
- parity 三路由匿名探测由旧 200 变 401（奇数体 JSON），未跑全量 parity。
