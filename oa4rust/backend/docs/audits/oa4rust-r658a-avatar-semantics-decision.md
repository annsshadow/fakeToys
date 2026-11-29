# R658a 头像裸读族语义冲突——数据面裁决（维持 P2，不构成 L1 合法互看功能，零源码改）

## 一、结论（裁决）

**维持 R655b 的 P2 判级，不构成 R657 先例意义上的「合法互看功能」L1，不修复。**

本报告回答队长提出的核心疑问：R655b 判头像裸读族两实例 P2，但 R656 已修第三实例匿名头像 P1——头像跨人读是否与 R657 通讯录一样属于「登录互看同事」的产品正常功能、应降 L1 不修？

**裁决：不是。** 决定性依据是前端消费链逐行核实：前端**不存在面向用户的跨人头像图片展示**。个人中心两处 GET 均用 `uid = user.value.unique` 查自己；组织查看器唯一的跨人头像 GET 是字面量 `person/0/icon` 的 toast 探测（非头像展示）；通讯录列表头像是 CSS 首字非图片。这与 R657 的 `OrgViewer.vue:1561` 真消费跨人 mobile（`手机 ${mobRow?.mobile}`）**不同构**。故 R655b 以「同文件读写/自身他人不对称」为导向 P2 未被推翻，本轮据实维持 P2，不为凑轮次硬改，也不误降 L1。

## 二、任务背景与裁决问题

- R655b（t386）判头像裸读族两实例 P2：实例1 `personal_extend::avatar::get_icon` 验签后 `let _session` 弃身份、SQL 三键枚举回显头像 base64；实例2 `organization_assemble_control::person_get_icon` 无 Session 按 org person id 直查 icon。其 Fail Loud 明写「前端跨人消费链未坐实」。
- R656（t393）真修第三实例 `personal/src/icon.rs:25` 匿名头像盲读 P1（会话身份门 + 双锁收敛）。
- R657a（t395）裁决通讯录 `person.rs` PII 盲读为「合法互查设计、不修复」，推翻 R655a 修复方向，决定性依据是前端真消费跨人 mobile。
- **本轮问题**：头像裸读是否同 R657——若组织通讯录登录互看同事头像是产品正常功能，则应比照 L1 不修；否则维持 P2。R655b 未覆盖此语义维度。

## 三、前端消费链决定性证据（逐行独立复核）

精确搜前端对两实例端点的调用共 16 命中，逐条归类：

- `Personal.vue:419/:444` `const uid = String(user.value?.unique ?? user.value?.id ?? '0')` → `:424` `s(api.get('/api/person/icon/${encodeURIComponent(uid)}'))`、`:455` `s(api.get('/api/icon/${encodeURIComponent(uid)}'))`。`uid` 恒取当前登录用户自身，**查自己（个人中心自服务）**，非跨人读。
- `Personal.vue:198` `api.upload('/api/person/icon/${user.value!.unique}', formData)` → 上传自己头像，写操作不在本轮两实例读路径。
- `OrgViewer.vue:460` `s(api.get('/api/organization/assemble/control/person/0/icon'))` → **字面量 "0"** 的批量探针（toast 计数用途），非按真实同事 flag 展示头像；不构成「互看同事头像」UI。
- `OrgViewer.vue:882` `api.put('/api/organization/assemble/control/person/${e}/icon', {icon: ''})` → 管理员清空头像写操作（orgAccount prompt 输入 flag），非读。
- `OrgDirectoryApp.vue:101` `person-avatar` 包裹 `fmt(r.name ?? r.unique ?? r.credential ?? '')` → **CSS 首字**，非图片；`:106` phone/email 展示属 R657 已裁决的通讯录 PII 范畴，与头像读无关。
- 全局头像渲染：BBSForum.vue:81/167、IMChat.vue:21/46/81 均 emoji/首字占位；Personal.vue:17 `avatar-large` 取 `user?.name?.charAt(0)` 首字。

**结论：无任何面向用户的跨人头像图片展示场景。** 存在的跨人 GET 是字面量 "0" 探针，与 R657 真实渲染他人 mobile 文本有本质区别。

