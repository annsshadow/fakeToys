# R651b 甄别：AI 对话列表双 handler 同表身份盲读

- 编号：R651b / t372
- 类型：验证型甄别（零源码改，只新增本审计文档）
- 结论：**缺陷成立，判 P2**（双 handler 同表盲读面，统一甄别不拆分）
- 基线 HEAD：`7ae8ff88b15d23a11df3c6e4abca6b5d0a661e41`

## 一、缺陷事实

两个 handler 读取同一张 `x_ai_conversation` 表，均**不接收 Session、不按归属列 `user_id` 过滤**，把全表（按创建时间倒序 LIMIT 20）任意用户的对话元数据 `id/title/userId/createTime` 回传给任何调用者。

### handler ① `ai::conversation_list`

- 文件：`oa4rust/backend/crates/ai/src/app.rs:109-145`（审计对象 sha256 `dc70efdd4d6bc32a8b3aaac9e85661c409875789ca53b1046d78a3e31637b814`）
- 签名：`pub async fn conversation_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError>` —— 无 Session 参数
- SQL（:115）：`SELECT id, title, user_id, create_time::text AS create_time FROM x_ai_conversation ORDER BY create_time DESC LIMIT 20` 绑定 `&[]`，无 WHERE、无归属谓词
- 回传（:127）：`("userId", Value::String(row.get("user_id")))`，含他人 `title`/`userId`
- 路由：`crates/ai/src/routes.rs:31` `/api/ai/conversation/list`，:51 `.layer(Extension(pool))`
- 全局挂载：`backend/src/lib.rs:133` `.merge(ai::router(pool.clone()))`

### handler ② `ai_core_entity::conversation_list`

- 文件：`oa4rust/backend/crates/ai_core_entity/src/lib.rs:117-151`（审计对象 sha256 `adc933d4dcdee7e2a0f5836e5c228e900c38f473478fdfc22a7e4722a4cf849a`）
- 签名：`pub async fn conversation_list(db: Extension<DatabaseConnection>)` —— 无 Session 参数
- 查询（:120-125）：`entities::ai_conversation::Entity::find().order_by_desc(Column::CreateTime).limit(20).all(&db.0)` —— 无 `.filter()`、无归属过滤
- 回传（:133）：`("userId", m.user_id)`，含他人 `title`/`userId`
- 路由：`crates/ai_core_entity/src/lib.rs:162-166` `/api/ai/core/entity/conversation/list`，:166 `.layer(Extension(db))`
- 全局挂载：`backend/src/lib.rs:188` `.merge(ai_core_entity::router(sea_orm_pool.clone()))`

### 归属列确凿

`migrations/026_create_ai_app_conversation.sql:14-20` 定义 `x_ai_conversation(id, title, user_id NOT NULL, create_time)`，`user_id` 即对话归属键，两 handler 均未使用。

### 全局中间件不按资源归属过滤

`crates/shared/src/middleware/token.rs:174-180` 校验会话有效后仅 `request.extensions_mut().insert(session)` 再 `next.run()`，失败返回 401；**只验登录，不按资源归属过滤**。因此登录用户可请求上述路由读到他人数据。

## 二、真测试（oneshot，独占 PG）

- 独占实例：本地回环独占 PostgreSQL 容器（临时端口 <TEST_PORT>，避开他组端口段），连接串用占位符 `<TEST_DB_URL>`（本地回环 + 占位口令，非真值，trust 忽略口令）
- 夹具：`oa4rust/backend/tests/r651b_ai_conversation_list_idor_contract.rs`（临时，run 后删除，不入库），runner sha256 `ee270954704f3c101172077fb2e1e0345c90afd268dca50b508910937472584f`
- 命令：`DATABASE_URL=<TEST_URL> cargo test --test r651b_ai_conversation_list_idor_contract -- --nocapture --test-threads=1`，工作目录 `oa4rust/backend`
- 结果：**EXIT=0，1 passed / 0 failed / 0 ignored，耗时 5.48s**

六臂断言全绿（坐实缺陷存在）：

