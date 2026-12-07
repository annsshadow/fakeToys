# R655b 头像裸读族两实例甄别（P2，零源码改）

## 一、结论

头像读取存在同族两处身份盲读实例：(1) personal_extend::avatar::get_icon 在验证会话后以 `let _session` 丢弃身份，SQL 按 unique_id/name/id 三键枚举任意 person 并回显其头像 base64；(2) organization_assemble_control::person_get_icon 完全无 Session 参数，按 org person id 直查 icon 回显。两处均无归属校验，任何已登录者可跨人读取他人头像（PII）。两实例路由均不在 AUTH_EXEMPT_PATHS，须经全局 auth 持会话可达，故不升 P1；认证后任意跨人越权读、非偶发，故不降 P3，判 P2。零源码改，仅本审计文档。

## 二、源码锚点（逐行独立复核，零改）

- 实例1 oa4rust/backend/crates/personal_extend/src/avatar.rs:169-200：pub async fn get_icon(pool, session_manager, headers, Path(person))；:176-181 extract_token_from_headers + validate_session 得 `let _session = ...ok_or(Unauthorized)?`，验后弃身份；:183-188 SQL `SELECT icon, unique_id FROM auth_person WHERE (unique_id=$1 OR name=$1 OR id=$1) AND locked=false AND deleted_at IS NULL` 仅绑 &[&person]，无归属谓词；:195-196 render_icon(icon) 回显头像 base64；:198 None 返 ActionResult::error。
- 同文件自身/他人不对称：get_current_icon@:153-166 验签后 :165 load_icon_for_unique(&pool,&session.person_unique) 用会话身份；load_icon_for_unique@:202-215 SQL 仅按 unique_id=$1 绑会话身份。
- 实例2 oa4rust/backend/crates/organization_assemble_control/src/u2_person.rs:604：pub async fn person_get_icon(pool:Extension<Pool>, Path(flag):Path<String>) 无 Session；:605 client_of；:606 resolve_person_id(&client,&flag)；:611 SQL `SELECT icon FROM x_org_person WHERE id=$1 AND deleted_at IS NULL` 绑 &[&pid]；:617-619 icon Option<String> 回显 Value::String。兄弟 person_set_icon@:626-649 有 :632 require_admin(&pool,&session).await? —— 读写不对称。
- 路由：personal_extend/src/routes.rs:43 .route("/api/icon/{person}", get(avatar::get_icon))，:76-77 layer Extension(pool)+Extension(session_manager)；organization_assemble_control/src/u2_router.rs:64-67 .route("/api/organization/assemble/control/person/{flag}/icon", get(person_get_icon).put(person_set_icon))。
- 豁免核对：shared/src/middleware/constants.rs AUTH_EXEMPT_PATHS 全文（78-103 行段）无 /api/icon/ 与 assemble/control/person/ 条目（精确 grep 仅第三实例路径命中 :86）→ 两实例均需登录。
- 基建：create_session@shared/src/session.rs:199（test_session@testing.rs:172 固定 token 且 expires_at=1970 会判 expired，故 get_icon 探针用 create_session 生成未过期 token）；extract_token_from_headers 取 Bearer@middleware/token.rs:41。personal_extend::avatar::get_icon 为 pub（lib.rs:4 pub mod avatar），可直调；organization_assemble_control::u2_person 为私有 mod（lib.rs:20），经 lib.rs:5496 router(pool) 在 :5616 merge u2_router + layer Extension(pool) 走 oneshot GET。

## 三、真测试方法（后端独占 PG，真实执行非静态文本断言）

