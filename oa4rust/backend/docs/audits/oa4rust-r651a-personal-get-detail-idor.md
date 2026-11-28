# R651a personal_extend get_detail 跨人 PII 盲读甄别

> Kind: 验证型甄别（零源码改）。真父 HEAD=7ae8ff88b15d23a11df3c6e4abca6b5d0a661e41。
> 本轮为独立复核：侦察初判为缺陷，队长要求核对是否纯通讯录设计；不采信初判、不硬凑，三分据实裁决。

## 一、锚点（独立复核属实）

- `crates/personal_extend/src/personal.rs:139-173 get_detail(pool: Extension<Pool>, session_manager: Extension<SessionManager>, headers: HeaderMap, Path(id): Path<String>)`。
- `:148 let _session = session_manager.validate_session(&token).await.ok_or(Unauthorized)?`：仅验证会话存在，绑定后以 `_session` 丢弃身份，未取 `person_unique`。
- `:155-159 SELECT id,unique_id,name,mobile,email,icon FROM auth_person WHERE unique_id=$1 AND locked=false AND deleted_at IS NULL`：仅绑路径参数 `&[&id]`，无会话身份谓词。
- `:163-170` 回传 mobile/email 等 PII 字段。注释 `:131` 明言“需登录”，但登录身份未参与数据限定。
- 兄弟正确自限范本：同文件 `get_info:30-62`（`:47` 绑 `&[&session.person_unique]`）、`update_info:74-127`（`:94` 同），均只读取/改当前用户自己。
- `Session` 结构 `crates/shared/src/session.rs:27-32` 含 `person_unique` 字段，可取而本端点未取。
- 路由 `routes.rs:39 /api/personal/detail/{id} → get_detail`；主路由 `backend/src/lib.rs:121 merge personal_extend`、`:229 auth_middleware`（认证后可达）。
- 前端 `Personal.vue:443-454 loadPersonalMore` 的 `:454 api.get('/api/personal/detail/'+encodeURIComponent(uid))` 传当前用户 uid，属正常消费；但端点可被任意登录用户换 id 调用。
- `unique_id` 可枚举：全仓存在 `SELECT unique_id FROM auth_person` 列表端点（如 `/api/person/list/{flag}/next/{count}`），攻击者可先取他人 unique_id 再换入本端点。
- 台账避重：`docs/ops/current-state.md` 对 get_detail/personal/detail 0 命中；全仓 audit 文档对 `personal/detail`/get_detail 零专项甄别（其他 person 相关命中为不同维度），本次有增量价值。

## 二、缺陷 vs 通讯录设计（核心裁决依据）

- 若为通讯录设计（全员可见 PII），则 get_info/update_info 无需自限当前用户、get_detail 无需“需登录”注释；三端点不一致说明 get_detail 是自限体系的遗漏，而非有意全员可见。
- get_info/update_info 绑定会话身份自限当前用户，get_detail 验会话却丢弃身份、仅按路径 id 取数并返回 mobile/email，构成同 crate 内明确矛盾。
- 端点在 auth_middleware 之后（“需登录”），说明设计意图是认证后按身份取本人资料；任意登录用户换 id 取他人 PII 偏离该意图。

## 三、oneshot 真测（独占 PG，直调 pub handler）

- 独占 PG + fresh_scratch(oa_r651a_person) + run_migrations；DATABASE_URL 仅环境变量注入，形如 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`，不入库。
- 命令：`cd oa4rust/backend && DATABASE_URL=... cargo test -p personal_extend --test r651a_personal_get_detail_idor_audit -- --nocapture` → EXIT 0，1 passed / 0 failed。
- `R651A_UNAUTH_APP_LAYER=401`（无 token，validate_session 失败→Unauthorized）。
- `R651A_ARM1_CROSS_PERSON_PII_LEAK=1 unique=<TEST_PERSON_B> mobile_canary=<TEST_MOBILE_CANARY> email_canary=<TEST_EMAIL_CANARY>`：会话 A 换 id=<TEST_PERSON_B> → success，返回他人 mobile/email。
- `R651A_ARM1B_GET_INFO_SCOPED_TO_SELF=1`：同会话调 get_info 仅返回自身，反证自限体系存在。
- `R651A_ARM2_SELF_READ_OK=1`（本人读正常）、`R651A_ARM3_NO_TOKEN=401`、`R651A_ARM4_MISSING_ID=404`。
- `R651A_SOURCE_GUARD=discard_identity=1 binds_only_path_id=1 no_self_scope=1 returns_pii=1 get_info_self_scoped=1`。
- 夹具 134 行 / 6369 B，sha256=e14e7da4a45857812766f0434ee10e0181cd7e71fe19555e5fe941235df45257；夹具入 gitignored `oa4rust/test-results/r651a-person/`，源码树夹具已删、git 零残留。

## 四、行为变化与危害

- 变化：任意登录用户携带他人 unique_id 调 `/api/personal/detail/{id}`，返回该人的 id/unique_id/name/mobile/email/icon。
- 危害性：认证后跨人读取 PII（手机号、邮箱），unique_id 可枚举使批量拉取可行；纯读、无写/无越权操作；需有效会话（非认证前）。
- 不升 P1：需登录、纯读、PII 非凭据/口令，未观察到写/删/状态变更。
- 不降 P3：mobile/email 为真实 PII 且 unique_id 可枚举，属可规模化个人信息泄露，非展示层轻微问题。

## 五、三分裁决

- 可达真缺陷 1 项，P2：get_detail 身份盲读——验会话后丢弃身份、仅按路径 id 取数返回他人 PII，与同 crate get_info/update_info 自限体系矛盾，认证后可达。
- 不可达/无实质危害 L1：0（oneshot 真测跨人读取成功，非死代码/非纯演示桩）。
- 正常行为 3 类：匿名无 token→401；本人读正常；不存在的 id→404。

## 六、校验口径与真值

- 文档字节 sha256（docSha）= 提交后据文件 UTF-8 字节记录，声明口径：对本文档字节计算 SHA-256，可复算。
- runnerSha = a25389f00211e61fcf578cb221b090e0d399e640ff566c7c5f08de36fad789ef（= sha256(JSON.stringify(meta))，meta 为结构化运行元数据：task=t371/round=R651a/handler=get_detail/head=7ae8ff88…/fixture_sha=e14e7da4…/fixture_bytes=6369/test_exit=0/test_passed=1/verdict=P2/leak=false，按 JSON.stringify 键序计算，无法由文档字节复算，据实分列）。
- 真值：0 泄露。连接串以 `<TEST_HOST>:<PORT>` / `<USER>` / `<PASS>` 占位，测试身份用 `<TEST_PERSON_A>` / `<TEST_PERSON_B>`，canary 用 `<TEST_MOBILE_CANARY>` / `<TEST_EMAIL_CANARY>`；全仓无真域名/IP/口令/个人路径。