## 四、源码锚点与认证门槛（逐行独立复核）

- 实例1 `oa4rust/backend/crates/personal_extend/src/avatar.rs:169-200`：`pub async fn get_icon(pool, session_manager, headers, Path(person))`；`:176-181` 验签后 `let _session = ...ok_or(Unauthorized)?`（弃身份）；`:185-188` SQL `SELECT icon, unique_id FROM auth_person WHERE (unique_id = $1 OR name = $1 OR id = $1) AND locked = false AND deleted_at IS NULL` 仅绑 `&[&person]`，无归属谓词；`:195-196` `render_icon` 回显头像 base64。兄弟 `get_current_icon@:153-166` 验签后 `:165` `load_icon_for_unique(&pool, &session.person_unique)` 用会话身份——自身/他人不对称。
- 实例2 `oa4rust/backend/crates/organization_assemble_control/src/u2_person.rs:604-623`：`pub async fn person_get_icon(pool: Extension<Pool>, Path(flag): Path<String>)` 无 Session；`:606` `resolve_person_id` → `u2_helpers.rs:172-183` `resolve_generic_id` SQL `SELECT id FROM x_org_person WHERE (id = $1 OR name = $1)`；`:611` `SELECT icon FROM x_org_person WHERE id = $1` 绑 `&[&pid]`；`:617-619` icon 回显。兄弟 `person_set_icon@:626-649` 有 `:632` `require_admin`——读写不对称。
- 路由：`personal_extend/src/routes.rs:43` `/api/icon/{person}` → get_icon；`u2_router.rs:65-66` `/api/organization/assemble/control/person/{flag}/icon` → get(person_get_icon).put(person_set_icon)。
- 认证门槛：`shared/src/middleware/constants.rs` AUTH_EXEMPT_PATHS 全文 grep icon|avatar 仅 `:87/:88` 两条（均 `get_current_icon` 写路由别名，非本两实例路由）→ 实例1 `/api/icon/{person}` 与实例2 `/api/organization/assemble/control/person/{flag}/icon` **均不在匿名豁免表，须登录**。生产全栈 `backend/src/lib.rs:157` merge org router、`personal_extend` 路由挂载，经 auth_middleware 约束。

## 五、真测试方法（全栈 oneshot，真实执行非静态断言）

