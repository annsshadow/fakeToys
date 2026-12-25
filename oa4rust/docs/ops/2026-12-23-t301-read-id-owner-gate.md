# 2026-12-23 t301 IDOR-17：`/read/{id}` 归属门与 PUT 405

- 元数据：任务 t301（IDOR-17，承接 t302 定位更正）｜ attempt 0b911614-423c-43b1-9fd1-b0ee10d6c02b ｜ 执行主体 oa-owner-2 ｜ 日期 2026-12-23 ｜ 父提交 3c6b14768 ｜ 判定 PASS（定向测试全绿）

## 依据

- IDOR-17：`GET /processplatform/assemble/surface/read/{id}` 与 `PUT` 同路径此前共用只读 handler `read_id`（`read.rs:865-885`），不取会话、不校归属，可按 id 读取任意人的已阅记录（`xperson`、`xidentity`、`xunit`、`xtitle` 等 17 列）。
- 同类基准：`readrecord.rs:30-38`（t136 口径：无会话 401 → work 归属 403，不做存在性泄露）；`guards.rs` 的 `u4_require_session`、`require_actor_opt`、`u4_work_read_access`。
- 约束：仅改 `oa4rust/`；不碰浏览器与浏览器令牌。

## 改动

1. **`processplatform_assemble_surface/src/read.rs` `read_id`**：新增 `Option<Extension<Session>>`，`u4_require_session` 先于任何 SQL（匿名 401）；归属 = `xperson` 本人 ∪ work 维度（`x_work.creator` / `x_task.person`），admin 旁路；两者都不成立 403；无属主源（xperson 与 xwork 均空）只允许 admin。
2. **行不存在**：admin 保留原 200 `read not found` 信封；非 admin 统一 403（不泄露存在性）。
3. **`read.rs` 新增 `read_id_method_not_allowed`**：`PUT /read/{id}` 不再复用只读 handler（假写别名），返回显式 405 信封并指向对应 GET。
4. **`routes.rs:917`**：`put(read_id)` → `put(read_id_method_not_allowed)`；路由形状保留（`parity/src/generated_tests.rs` 断言该路径 PUT 存在，不动生成物）。
5. **`tests_u2.rs` 新增真库跨用户用例 `read_id_requires_owner_and_put_is_405_real_db`**：r1 `xperson=A`；r2 `xperson=B` 但 `work.creator=A`；r3 无属主源。断言匿名 401、B 403 且响应不含 A 的 identity/unit/title/xperson、PUT 属主与非属主均 405、A GET 200 含 title-A、work 维度回退 200、无属主源 403。

## 验证

真库：PostgreSQL 16 本机容器，`oa4rust` 库（迁移 131 个版本 / 387 张表）；测试命令为容器内 `cargo test --release --locked --target-dir <target>`（带 `DATABASE_URL`、`DB_REQUIRED=1`）。

- RED：临时还原 `read.rs` / `routes.rs` 到 HEAD（保留新用例），匿名 GET 返回 200（期望 401）→ 用例失败。
- GREEN：恢复修复后新用例 1 passed。
- read 族回归（真库）：106 passed / 0 failed / 0 ignored。
- `cargo fmt -p processplatform_assemble_surface -- --check` 通过（顺带整理了同 crate 内的格式漂移：routes.rs import 顺序与 t286 用例换行，无语义变化）。
- `cargo clippy -p processplatform_assemble_surface --all-targets --no-deps -- -D warnings` 通过。

## 结果

- 提交 `a9d0426a6`（代码+测试），本台账为后续提交。
- `PUT /read/{id}` 不再返回 200 假成功；匿名不可读；非属主不可读；属主与 work 维度属主可读；无属主源仅 admin。

## 遗留风险

- admin 旁路未在真库用例覆盖（需角色表夹具，属主/陌生人/匿名三档已覆盖；`is_admin` 自身有既有测试）。
- `read_id_manage` 等管理变体走独立 handler，属 t268 已登记的 P3，本任务不改语义。
- `shared::response::error_response` 对 405 的 `prompt` 字段填 `ExceptionInternal`（既有工厂默认），前端应以 HTTP status 判断。
- 未再生 parity/openapi 生成物：路由集合未变，无需。
