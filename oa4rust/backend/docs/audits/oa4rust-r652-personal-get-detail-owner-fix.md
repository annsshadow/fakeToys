# R652 get_detail 跨人 PII 身份盲读真修复

## 结论

- 判级：P2（沿用 R651a/t371 甄别结论，非本次新判级）。
- 缺陷：登录用户把 `/api/personal/detail/{id}` 的路径 id 换成他人 unique_id，可读到他人 `mobile`/`email` 等 PII。
- 修复：验会话后不再丢弃身份；会话 `person_unique` 与路径 id 不一致且非 admin 时返回 403（fail-closed）；SQL 口径零改。
- 行为变化：跨人读他人详情由 200（泄露 PII）变为 403；本人与 admin 不受影响。

## 证据基线

- 基线 HEAD：`94a33757de60111d84a87a0d2c063e45109073db`。
- 缺陷锚点：`crates/personal_extend/src/personal.rs` 的 `get_detail`：原先 `let _session = session_manager.validate_session(&token).await.ok_or(AppError::Unauthorized)?;` 验签后丢弃身份；随后 `SELECT id,unique_id,name,mobile,email,icon FROM auth_person WHERE unique_id=$1 AND locked=false AND deleted_at IS NULL` 仅绑路径 id，无会话身份谓词。
- 身份基建：`extract_token_from_headers` 从 Bearer 头取 token；`session_manager.validate_session` 内存校验；`shared::middleware::rbac::is_admin`（DB 查询失败 fail-closed）；`AppError::Forbidden` 映射 403。
- 路由：`crates/personal_extend/src/routes.rs` 挂载 `GET /api/personal/detail/{id}`，尾部 `layer(Extension(pool)+Extension(sm))` 注入池与会话管理器。

## 修复

仅改 `get_detail`：把 `_session` 改为 `session`，在首个 DB 读之前加身份门——若 `session.person_unique != id` 且 `!is_admin(&pool, &session.person_unique).await`，返回 `AppError::Forbidden`。SQL、绑定、返回封装及其他 handler 零改。

## 真测试

- 独占 PG：本地回环 `<TEST_HOST>:<PORT>`，占位账号 `<USER>`/`<PASS>`（trust 忽略口令，非真值）。
- 夹具：`fresh_scratch` 中 DROP/CREATE scratch 库并跑 shared 迁移；seed 三个测试身份 `<TEST_PERSON_A>`/`<TEST_PERSON_B>`/`<TEST_ADMIN>` 与 admin 角色，PII 用 `<TEST_MOBILE_CANARY>`/`<TEST_EMAIL_CANARY>` 占位，非真值。
- 因 `personal_extend` 无 `tower` 依赖，改为直调 pub handler（`Extension(pool)`/`Extension(sm)`/`HeaderMap(Bearer)`/`Path(id)`），与 router 尾部 layer 注入等价。
- 六臂：① alice 读 bob 期望 403 且无 PII；② alice 读自己 200 且 canary 正确；③ admin 读他人 200；④ 匿名 401；⑤ 不存在 id 404；⑥ 源码守卫（断言无 `let _session`、含身份门三要素）。
- RED（真父源码）：跨人臂 200 且回显 `R652_BOB_MOBILE_CANARY`/`R652_BOB_EMAIL_CANARY`，断言 403 失败；源码守卫失败；1 passed / 2 failed，EXIT=101。
- GREEN（修复后）：3 passed / 0 failed，EXIT=0。

## 三 verify 与 Fail Loud

- V1 定点契约：GREEN 3 passed / 0 failed，EXIT=0。
- V2 包级 `cargo test -p personal_extend -- --test-threads=1`：20 passed / 2 failed / 1 ignored，EXIT=101。两失败为写域外 scratch 缺表基线：`src/tests.rs:383 face_writes_require_owner`（relation `auth_role` does not exist）与 `src/tests.rs:229 r328_save_signature_writes_both_tables`（relation `x_person_signature` does not exist），均 E42P01，非本次引入。
- V3 fmt：写域两文件 `rustfmt --check` 均 EXIT=0；`cargo fmt -p personal_extend -- --check` 整体 EXIT=1，剩余 diff 来自写域外既存 `src/tests.rs`（`DELETE FROM x_custom` 未格式化），非本次引入。
- V3 clippy：`cargo clippy -p personal_extend --all-targets -- -D warnings` EXIT=101，唯一错误在依赖 crate `crates/auth/src/lib.rs:529` 的 `redundant_closure`（`.map(|name| Value::String(name))`），写域外 pre-existing，非本次引入。
- 以上写域外失败均据实披露，不计为本次通过，也未掩盖。

## 校验口径

- `libSha` = 编辑后 `personal.rs` 的 ops_stat revision。
- `runnerSha` = rustfmt 后契约的 ops_stat revision（临时夹具未入库，据 meta 分列，不可从仓库复算属预期）。
- `docSha` = 本文档提交版 ops_stat revision（自引用无法写入自身，以提交版 revision 为准）。
- 脱敏：0 真值；连接串/身份/canary 全部占位；测试后 PG 容器与临时夹具已清理。
