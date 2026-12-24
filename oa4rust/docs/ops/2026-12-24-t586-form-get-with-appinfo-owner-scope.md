# t586 form_get_with_appinfo_u3 属主收口与 t573 台账复核

## 元数据（6 项）

- 任务: t586（attempt 3，修 t581 F1/F2/F3）
- 日期: 2026-12-24
- 状态: PASS（隔离真库 RED→GREEN + 全量 lib 461/0/4 + cargo check --tests 通过）
- 范围: 仅 `oa4rust/`（cms_assemble_control 属主门控与守卫、t573 台账修订、本台账）
- 提交: 追加提交（不改写历史提交）
- 关联: t581 独立验收 F1/F2、t573 台账校对 F3

## 依据

t581 对 t573 提交 `c730dabc8147ca94e6b7da3327c0ff2c1d42d2ea` 独立验收：代码 5 处修复与真库 RED→GREEN、全量 460 passed / 0 failed / 4 ignored 均 PASS，但提出三条台账/遗留问题：

- F1（medium）：`oa4rust/backend/crates/cms_assemble_control/src/lib.rs:12746`
  `form_get_with_appinfo_u3`（`routes.rs:711` `GET /form/{id}/appinfo/{appFlag}`）
  无 Session 且 `SELECT *` 返回 `definition`，台账未列；须按 t561/t573 同口径收口并补真库 RED→GREEN 守卫。
- F2（medium）：`oa4rust/docs/ops/2026-12-24-t573-same-family-form-export-gates.md`
  仅 3 个二级节、元数据 3 项，不满足「依据/改动/验证/结果/遗留风险」五段式与 6 元数据门禁。
- F3（low）：该台账多处 `lib.rs` 行号按父提交编写，随提交 +48 行系统性漂移；
  且 `:22` RED 断言 pin `:1658` 不是断言行 `:1664`。

静态核对：`openapi/src/lib.rs:7608-7622` 已声明 401；`tests_generated.rs:6800-6826`
与 `parity/src/generated_tests.rs:12308-12328` 仅做匿名 route-presence 探针（401 非空 body 仍通过），
前端生产代码 0 调用该路由；但该路由确实匿名可达且泄漏表单 definition，需服务端收口。

## 改动

- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:12746`
  `form_get_with_appinfo_u3`：新增
  `session: Option<Extension<shared::session::Session>>` + `require_session(session)?`
  + `is_admin(&pool, &session.person_unique)`；
  SQL 由 `SELECT * FROM x_cms_form WHERE id = $1 AND app_id = $2 AND deleted_at IS NULL`
  收口为显式投影 `id, app_id, name, definition, status, creator, create_time::text`
  并追加 `AND (creator = $3 OR $4)`，与 t561/t573 五处列表口径一致
  （匿名 401、跨属主因 WHERE 过滤返回 `form not found`、本人/管理员 200）。
- `oa4rust/backend/crates/cms_assemble_control/src/security_gate_tests_read_a_b1.rs:1995-2043`
  新增 `b1_cms_form_get_with_appinfo_owner_scope`（断言首行 `:2014`）：
  真库建 A 的 draft 表单 `r6a1-t586-<uuid>`（canary `canary-r6a1-t586`），
  校验匿名 401 且不含 canary/id、B 200 且不含 canary/id、A 与 ADMIN 200 且含 canary/id，
  末尾清理。
- `oa4rust/docs/ops/2026-12-24-t573-same-family-form-export-gates.md`：
  补齐 6 项元数据与「依据/改动/验证/结果/遗留风险」五段式，
  按当前 HEAD 重钉全部 `lib.rs` 行号
  （5388/5283,5316,5326,5336,5346/5528/5420,5429/7112,7121,7130/5356/5502,5560/7167/5466-5500/12746），
  守卫断言行 `:1664`、`:1725`、`:1788`，`tests_u2.rs:642` 与 401 断言 `:707`；
  不改动原有 RED 实测读数。

## 验证

隔离真库：本地 `postgres:16` 容器 `t586-pg`（127.0.0.1:55434，`POSTGRES_HOST_AUTH_METHOD=trust`，
131 个迁移由 `cargo run --quiet --bin oa4rust -- --migrate-only` 应用：131 applied / 0 skipped）；
`rust:1.100.1-bookworm` 容器 `t586-rust`（挂载 `oa4rust` 与 `target-linux` 缓存，
`DATABASE_URL=postgres://oa4rust@172.17.0.3:5432/oa4rust`、`DB_REQUIRED=1`）。

- RED（临时还原 HEAD `lib.rs`，新守卫不变）：
  `cargo test -p cms_assemble_control --lib b1_cms_form_get_with_appinfo_owner_scope -- --nocapture --test-threads=1`
  → FAILED，`security_gate_tests_read_a_b1.rs:2014:9`：
  `assertion left == right failed: 匿名 GET /form/r6a1-t586-df45791f-b690-4e78-ada0-42e6bec9f3f0/appinfo/r6a1-t586-app 必须 401: {"data":{"appId":"r6a1-t586-app","creator":"r6a1-a","definition":{"canary":"canary-r6a1-t586"},"id":"r6a1-t586-df45791f-b690-4e78-ada0-42e6bec9f3f0","name":"r6a1-t586-form","status":"draft"},"type":"success",...}`，`left: 200 / right: 401`；
  并清理 RED 残留 fixture 1 行。
- GREEN（恢复修复版 `lib.rs`）：
  `cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → **461 passed / 0 failed / 4 ignored**（t573 为 460/0/4，新增本守卫 +1）。
- 契约命令：`cd oa4rust && cargo check --tests` 字面执行 exit 101
  （`could not find Cargo.toml in ...\oa4rust or any parent directory`，Cargo 工作区实际在 `oa4rust/backend`）；
  等价全工作区 `cd /work/oa4rust && cargo check --tests --manifest-path backend/Cargo.toml` →
  `Finished dev profile` 通过（3m12s）。
- 格式：`rustfmt --edition 2024 --check crates/cms_assemble_control/src/lib.rs crates/cms_assemble_control/src/security_gate_tests_read_a_b1.rs` → exit 0（0 差异）。

## 结果

- t581 F1 已以服务端 Session + creator/admin + 显式投影收口，真库 RED→GREEN 反证成立，全量 461/0/4 无回归。
- t581 F2/F3 已补齐 t573 台账的五段式、6 元数据与 HEAD 精确行号；未改 t573 源码与实测读数。
- 两份台账与两处 Rust 文件均只落在 `oa4rust/`，未触及团队其他成员在 augmentor 的在途改动。

## 遗留风险

- 契约文本 `cd oa4rust && cargo check --tests` 与仓库实际工作区位置（`oa4rust/backend/Cargo.toml`）不一致，
  后续验收需按 `oa4rust/backend` 执行或在 `oa4rust` 下带 `--manifest-path backend/Cargo.toml`。
- `x_cms_form.creator` 为空的历史行现在仅管理员可见（沿袭 t561/t573 口径）；写入侧是否回填 creator 未在本批改动。
- `routes.rs:711` 仍是 `.route(..., get(...))` 而非 `get_service`，但已由 `require_session` 拒绝匿名；
  若后续统一路由风格可按 t461 口径改为 `get_service`，非本批安全阻塞。
- `shared_http/src/middleware/constants.rs` 与 `rbac.rs` 的匿名前缀清单未为该路由新增豁免，保持默认鉴权。
