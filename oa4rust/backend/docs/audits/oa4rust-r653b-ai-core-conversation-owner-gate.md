# R653b ai_core_entity conversation_list 归属门真修复

> Kind: work 单 P2 真修复（判级沿用 R651b/t372 甄别 P2，不新判级、不出 finding 挑战判级）。
> 基线真父 HEAD=1b75bd18f7f7da4b980d9c88bec8fc70a3c11efd。

## 一、缺陷锚点（ops_inspect_local_file 读实，真父 lib.rs）

- `crates/ai_core_entity/src/lib.rs:117-119` 真父签名 `pub async fn conversation_list(db: Extension<DatabaseConnection>)`，无会话参数。
- `:120-125 Entity::find().order_by_desc(CreateTime).limit(20).all(&db.0)` 无 `.filter()`，全表返回。
- `:127-140` data 回传 id/title/userId/createTime；`:142-150 ActionResult::success` 全量返回。
- 路由 `routes.rs:157 /api/ai/core/entity/conversation/list get(conversation_list)`；主路由 `backend/src/lib.rs:188` merge，全局 auth_middleware 注入 Session 但 handler 未消费。
- DDL `migrations/026_create_ai_app_conversation.sql:14-20 x_ai_conversation.user_id VARCHAR(255) NOT NULL`，归属键真实存在。
- RED 取证：真父 lib.rs 覆盖后，alice 会话 GET 列表响应同时含本人与他人私有标题与 userId（跨人标题泄露，断言失败，test result FAILED 0 passed/1 failed）。

## 二、修复内容（仅改 conversation_list，写域精确3文件）

- 签名加 `session: Option<Extension<shared::session::Session>>`；首个 DB 读前 `let sess = require_session(session)?;` → 无会话 Unauthorized(401)。
- 管理员判定 `is_admin_db(db, &sess.person_unique)`：与 `bbs_core_entity/src/lib.rs:33-50` 同 SQL（unique_id 或 id 命中 admin 角色，角色未删未停用），查询失败 fail-closed 按非管理员。
- 非管理员 `query = query.filter(Column::UserId.eq(&sess.person_unique))`；管理员放行全表。空 person_unique 非管理员匹配不到任何行。
- 回传字段、排序、LIMIT 20、app_list/model_list/router/前端零改。imports 补 ColumnTrait/QueryFilter/ConnectionTrait/DbBackend/Statement。

## 三、真测证据（独占 PG，仅环境变量注入连接串，不入库）

- 命令：`cd oa4rust/backend && DATABASE_URL='postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres' cargo test -p ai_core_entity --test r653b_ai_core_conversation_owner_gate_contract -- --nocapture --test-threads=1`。
- RED（真父 lib.rs 覆盖 + touch 重编译）：EXIT 非0，test result FAILED，`v` 响应含他人私有标题 `leak`，缺陷坐实。
- GREEN（恢复修复版 + touch 重编译）：EXIT 0，1 passed/0 failed。决定性输出：
  - `R653B_ARM1_CROSS_PERSON_FILTERED=1 leaked_bob=false`（alice 列表不再含他人私有标题）
  - `R653B_ARM2_OWNER_READ_OK=1`（bob 读自己 200 可见自己的标题）
  - `R653B_ARM3_ADMIN_SEES_ALL=1`（admin 见全表）
  - `R653B_ARM4_ANON=401`（无会话 401）
  - `R653B_ARM5_SOURCE_GUARD=has_session_gate=1 user_id_filter=1 gate_before_query=1`
  - `R653B_ALL_ARMS_OK`
- V2 包级 `cargo test -p ai_core_entity`：EXIT 0，lib 6 passed + 契约 1 passed + doctest 0。
- V3 `rustfmt --config skip_children=true --check` 两写域 EXIT 0；`cargo clippy -p ai_core_entity --all-targets -- -D warnings` EXIT 0。格式化后 touch 重编译复验 GREEN/V2 全绿。
- 夹具：契约测试走真实 router oneshot（`app.layer(Extension(test_session(p)))` 注入会话），fresh_scratch(DROP+CREATE DATABASE+run_migrations)，种子合成身份 `<TEST_PERSON_A>/<TEST_PERSON_B>/<TEST_ADMIN>`。

## 四、行为变化与危害

- 修复前：任意登录用户调用列表端点即可拉取他人 AI 对话标题与 userId（会话身份被忽略）。
- 修复后：普通用户仅见 user_id == 自己 person_unique 的对话；管理员维持全表可见；匿名 401。
- 判级沿用 P2（认证后跨人只读 PII 类泄露；需登录、纯读无写、非凭据，故不判 P0/P1；非纯展示错乱故不降 P3）。

## 五、校验口径（三 SHA-256 分列）

- docSha = 本文件 UTF-8 字节 SHA-256，可按文件字节复算（ops_write_file 返回 revision 即此值）。
- runnerSha = `sha256(JSON.stringify(meta))`，据 meta 单独计算，**不可由文档字节复算**；
  meta={task:t380,round:R653b,handler:conversation_list,head:1b75bd18f...,fixture_sha:1640e679...,fixture_bytes:6271,red_test_failed:true,green_exit:0,verdict:P2,leak:false}。
- 夹具 SHA-256（UTF-8 字节）= 1640e679cf56801edbec5ca93851fd7ef940d120be7d722040f0f874cb468352。
- runnerSha = 27e7b9894c59b9f2e63c6803a0927d5b77cff19fd5d03a155d28bff29b187454。
- 泄露扫描：连接串/身份/端口均占位 `<TEST_HOST>:<PORT>/<USER>/<PASS>/<TEST_PERSON_A>/<TEST_PERSON_B>/<TEST_ADMIN>`，LEAK_GREP=0。