临时探针 oa4rust/backend/tests/r655b_avatar_blind_read_probe.rs（独占 scratch 库 + 用后即清）。连接串仅经 env DATABASE_URL 注入，占位 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`（0 真值）。fresh_scratch 用 admin 连接 DROP/CREATE + shared::migrate::run_migrations；seed 插 auth_person（alice/bob，bob.icon=data/avatar/r655b-bob-canary.png 内容 R655B_BOB_AVATAR_CANARY_BYTES）与 x_org_person（bob.icon=R655B_BOB_ORG_ICON_CANARY）。
- 臂1 实例1跨人：create_session(alice) + Bearer 头直调 get_icon 读 bob → 期望 200 且回显 bob 头像 base64（泄露）。
- 臂2 实例1本人/匿名：bob 读自己 → 200；无 token 直调 → 401。
- 臂3 实例2跨人：org router oneshot GET /api/organization/assemble/control/person/{bob}/icon → 期望 200 且回显 bob org icon（泄露）。
- 臂4 源码守卫：读 CARGO_MANIFEST_DIR/crates/personal_extend/src/avatar.rs 切 get_icon 段断言 `let _session` 且无 session.person_unique；读 crates/organization_assemble_control/src/u2_person.rs 切 person_get_icon 段断言无 require_admin/person_unique。

## 四、决定性实测

`cargo test --test r655b_avatar_blind_read_probe -- --test-threads=1` → 4 passed / 0 failed / EXIT=0。实测：alice 以有效会话读 bob 头像返回 200 且 body.data.avatar 含 bob canary 字节 base64、exists=true；bob 读自己 200、匿名无 token 401；org oneshot 读 bob 返回 200 且 data=R655B_BOB_ORG_ICON_CANARY；源码守卫通过。证明两实例 handler 本身无归属校验，认证用户可任意跨人读头像。

## 五、判级三分

P2：两实例均为认证后任意跨人读他人头像（PII base64），属越权读，非纯展示；实例1 兄弟 get_current_icon 已用会话身份、实例2 兄弟 person_set_icon 已有 require_admin，同文件读写/自身他人不对称，缺陷确凿。不升 P1：两实例路由不在 AUTH_EXEMPT_PATHS，须登录；oneshot 直调绕过全局 auth 仅为证明 handler 无归属校验，生产经 auth_middleware 约束为已认证用户；泄露为头像元数据非凭据/正文。不降 P3：认证用户可任意指定 person 跨人读，条件恒真、无默认回退。对齐 R651a get_detail 跨人 PII 盲读按 P2。

## 六、避重与可达性

docs 目录 grep r655b|avatar-blind|头像裸读|get_icon 对 audits 零命中；台账 R651a/R652 真修仅 personal.rs 的 get_detail，未涉及本两实例。两 handler 真源码@avatar.rs:169/u2_person.rs:604，两路由真注册@routes.rs:43/u2_router.rs:66。auth/bind.rs、empower/router.rs 的 /personal/ 别名为 empower 域非头像读。MCP server generated_routes.rs:20180/:16580 与 openapi 仅注册描述，不构成新行为。

## 七、Fail Loud（据实披露）

- 第三实例（非本任务两实例，不在写域）：personal::icon::get@crates/personal/src/icon.rs:25 —— 注释 :23 明写「公开接口，无需认证」，SQL 按 unique_id/name/id 三键枚举回显 auth_person.icon base64；其路由 /api/organization/assemble/personal/icon/{person}@personal/src/lib.rs:396 挂载 icon::get，且在 AUTH_EXEMPT_PATHS@constants.rs:86 在册、anonymous_write_routes.tsv:154 标 A3-真匿名+只读。即第三实例为匿名头像 PII 裸读，危害高于本两实例（P1 候选），但不在本任务两实例写域，本次零源码改不处理，明确披露供队长另行立项甄别/修复。
- 前端跨人消费链未坐实：前端 grep 头像读未发现对两实例端点的跨人调用；本甄别依据是后端 handler 真可被任意登录者请求（oneshot 实证），不依赖前端消费。
- 未跑 GUI 端到端（无浏览器凭据），以后端独占 PG oneshot/直调 handler 真执行 + 源码守卫替代。
- 编译期曾三次错误：两处相邻字符串字面量（Rust 不支持隐式拼接，改 format!(concat!(...))）、一处 base64 encode 缺 `use base64::Engine;`，以及 concat! 展开串无法隐式捕获（改显式命名参数），均修正后 GREEN，据实记录。
- 本次为验证型甄别，零源码改；两实例修复方向不在本轮实施。

## 八、SHA256 分列（口径另注）

- runnerSha（临时探针源字节 SHA256，据 meta）: 7e4459783c42106647f084f621ec4dd24e1aa11972e56b4000490a325db14b94
- docSha 口径：本文提交版文件整体 UTF-8 字节 SHA256（ops_stat revision）；自引用故不在正文写死具体值，以提交版为准。
- 口径说明：runnerSha 为临时探针文件原始字节 SHA256，据 meta 分列，不可由本文复算，据实说明；docSha 以最终提交版文件字节为准。
- 脱敏：全文 0 真值，连接串/口令/主机/端口均占位 <USER>/<PASS>/<TEST_HOST>/<PORT>，canary 串 R655B_*_CANARY 为占位非真值，LEAK=0。

## 九、修复方向（不在本轮实施）

- 实例1 get_icon：验签后应改用会话身份门（session.person_unique 与目标 unique_id 比对，或复用 load_icon_for_unique 的自身路径），跨人返 403/404，勿用 `let _session` 丢弃身份。
- 实例2 person_get_icon：应引入 Session 并校验目标 org person 归属（或 require_admin），与兄弟 person_set_icon 的 admin 门对称。
- 第三实例 icon::get（披露项）：匿名豁免应移除或按归属收口，另立条目处理。
