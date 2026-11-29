# R649a list_correlations 身份盲读真修复审计（oa4rust 后端）

## 一、结论与判级
- 判级 P2：沿用 R648b / t361 甄别结论（登录用户换路径 personId 可拉他人关联，纯读无写、需登录）；本轮为 implementation 真修复，非新判级、不夸大不预支。
- 缺陷端点：GET /api/correlation/service/processing/list/{personId}，handler correlation_service_processing::list_correlations。
- 性质：身份盲读（IDOR）——路径 personId 由调用方任意指定，原 handler 无 Session 且 SQL 只按该路径参数过滤，任一登录者换 personId 即拉他人全部关联记录（含 targetId / creator / 类型 / 时间）。

## 二、缺陷锚点（修复前逐行核实）
- oa4rust/backend/crates/correlation_service_processing/src/lib.rs:112-170：list_correlations(pool: Extension<Pool>, Path(person_id): Path<String>)，无 session 参数。
- :119-120：SELECT id, person_id, target_id, "type", creator, create_time FROM x_correlation WHERE person_id = $1 ORDER BY create_time DESC —— 无会话、无归属谓词。
- :126-162：回传每条 targetId / creator / type / createTime；:165 ActionResult::legacy_success(Value::Array(data), count, 0)。
- 路由 lib.rs:407：.route("/api/correlation/service/processing/list/{personId}", get(list_correlations))；router(pool) 在 :477-479 注入 Extension(pool)。

## 三、修复方案（单次 ops_edit_file，兄弟端点零改）
- 签名加 session: Option<Extension<shared::session::Session>>（pool 后、Path 前）。
- 取库前 let Some(Extension(sess)) = session else { return Err(AppError::Unauthorized); } —— 无会话 401 先于任何 SQL。
- SQL 改为 SELECT ... FROM x_correlation WHERE person_id = $1 AND {CORRELATION_READ_OWNER_PREDICATE} ORDER BY create_time DESC，绑定 &[&person_id, &sess.person_unique]。
- 复用同文件既有 CORRELATION_READ_OWNER_PREDICATE（:181）：(NULLIF(BTRIM(person_id),'')=$2 OR NULLIF(BTRIM(creator),'')=$2 OR EXISTS(... admin ...))，$2 = 会话 person_unique；空归属仅 admin，fail-closed。
- 与兄弟 get_correlation（:184-203）同一口径：本人 OR creator OR admin；不新造谓词、不改兄弟端点。

## 四、RED → GREEN 实证
- RED（修前）：cargo test -p correlation_service_processing --test r649a_correlation_list_owner_fix_contract -- --nocapture --test-threads=1 → 0 passed / 1 failed，EXIT 101；panicked at 跨人泄露断言（alice 查 bob 拿到纯 bob 行 TARGET_BOB_SECRET）。
- GREEN（修后，touch src/lib.rs 强制重编）：同命令 → 1 passed / 0 failed，EXIT 0。

## 五、六臂契约（独占 PG oneshot，经 router 注入 Extension(test_session)）
1. 跨人：alice 查 bob → 纯 bob 行 TARGET_BOB_SECRET 不可见；但 creator=alice 的 bob 行 TARGET_BOB_CREATED_BY_ALICE 应可见（OR 谓词语义）。
2. 本人：alice 查自己 → TARGET_ALICE 正常可见。
3. 管理员：admin 查 bob → 两行全部可读。
4. 匿名：无 Extension 会话层 → 401，无数据。
5. 源码守卫：handler 含 session 参数 / Unauthorized / CORRELATION_READ_OWNER_PREDICATE / &sess.person_unique。
6. 兄弟谓词存在：NULLIF(BTRIM(creator),'')=$2。
- 六臂全 PASS（GREEN 1 passed / 0 failed，EXIT 0）。

## 六、三 verify（Fail Loud 据实）
- V1 定点：cargo test -p correlation_service_processing --test r649a_correlation_list_owner_fix_contract -- --test-threads=1 → 1 passed / 0 failed，EXIT 0。
- V2 包级：DATABASE_URL 指向 scratch 库 cargo test -p correlation_service_processing -- --test-threads=1 → 46 passed / 1 failed / 2 ignored，EXIT 101。
  - 唯一失败 test_list_links_route_exists（crates/correlation_service_processing/src/tests.rs:221-234）：该写域外基线测试断言匿名 GET /list/message 返回 503（SERVICE_UNAVAILABLE），因 V2 指向真实 scratch 库（连接可用）不再 503。属既有基线失败，与本次修复无关，非本次引入；未掩盖、未改该测试。
- V3：cargo fmt -p correlation_service_processing -- --check → EXIT 0；cargo clippy -p correlation_service_processing --all-targets -- -D warnings → EXIT 0。（初次 fmt EXIT 1 系本次契约格式，已对契约单文件 rustfmt 后复跑归零。）

## 七、SHA 口径
- sourceSha（lib.rs，可复算）= eb33fe0e10f24163c4e086b116b03d148f4692b85b065a01a89fd3eef5c15961
- runnerSha（契约文件，入库保留可复算）= ef8a7bd1d00b4e1f545b219593283834deb48e3eb8531dd3e5b0fdb9022d7d1b
- docSha：本文件自引用无法写入自身，口径为提交后由 ops_stat 取 SHA-256，以提交版本 revision 为准。

## 八、脱敏声明
- 0 真值：连接串仅以占位形式出现（postgres://user:pass@<TEST_HOST>:<TEST_PORT>/db 形状），测试口令与端口均非真值/不入库；无私钥、无 token、无真实域名/IP、无个人路径。
- 临时独占 PG 容器与 scratch 库用后即清；临时脚本无（契约入库保留）。
- Fail Loud：V2 写域外基线失败据实披露于第六节，未跳过、未掩盖。