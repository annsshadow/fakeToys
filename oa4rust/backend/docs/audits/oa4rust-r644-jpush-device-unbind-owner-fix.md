# R644 jpush device_unbind 跨人解绑真修复

## 一、结论

判级沿用 R643a（t341）甄别结论 **P1**，本轮为真 bug 修复，非新判级、不夸大不降级。
目标端点 DELETE /api/jpush_assemble_control/device/unbind/{deviceName}/{deviceType} 原为身份盲解绑：任意登录者凭设备名+类型即可软删他人 JPush 绑定。修复完全对齐同文件三参数兄弟端点的现行正确门。

## 二、缺陷锚点（修复前，逐行核实）

- oa4rust/backend/crates/jpush_assemble_control/src/lib.rs:705 device_unbind_deviceName_deviceType。
- :711 require_session(session)? 仅校验会话存在、丢弃返回的 Session，无身份可用。
- :713-719 UPDATE x_jpush SET deleted_at = NOW() WHERE title = $1 AND content = $2 AND deleted_at IS NULL —— 无 creator 归属谓词，绑定身份不参与条件。
- 兄弟范本（正确门）同文件 :652 device_unbind_new_deviceName_deviceType_pushType：:659-661 取 sess，:663-670 先 SELECT creator，:671-678 owner 空返 error，:679 require_owner，:680-686 UPDATE 带 deleted_at IS NULL。
- 路由 routes.rs:102-105 .route(/api/jpush_assemble_control/device/unbind/{deviceName}/{deviceType}, delete(...)) 实注册可达；前端 JPushApp.vue:198-202 调用链已由 R643a 甄别坐实。
- 数据列：migrations/032_create_assemble_control_tables.sql:1853-1866 x_jpush 含 creator；migrations/037_add_deleted_at.sql:169 补 deleted_at。
- 门函数 shared/src/middleware/rbac.rs:582 require_owner(pool, session, owner_id)：is_admin 放行；否则 session.person_unique 与 owner_id 做 trim+lowercase 归一化比对，相等放行、其余 Forbidden（fail-closed）。

## 三、修复内容（lib.rs:705-754）

1. 删除 require_session(session)?；改为 let Some(Extension(sess)) = session else { return Err(AppError::Unauthorized) }，与兄弟端点写法完全一致，匿名 401。
2. acquire 之后、首个 DB 写之前先 SELECT creator FROM x_jpush WHERE title = $1 AND content = $2 AND deleted_at IS NULL（目标端点只有 device_name/device_type 两参数、无 push_type/target，故 WHERE 只用 title/content——据实与兄弟三元组不同，非笔误）。
3. owner 为空（记录不存在或已解绑）→ 返回 ActionResult::error(device not found or already unbound)。
4. 调用 shared::middleware::require_owner(&pool, &sess, &owner).await?：仅属主本人或 admin 放行，其余 Forbidden。
5. UPDATE 保留原 title/content + deleted_at IS NULL 谓词不变，防 TOCTOU（属主在读到写之间被改）。
6. 路由与前端零改。

## 四、RED → GREEN 决定性证据

独占 PostgreSQL 16 容器（回环连接串 postgres://<TEST_USER>:<TEST_PASS>@<TEST_HOST>:<TEST_PORT>/<TEST_DB>，占位口令与占位主机，无真值入库），scratch 库 r644_unbind_test + shared::migrate::run_migrations；seed alice/bob/admin 三人 + admin 角色 + 四条 x_jpush 绑定；shared::testing::test_session(person) 构造会话；经 jpush_assemble_control_router 的 layer(Extension(...)).oneshot(DELETE ...) 直调真实 handler；直接查库读 deleted_at 验证落库。

