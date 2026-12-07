# R643b message_assemble_communicate 两 consumed 端点身份盲写甄别

## 一、结论

判级 **P2**（写端点跨人篡改已读态）。本轮为验证型甄别：零源码改、零测试入库，仅新增本审计文档。
真实执行 oneshot 契约坐实：任意登录人可按 idList 将他人消息 / 即时消息的 `consumed` 标志翻转为 true，而兄弟端点 `consume_id_type_type` 的 `require_owner` 归属门被这两个 mock 端点绕开。

## 二、锚点（逐行核实）

- `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs:461` `pub async fn consume_type_type_mockputtopost`：
  - `:467` `require_session(session)?;` —— 仅校验会话存在，**丢弃返回的 Session**（无身份可用）。
  - `:481-494` `UPDATE x_message SET consumed = true WHERE id = ANY($1)` —— 无 sender / creator / recipient 任何归属谓词，绑定仅 idList。
  - `:496-501` 回传 `value = found`（UPDATE 影响行数）。
- `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs:2085` `pub async fn instant_currentperson_consumed_mockputtopost`：
  - `:2090` 同样 `require_session(session)?;` 丢弃身份。
  - `:2103-2115` `UPDATE x_message_instant SET consumed = true WHERE id = ANY($1)` —— 无归属谓词。
  - `:2120-2122` 回传恒 `value = true`。
- 兄弟范本（被绕开的正确门）：`lib.rs:505` `consume_id_type_type`，`:513` `let Some(sess) = session.as_deref() else Unauthorized`，`:518-530` 先 `SELECT coalesce(nullif(trim(sender),''),'') AS owner FROM x_message_consume WHERE id=$1` 再 `shared::middleware::require_owner(&pool, sess, &owner).await?`。
- `shared/src/middleware/rbac.rs:582` `require_owner`：admin 放行；否则 `session.person_unique.trim().to_lowercase() == owner_id.trim().to_lowercase()` 才放行，其余 `Forbidden`（fail-closed）。
- 路由实注册可达：`crates/message_assemble_communicate/src/routes.rs:59` PUT `/api/message/assemble/communicate/consume/type/{type}` → `consume_type_type_mockputtopost`；`:60` POST `/consume/type/{type}/mockputtopost` → 同 handler；`:117` POST `/instant/currentperson/consumed/mockputtopost` → `instant_currentperson_consumed_mockputtopost`。
- 数据列：`migrations/101_add_missing_handler_columns.sql:44` 为 `x_message` 加 `consumed BOOLEAN DEFAULT false`；`migrations/063_message_communicate_u2_tables.sql:62` 为 `x_message_instant` 加 `consumed BOOLEAN DEFAULT false`。

## 三、真测试方法与结果

独占 PostgreSQL 16 容器（回环占位连接串 `postgres://<TEST_USER>:<TEST_PASS>@<TEST_HOST>:<TEST_PORT>/<TEST_DB>`，测试库 `r643b_consumed_contract`），`shared::migrate::run_migrations` 建表；`shared::testing::test_session(person)` 构造 alice/bob 会话；经 axum router `layer(Extension(...)).oneshot(...)` 直调真实 handler；直接查库读 `consumed` 布尔值验证落库。

运行结果：`running 2 tests` → `test result: ok. 2 passed; 0 failed; 0 ignored` EXIT=0。
五臂全部坐实（测试输出锚点 `R643B ALL ARMS OK`）：

1. **跨人写 x_message**：alice PUT `/consume/type/read` body `{"idList":["r643b-bob-msg"]}` → 200，且 bob 消息 `consumed` 由 false 翻转为 **true**（真落库）。
2. **跨人写 x_message_instant**：alice POST `/instant/currentperson/consumed/mockputtopost` body `{"idList":["r643b-bob-instant"]}` → 200，且 bob instant `consumed` 由 false 翻转为 **true**（真落库）。
3. **兄弟门 403 反证**：alice POST `/consume/{bob-consume-id}/type/read` → **403**（`require_owner` 拒绝），证明同 crate 已有正确归属门，仅两个 mock 端点绕开。
4. **本人正常**：alice 对自己的消息 / instant 标已读 → 200 且 `consumed=true` 落库；匿名无 session 对两 mock 端点 → **401**，且不写库（新增 anon 消息 consumed 保持 false）。
5. **源码守卫**：契约对 `src/lib.rs` 真实文本断言两处 `require_session(session)?;` 丢弃身份、两条裸 `UPDATE ... SET consumed = true WHERE id = ANY($1)` 无归属谓词、兄弟门 `require_owner` 仍在——通过。

## 四、三分判级（P2，据实）

- **不判 P3**：这是写端点，跨人可篡改他人消息的已读回执 / 即时消息已读态，可掩盖他人未读消息；影响不是纯展示层值域错配。
- **不判 P1**：改动仅为 `consumed` 布尔态，不读正文、不软删、不改权限字段、不跨租户写数据；与已判 P1 的软删 / 权限字段 / 正文覆盖类漏洞危害不同。
- **P2 成立**：认证后越权写（需有效会话 + 知道目标消息 id + 非匿名），危害处于中间档；`require_session` 保证匿名 401 已验证，故非无认证漏洞。

## 五、行为现状与可复现步骤

现状：任意登录会话提交他人消息 id 即可把该消息标记为已读；兄弟 `consume_id_type_type` 有归属门但与其不同表、不同路由，无法保护这两个 mock 端点。
复现（在受控测试环境）：① 建 alice / bob 两会话；② bob 名下建一条 `x_message` 与一条 `x_message_instant`，`consumed=false`；③ alice 用 body `{"idList":[<bob 消息 id>]}` 调上述 PUT 与 POST；④ 查库可见两条记录的 `consumed=true`。
预期修复方向（本轮不改源码，移交后续轮次）：两 handler 保留 `let sess = require_session(session)?;`，在首个 DB 写前按 `creator` / `creator_person` / `sender` 归属列校验每条 id 的 owner（或复用 `require_owner`），非本人 403；SQL 加归属谓词，匿名仍 401。

## 六、诚实披露

- **前端消费链未证实**：全 `oa4rust/frontend` grep `consume/type` / `instant/currentperson/consumed` 零命中，未找到这两个 mock 端点的前端 UI 调用；本甄别只坐实 handler 层缺陷与路由注册可达，不宣称前端已实际触发。生产全局认证中间件对匿名请求的截拦未在本轮经完整中间件链端到端验证（oneshot 直调 router 不经该层），匿名 401 结论限于 handler 层。
- 测试库为临时 scratch 库，跑完即删；测试连接串为占位形状，无真实地址 / 口令 / 个人路径入库。

## 七、SHA 分列（口径）

- `runnerSha`（甄别契约全文 sha256，验证型跑完删除）：`19e9dd61f9e010f5ad3c8299a7e12c7687caf2c8f2cf60a4c7c747f57cc30055`。
- 审计对象 `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs` 全文 sha256（只读未改）：`cde6abe94663d49146be2d814ef74a57a9cef764feb8d847bf9f6663b624ad30`。
- `docSha`（本审计文档全文 sha256）：见本任务完成上报记录（文档自引用会改变哈希，故不在文内嵌写；口径为含上述 runnerSha/审计对象 SHA 的本文档最终全文 sha256）。