1. `ai::router` 注入 alice 会话请求 `/api/ai/conversation/list` → 200，回显 bob 私有标题 `BOB_PRIVATE_TITLE_1` 与 `userId=r651b-bob`（跨人盲读坐实）
2. `ai_core_entity::router` 注入 alice 会话请求 `/api/ai/core/entity/conversation/list` → 200，回显 bob 私有标题 `BOB_PRIVATE_TITLE_2` 与 `userId=r651b-bob`
3. 本人对话 `ALICE_TITLE` 也在两 handler 结果内（证明是全表返回而非按人过滤）
4. 匿名裸路由 oneshot（无 auth_middleware）→ handler 层仍 200 且读到 bob 的 userId；据实说明：生产部署经全局 auth_middleware 才返回 401，handler 自身无 session 门
5. 源码守卫：两 handler 均无 `Session` 参数、ai SQL 无 WHERE 且绑定 `&[]`、ace 查询无 `.filter()`、中间件只 insert session
6. 归属键事实：`user_id NOT NULL` 由 DDL 证明，回传字段 `userId` 来自该列

## 三、可达性独立裁决（前端零消费）

- 精确 grep `/api/ai/conversation/list` 于 `oa4rust/frontend`：**0 命中**（前端零直接消费）
- 精确 grep `/api/ai/core/entity/conversation/list` 于 `oa4rust/frontend`：仅命中 `packages/apis/src/index.ts:1295` 与 `:1437` 两个 SDK 包装（`getlist_2` / `conversationList`）；对调用方 grep 未定位到 desktop views 的真实业务调用，命中的全是测试文件
- 裁决：**两条后端路由均真注册并全局挂载（lib.rs:133 / :188），处理函数可被任意登录者直接请求，oneshot 实证可达；前端虽未定位到业务调用链，但存在 SDK 包装且非死代码**（对照 R648c job_v2_view 先例：SKIPPED 注释不能否定路由真注册的可达性）。故不以「前端零消费」为由判 L1。

## 四、判级三分

- **P2（采纳）**：需登录（降 P0）、纯读对话元数据 `title/userId/createTime` 非正文凭据（不判 P1）、但真实跨人泄露他人 `userId`（用户标识）与对话标题，且 `LIMIT 20` 可由任意登录者反复请求遍历他人数据（不降 P3/L1）
- 拒绝 P3：泄露的是可枚举的用户标识 `userId`，非无害展示
- 拒绝 L1：路由真挂载、oneshot 可达、存在前端 SDK 包装，非死代码
- 双 handler 处理：**统一为一个「双 handler 同表盲读」面**，根因相同（同表同缺归属门）、归属列相同、修复方向相同（两处均需引入 Session + `user_id` 归属谓词），拆分无增益

## 五、修复建议（不在本次改动范围）

1. `ai::conversation_list`：引入 `Option<Extension<Session>>`，无会话 401；SQL 增加 `WHERE user_id = $2 OR $2 = <admin>` 归属谓词，绑定 `sess.person_unique`（空归属仅管理员，fail-closed）
2. `ai_core_entity::conversation_list`：对应 SeaORM `.filter()` 加 `user_id` 归属条件 + Session 会话门
3. 两处对齐同 crates 既有 `require_owner` / admin 放行语义

## 六、口径与证据

- docSha 口径：本文档最终提交版全文 UTF-8 字节的 SHA-256，以提交后 `ops_stat` revision 为准（文档自引用无法在写入前完全自洽）
- runnerSha：`ee270954704f3c101172077fb2e1e0345c90afd268dca50b508910937472584f`（临时契约文件，据 meta 分列；run 后删除不入库，不可从仓库复算）
- 审计对象源码 sha（只读）：app.rs `dc70efdd4d6bc32a8b3aaac9e85661c409875789ca53b1046d78a3e31637b814`，ace lib.rs `adc933d4dcdee7e2a0f5836e5c228e900c38f473478fdfc22a7e4722a4cf849a`
- Fail Loud：未运行 GUI/vitest（本候选为后端 handler 盲读，前端未定位到真实业务调用链，已据实披露）；真测试为 handler 层 oneshot，匿名 401 由生产 auth_middleware 保证而非 handler 自身
- 脱敏：全文 0 真值，连接串用 `<TEST_PASS>`/`<TEST_URL>` 占位，本地测试库名/测试人名均为占位标识，LEAK=0