临时探针 `oa4rust/backend/tests/r658a_avatar_semantics_probe.rs`（独占 scratch 库 + 用后即清，验证型不入库）。连接串仅经 env `DATABASE_URL` 注入，占位形状 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`（0 真值）。`scratch()` 用 admin 连接 DROP/CREATE + `shared::migrate::run_migrations`；`seed()` 插 auth_person（alice/bob，`bob.icon=data/avatar/r658a-bob.png` 内容 `R658A_BOB_AVATAR_CANARY_BYTES`）与 x_org_person（org-bob `icon=R658A_ORG_BOB_ICON_CANARY`）。`create_app(pool, SessionManager::with_pool, RateLimiter::new)` 挂真实 auth_middleware + authorize_middleware，`shared::testing::send_request(app, Method::GET, uri, None, token, None)` 走 tower oneshot，`create_session` 生成未过期 token。

- ARM1 实例1跨人：alice 持 token 按 bob 的 unique_id/name/id 三键读 `/api/icon/{person}` → 期望 200 且回显 bob 头像 canary base64 + exists=true。
- ARM2 实例1本人/匿名：bob 读自己 200；匿名无 token 401。
- ARM3 实例2跨人：alice 持 token 读 `/api/organization/assemble/control/person/{org-bob id|name}/icon` → 期望 200 回显 org icon canary。
- ARM4 实例2匿名：无 token 401。
- ARM5 源码守卫：读 avatar.rs 切 get_icon 段断言 `let _session` + 三键 + 无 `session.person_unique`；读 u2_person.rs 切 person_get_icon 段断言无 Session/无 require_admin/直读 icon。

## 六、决定性实测

`cargo test --test r658a_avatar_semantics_probe -- --nocapture` → **1 passed / 0 failed / REAL_EXIT=0**。实测五臂全绿：ARM1 三键跨人读均 200 回显 `R658A_BOB_AVATAR_CANARY_BYTES` 的 base64、exists=true；ARM2 本人 200、匿名 401；ARM3 实例2 按 id/name 跨人读均 200 回显 `R658A_ORG_BOB_ICON_CANARY`；ARM4 匿名 401；ARM5 源码守卫通过。证明：（1）两实例 handler 本身确无归属校验、已登录者可跨人读头像；（2）两路由生产经 auth 约束为已认证用户（匿名 401 实测），非 R656 已修的匿名盲读。

## 七、三分裁决（据实，不硬凑）

- **不升 P1**：两实例路由均须登录（匿名实测 401），不同于 R656 已修的匿名 P1；泄露为头像图片/PII 元数据，非凭据或正文。
- **维持 P2**：认证用户可无差别跨人读取他人头像（三键枚举/org person id 直查），同源同文件兄弟路径已用会话身份或 admin 门，自身/他人与读/写双重不对称，缺陷确凿；且前端无合法互看功能可为其背书。
- **不降 L1（不修）**：与 R657 相反——前端无跨人头像图片展示场景，R655b「前端零命中」陈述经本轮逐行坐实后**仍支持**无合法互看功能，R657 降 L1 的关键前提（真实消费跨人数据）在本主题不存在。
- **不降 P3**：跨人读条件恒真（任意 person 参数），无默认回退或偶发约束，属稳定越权读而非边角问题。

## 八、与 R657/R655a 先例对照

| 维度 | R657a 通讯录 PII（裁决不修） | R658a 头像裸读（本轮维持 P2） |
|---|---|---|
| 前端消费 | OrgViewer.vue:1561 真消费跨人 mobile `手机 ${mobRow?.mobile}` | 仅查自己 + 字面量 "0" 探针 + 管理员写；无跨人头像展示 |
| 语义 | 通讯录互查是产品正常功能 | 无「互看同事头像」产品功能 |
| 认证 | `/api/person` Authenticated | 两实例均须登录 |
| 裁决 | 合法互查 L1 不修 | 认证后越权读 P2 |

R655a 当时「前端零命中不作降 L1 依据」的保守表述在 R657 被真实消费推翻；本轮同样逐行核查后，结论是**确实无**跨人头像消费，故不能套用 R657 的不修先例。

## 九、避重与可达性

docs/audits 目录 grep avatar|头像 已确认 R655b 为唯一在册头像甄别文档（本轮为其语义维度补充裁决，非重复）。两 handler 真源码与两路由真注册均独立复核，MCP/openapi 仅注册描述不构成新行为。第三实例 `icon::get` 匿名 P1 已由 R656/t393 真修，本轮不重复。

## 十、Fail Loud（据实披露）

- 未跑 GUI 端到端（无浏览器凭据），以前端源码逐行消费链 + 全栈 oneshot 真执行 + 源码守卫替代；前端结论为源码坐实，非抓包实证。
- 本轮为验证型甄别，零源码改；仅新增本审计文档，不实施修复。
- 维持 P2 不等于要求立即真修：修复方向（实例1 改用会话身份门、实例2 引入 Session/admin 门）已在 R655b 文档记录，是否排期由队长决策；本轮不为凑轮次硬改。
- 连接串、口令、主机、端口均占位 `<USER>/<PASS>/<TEST_HOST>/<PORT>`，canary 串 `R658A_*_CANARY` 为占位非真值；独占 PG 容器与临时探针、头像夹具用后即清。

## 十一、SHA256 分列（口径另注）

- runnerSha（临时探针源字节 SHA256，据 meta）: 9c340f2421594bfa4573839fc478cc422a0a6761040f4a87bec6add13829d62c
- docSha 口径：本文提交版文件整体 UTF-8 字节 SHA256（ops_stat revision）；自引用故不在正文写死具体值，以提交版为准。
- 口径说明：runnerSha 为临时探针原始字节 SHA256，据 meta 分列，不可由本文复算；docSha 以最终提交版文件字节为准。
- 脱敏：全文 0 真值，LEAK=0。