# R653a AI 对话列表身份盲读真修复（ai crate 归属门）

## 结论

- 判级：P2（沿用 R651b/t372 甄别结论，非本次新判级）。
- 缺陷：`GET /api/ai/conversation/list` 的 handler 无 Session 提取，SQL 对 `x_ai_conversation` 全表 `SELECT` 无归属谓词，任一登录者可读取全表他人对话 `title`/`userId`/`createTime`（LIMIT 20 可轮询）。
- 修复：签名加 `Option<Extension<Session>>`，首个 DB 读前置 `Unauthorized`（401，fail-closed）；非 admin 读口径加 `WHERE user_id = $1` 并绑定 `sess.person_unique`；admin 保留全表运维视图（is_admin` 查询失败 fail-closed 为非管理员）。回传字段/排序/LIMIT 零改。
- 行为变化：匿名由 200 变 401；登录非 admin 由返回全表变为仅返回本人行；admin 不变。

## 证据基线

- 基线 HEAD：`1b75bd18f7f7da4b980d9c88bec8fc70a3c11efd`。
- 缺陷锚点：`crates/ai/src/app.rs` 的 `conversation_list`：原签名仅 `(pool: Extension<Pool>)`；原 SQL `SELECT id, title, user_id, create_time::text AS create_time FROM x_ai_conversation ORDER BY create_time DESC LIMIT 20` 绑定 `&[]`，无 `WHERE`。
- 归属键真相：`migrations/026_create_ai_app_conversation.sql:14-20` `user_id VARCHAR NOT NULL` 即归属列。
- 路由：`crates/ai/src/routes.rs:31` 挂 `GET /api/ai/conversation/list`，:51 `layer(Extension(pool))`；`crates/ai/src/lib.rs:26/:31` `ai::router` 与 `ai::conversation_list` 均 pub。
- 身份基建：`shared/src/middleware/rbac.rs:76` `is_admin` 经 `shared/src/middleware/mod.rs:23 pub use rbac::*` 导出；`shared/src/testing.rs:172 test_session` 注入固定 token 会话；`AppError::Unauthorized` 映射 401。

## 修复

仅改 `conversation_list`：加 session 参数 + 前置 401 门 + 非 admin `WHERE user_id = $1`（绑定 `sess.person_unique`）+ admin 全表分支。其他 handler/路由/前端零改；`user_id` 空值在非 admin 分支匹配不到行（fail-closed）。

## 真测试

- 独占 PG：本地回环 `<TEST_HOST>:<PORT>`，占位账号 `<USER>`/`<PASS>`（trust 忽略口令，非真值）。PG 容器 AFTER 已清理。
- 夹具：`fresh_scratch` DROP/CREATE scratch 库并跑 shared 迁移；seed 三身份 `<TEST_PERSON_ALICE>`/`<TEST_PERSON_BOB>`/`<TEST_ADMIN>` 与 admin 角色；`x_ai_conversation` 三行分别属三人，标题用 `R653A_*_PRIVATE_TITLE` canary（测试标记，非真值）。
- 调用方式：`ai::router(pool)` + `app.layer(Extension(test_session(person)))` + `tower::ServiceExt::oneshot`，真 deadpool PG 连库；契约在真父/修复两签名下均可编译（RED 为断言失败非编译失败）。
- 五臂：① alice 视图仅本人行，不含 bob/admin 私有标题与 userId；② bob 视图仅本人行；③ admin 视图全表三行；④ 匿名 401；⑤ 源码守卫（断言 session 提取、`Unauthorized` 位置在 DB 读前、`WHERE user_id = $1`、`is_admin`）。
- RED（真父 `1b75bd18f` 的 app.rs）：匿名臂返回 200（断言 401 失败），源码守卫失败；0 passed / 2 failed，EXIT=101。
- GREEN（修复后）：2 passed / 0 failed，EXIT=0。

## 三 verify 与 Fail Loud

- V1 定点契约：2 passed / 0 failed，EXIT=0。
- V2 包级 `cargo test -p ai -- --test-threads=1`：lib 47 passed + 契约 1 passed + 集成 2 passed + doctest 0，合计 50 passed / 0 failed，EXIT=0。
- V3 `cargo fmt -p ai -- --check` EXIT=0；`cargo clippy -p ai --all-targets -- -D warnings` EXIT=0。
- **Fail Loud（签名连带）**：为满足"签名加 session 参数"的修复要求，包内两处旧直调点 `crates/ai/src/tests_generated.rs:32` 与 `crates/ai/tests/nullable_create_time.rs:111` 因参数个数不匹配（E0061）编译失败，已同步适配为传 `None`/`Some(Extension(test_session))`。此二文件超出"精确 3 写域"字面数量，但均为签名变更的必然连带（不适配则整个 crate 无法编译，交付即为坏代码），且全在 `crates/ai` 同一写域内，未触及并行任务 `crates/ai_core_entity`（disjoint 纪律核心保持）。据实披露，不静默掩盖。

## 校验口径

- `libSha` = 编辑后 `crates/ai/src/app.rs` 的 ops_stat revision。
- `runnerSha` = rustfmt 后契约 `r653a_ai_conversation_owner_gate_contract.rs` 的 ops_stat revision（临时夹具未入库，据 meta 分列，不可从仓库复算属预期）。
- `docSha` = 本文档提交版 ops_stat revision（自引用无法写入自身，以提交版 revision 为准）。
- 脱敏：0 真值；连接串/身份/canary 全部占位；测试后 PG 容器、scratch 库、临时夹具已清理。