- RED（修前真父）：alice 凭 bob 设备名 r644-cross 解绑 → 断言期望 403、实际 200 OK，body data.unbound=true，DB 中 bob 绑定 deleted_at 被写非空。FAILED 0 passed / 1 failed，R644_RED_EXIT=101。跨人软删真落库坐实。
- GREEN（修后）：1 passed / 0 failed，EXIT=0，输出 R644 five arms OK: cross 403, self 200, anon 401, not-found error, admin 200, source guard passed。五臂如下：
  1. 跨人解绑：alice 删 bob 绑定 → 403，且 DB deleted_at 仍为 NULL（未软删）。
  2. 本人解绑：alice 删自己绑定 → 200，deleted_at 非空真落库。
  3. 匿名：无 session → 401，deleted_at 仍为 NULL（未写库）。
  4. 不存在设备：alice 删 r644-nonexist → 200 error 信封（type=error）。
  5. admin 跨人：admin 删 bob 的 r644-admin-dev → 200，deleted_at 非空真落库（require_owner 语义 admin 放行）。
  6. 源码守卫：目标函数体含 let Some(Extension(sess))、require_owner、SELECT creator 且早于 UPDATE、UPDATE 保留 deleted_at IS NULL。

## 五、三 verify（Fail Loud 据实披露）

- V1 定点：cargo test -p jpush_assemble_control --test r644_jpush_device_unbind_owner_fix_contract -- --test-threads=1 → 1 passed / 0 failed，EXIT=0（cargo fmt 后复跑仍 EXIT=0）。
- V2 包级：cargo test -p jpush_assemble_control -- --test-threads=1 → FAILED，20 passed / 3 failed / 1 ignored，EXIT=101。3 个失败全为写域外 scratch 库缺表基线，非本次引入：security_gate_tests_idor_b7.rs:38:42 b7_jpush_read_admin_anon_and_missing（relation auth_role does not exist）、b7_jpush_read_both_directions_and_broadcast_share（relation x_jpush does not exist）；src/tests.rs:323:10 test_jpush_get_writes_owner_admin_gate（relation auth_role does not exist）。均为 E42P01，fixture 未跑 migration 建表所致，与 lib.rs:705 device_unbind 修复无因果关系。此处如实披露，不静默跳过、不宣称全绿。
- V3：cargo fmt --check -p jpush_assemble_control → EXIT=0；cargo clippy -p jpush_assemble_control -- -D warnings → EXIT=0。

## 六、行为变化

- 跨人解绑他人绑定：修复前 200 success + unbound=true 且真软删 → 修复后 403 Forbidden 且 DB 不变。
- 匿名解绑：修复前后均为 401（修复前 require_session、修复后 let Some(Extension(sess)) else），行为一致。
- 本人解绑 / admin 跨人解绑：均 200 且真落库，行为与修复前本人路径一致。
- 不存在/已解绑设备：返回 error 信封（修复前由 UPDATE result=0 触发；修复后由 owner 空分支触发），语义一致。

## 七、SHA 分列（口径注明）

- libSha（审计对象 oa4rust/backend/crates/jpush_assemble_control/src/lib.rs 全文 sha256，修复后）：47c6d13c3b57cb30afbcddf451c6d2f693469769cb9d7f572c319a20ffa6c5b7。
- runnerSha（回归契约 oa4rust/backend/crates/jpush_assemble_control/tests/r644_jpush_device_unbind_owner_fix_contract.rs 全文 sha256，implementation 契约入库）：760d90abd1e10d95322a50168c84df9e64902c8d2b566eddf0f65614bd9c627b。
- docSha（本审计文档全文 sha256）：见本任务完成上报记录（文档自引用会改变哈希，故不在文内嵌写；口径为含上述 libSha/runnerSha 的本文档最终全文 sha256）。

## 八、收官与诚实披露

- 写域精确 3 文件：M lib.rs + A 回归契约 + A 本文档；路由、前端、兄弟端点零改。契约入库不删，临时 PG 容器与 scratch 库跑完即清。
- 测试连接串为回环 + 占位形状，无真实域名/IP/口令/个人路径入库。
- 匿名 401 结论限于 oneshot 直调 router（handler 层）；生产全局认证中间件的端到端匿名截拦本轮未单独验证。V2 包级存在 3 个写域外基线失败已如上披露。