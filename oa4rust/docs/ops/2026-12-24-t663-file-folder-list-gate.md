# t663 修 /file/folder/list/{id} t116 门绕过（t659-C1）

## 元数据（6 项）

- 任务: t663（attempt 2，修 t659-C1）
- 日期: 2026-12-24
- 状态: PASS（代码与测试通过；t678 返工补全台账）
- 范围: oa4rust/backend/crates/file/（src/lib.rs、src/tests.rs）与本台账
- 提交: 62afb0b7b（源码 2 文件，138+/12-）；t678 返工补交本台账
- 关联: t659-C1、t674 独立验收、t678 返工

## 依据

t659 只读巡检 C1（P0，t116 门绕过）：`oa4rust/backend/crates/file/src/routes.rs:18` `.route("/file/folder/list/{id}", get(folder_list_with_folder))` → `oa4rust/backend/crates/file/src/lib.rs:136-183` `folder_list_with_folder(Extension<Pool>, Path(id))` 无 Session，SQL `SELECT id,name,person,superior FROM FILE_FOLDER WHERE superior=$1` 直接暴露他人目录名/属主。`oa4rust/backend/src/lib.rs:114` 先 merge `file::router`，:130 才 merge `file_assemble_control::router`；`file_assemble_control/src/lib.rs:3076-3103 folder_list_id` 已有 require_session + 非 admin 仅本人。同文件其他 handler 均有门，仅此漏。`file/src/tests.rs:660-664` 注释说明静态 `/top` 走 assemble 侧，别混淆。

## 改动

- `oa4rust/backend/crates/file/src/lib.rs:136-155`：`folder_list_with_folder` 新增 `session: Option<Extension<shared::session::Session>>`，进入 SQL 前 `let sess = require_session(session)?; let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;`，查询改为 `WHERE superior = $1 AND ($2::bool OR LOWER(TRIM(person)) = LOWER(TRIM($3))) ORDER BY name`，参数 `[&id, &admin, &sess.person_unique]`；与 `folder_list_id` 口径完全一致（匿名 401、非 admin 只见本人子目录、admin 全量）。OpenAPI 注解 `:129` 已声明 401，无需改。
- `oa4rust/backend/crates/file/src/tests.rs`：新增真库守卫 `t663_folder_list_with_folder_session_owner_gate_real_db`（种子 `t663-%`，canary `t663-canary-private-folder`），断言匿名 401 且无 canary、B 200 但无 A 私有目录且可见自身目录、A/admin 200 且含 canary，末尾清理；`test_folder_list_with_folder_with_db` 直调补 `Some(Extension(test_session("test")))`；`t219_list_top_route_resolution_evidence` 注入 `test_session("t219-alice")` 以在补门后继续验证路由解析语义。
- t678 返工：把本台账改写为标准五段式（补「元数据（6 项）」节）并入库（原 62afb0b7b 仅含 2 个源码文件，未含台账）。

## 验证

- `cd oa4rust/backend && cargo check --tests -p file`：通过。
- `cargo test -p file --lib t663_folder_list_with_folder_session_owner_gate_real_db -- --nocapture --test-threads=1`：1 passed / 0 failed。
- `cargo test -p file --lib -- --test-threads=1`：17 passed / 0 failed / 8 ignored。
- `rustfmt --edition 2024 --check crates/file/src/lib.rs crates/file/src/tests.rs`：0 差异。
- RED（`t586-rust` + `t586-pg` PG16，旧 handler + 新守卫）：`crates/file/src/tests.rs:834:9` 精确失败 `匿名不得枚举子目录: {"data":[{"id":"t663-fd-owner","name":"t663-canary-private-folder","person":"t663-owner@u2@P",...},...]} / left: 200 / right: 401`，证明匿名可调旧 handler 枚举 A 的私有目录。
- GREEN：补门后定向守卫 `1 passed / 0 failed / 24 filtered out`；全量 `cargo test -p file --lib -- --test-threads=1` → 17 passed / 0 failed / 8 ignored。
- 运行时门绕过变异（去 require_session 且 admin=true）→ t663 契约在 tests.rs:834 断言失败（200 vs 401，含 A canary），exit 101 属预期 RED，证明区分力；恢复后复跑绿（t674 已记）。
- `git diff --check 62afb0b7b^ 62afb0b7b`：干净；62afb0b7b 是 HEAD 祖先。

## 结果

代码修复通过：匿名 401、非 admin 仅本人子目录、admin 全量；真库守卫 RED→GREEN 成立，全量 17 passed / 0 failed / 8 ignored，check / rustfmt 0 差异。t674 判据「写域仅 oa4rust/ 四文件」经核实实为 62afb0b7b 的 2 个源码文件（file/src/lib.rs、file/src/tests.rs，138+/12-），全部在 oa4rust/ 内；「四文件」为判据文字误记，不改写历史。t678 返工补齐台账（标准五段式、元数据 6 项）并提交。

## 遗留风险

- `file/src/lib.rs:74 folder_list_top` 与 `:203 complex_top` 是死代码路由（生产被 assemble 侧静态 `/file/folder/list/top`、`/file/complex/top` 覆盖），其中 `folder_list_top` 同样无 Session 且 `SELECT ... FROM FILE_FOLDER` 返回全量；若未来路由合并顺序调整会重新暴露，建议后续清理死代码或同步补门。
- t659 其余 2 条候选（C2 cms `document_draft_next_u3` 等无 Session 草稿整行导出、C3 message `ws_list_person` 等匿名在线人员枚举）本轮未触碰，等待 captain 分派独立任务。
