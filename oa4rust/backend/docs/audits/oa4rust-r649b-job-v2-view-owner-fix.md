# R649b job_v2_view 归属门真修复审计

## 结论
真修复完成。给 processplatform_service_processing 的 job_v2_view 端点补上会话门 + 路径 person 归属门，且置于首个 SQL 前：跨人读 403 且不泄露任务标题/活动令牌，本人与 admin 200 可读，空白 person 非 admin 被拒（fail-closed），匿名 401。判级沿用 R648c 甄别(t362)与终审(t364)已定 P2，非新判级。零真值，占位域名与占位测试身份。

## 立项与范围
- 基线 HEAD: 51408bf15579ad2b52a8eeb0cb0bd8dc00fc4945（当前 HEAD 祖先，merge-base rc=0）。
- 写域（精确三文件）：M oa4rust/backend/crates/processplatform_service_processing/src/u2.rs；A oa4rust/backend/crates/processplatform_service_processing/tests/r649b_job_v2_view_owner_fix_contract.rs；A 本文档。
- 范围外（零改）：routes.rs:157 路由、前端 ProcessTaskCenterApp.vue、兄弟端点、Cargo、migrations、docs/ops/current-state.md。
- 判级依据：R648c(t362)甄别 P2 + 六维终审(t364)维持 P2；本轮真修复不重新判级。

## 机制锚点（基线）
- oa4rust/backend/crates/processplatform_service_processing/src/u2.rs:988 job_v2_view(pool: Extension<Pool>, Path((job, person))) -> H 原无 session 参数。
- :992-993 SQL SELECT id,title,activity,activity_token,person,task_status FROM x_task WHERE work=$1 AND (person=$2 OR $2='')，$2 取自路径任意 person，空串分支可拉该 work 全部任务。
- :998-999 回传 taskList 含 activity_token；任意登录用户换路径 person 即可读他人任务视图。
- 路由 routes.rs:157 真注册、主路由 backend/src/lib.rs:166 合并、:229 全局 auth_middleware；tests_generated.rs:693 有 SKIPPED 注释，但 R648c oneshot 真调路由证可达（非死代码），本轮按可达端点处理。
- 兄弟正确范本：同 crate lib.rs:415-419 u4_session(Option<Session>)→Unauthorized；:421-437 u4_require_actor（负责人非空→本人或 admin require_owner，空→仅 admin fail-closed）；:444-468 u4_require_work_owner；:477-489 u4_task_read_row 谓词按 person/creator OR + admin，空归属不命中 fail-closed。shared/middleware/rbac.rs:582-590 require_owner（admin 或会话身份 trim/lowercase 相等，否则 Forbidden）。

## 修复实现
u2.rs job_v2_view（最终 diff 仅 +7/-1 行，rustfmt 后）：
- 签名新增 session: Option<Extension<shared::session::Session>>。
- 首行 let sess = crate::u4_session(session)?;（无会话 401 先于读库）。
- 次行 crate::u4_require_actor(&pool.0, &sess, &person).await?;（person 非空→本人或 admin 可读；空白 person→trim 空→仅 admin fail-closed）。
- 两道门均先于 client.query(SQL)，原 SQL 与返回结构保持不变。

## 决定性实测（独占临时 PG，连接串经环境变量注入，用后即清）
契约 cargo test -p processplatform_service_processing --test r649b_job_v2_view_owner_fix_contract -- --nocapture --test-threads=1：
- RED（基线）：EXIT=101；跨人读 200 且回显他人私有标题与 activity_token（缺陷坐实）。
- GREEN（修复后）：EXIT=0；1 passed / 0 failed。
  R649B_ARM1_CROSS_PERSON status=403 leaked_title=false leaked_token=false
  R649B_ARM2_OWNER status=200 has_own=true
  R649B_ARM3_ADMIN status=200 has_bob=true
  R649B_ARM4_BLANK_PERSON status=403 leaked=false
  R649B_ARM5_ANON_HANDLER status=401
  R649B_SOURCE_GUARD has_session=true u4_session=true gate_before_sql=true
  R649B_SIX_ARMS_ALL_OK
- V1 定点：RED EXIT101 → GREEN EXIT0（六臂全过）。
- V2 包级 cargo test -p processplatform_service_processing -- --test-threads=1：EXIT=0（lib 101 passed/0 failed/20 ignored；nullable_create_time 1；r649b 契约 1；taskcompleted_sync 1；doc-tests 0）。
- V3：cargo clippy -p processplatform_service_processing --all-targets -- -D warnings EXIT=0；rustfmt --edition 2021 --config skip_children=true 精确格式化两写域文件后 --check EXIT=0（写域外全仓 `cargo fmt --all --check` 既有 diff 非本任务范围）。

## 三分裁决
- 可达真缺陷：0（本任务为修复，原 P2 身份盲读已被前置会话门 + 归属门消除）。
- 不可达 L1：0。
- 正常：匿名 401、跨人 403 不泄露、本人 200、admin 200、空白 person 非 admin 403、源码守卫一致。

## Fail Loud
- V2 首轮 EXIT101（7 失败均为 E42P01 relation auth_role does not exist）——根因 DATABASE_URL 主库未跑迁移（契约测试自建 scratch 已 migrate），非修复缺陷；给主库补跑 run_migrations 后重跑 EXIT=0。
- 匿名臂在 handler 层断言 401；生产 auth_middleware 401 未单独验，未跑 GUI，前端可达据 R648c 源码与编译产物非 UI 实测。
- ops_edit_file 保留 mtime 曾致 cargo 链接旧 rlib 假失败，已用 touch 两写域文件强制重编译后复验。
- 监控连接串仅环境变量注入；文档只写占位 <TEST_HOST>:<PORT> 与 <TEST_PERSON_A>/<TEST_PERSON_B>，无密钥/真域名/IP/个人路径。

## SHA 清单（runnerSha 与文件字节 sha 分列，口径不同）
- runnerSha（sha256(JSON.stringify(meta))，meta 含 task/round/handler/head/u2_sha/contract_sha/green_log_sha/v2_log_sha/verdict/leak）=91025839a4673927e5cec05a401d36cd752d175d1f6df1c3fa9574117f7c9d5e
- u2.rs（文件字节，提交版）=7d5b1ab2e02dc95dc46a783e61b31ec21d05db2222f2b7352e37c68fe582c7d8
- 契约测试（文件字节，提交版）=c6523d7e3ca927e5cb4b48c35bb7631d1aa28c61de9bac6dd3a472fe0efa72b8
- red.log=245499f1bd2f0b1915d16275fe43b85056f0324fa78dd439bd9d21135a034357
- green.log=e15de634e23bdb8e2aacffbc904753154eada2723a452f210b4a1dcd2f3d9c37
- v2-package.log=dca8dfd7a083d625af6509e904715adf3bcd64cc845b1fcff550fbe6ab75f705
- v3-clippy.log=104fe7e48c45106db3ef1daf2937ccc4c43ded7e2276cc1a89a6a30d0f7784d8

## 修复方向（已落地）
会话门 + 路径 person 归属门已实现且 RED→GREEN→V2→V3 全绿；无需后续动作。兄弟端点与 SKIPPED 注释不在本次写域。
