<!-- R657a 通讯录 person.rs PII 盲读修复方向裁决（验证型，零源码改） -->

# R657a 通讯录 person.rs PII 盲读修复方向裁决：互查语义 vs 批量 harvest

- 任务：t395；轮次：R657a；基线 HEAD：`333bb3d4688d06931b28f6cd09bf4802ed2cfade`（实测吻合派发）。
- 类型：数据面裁决（验证型，零源码改动）；唯一入库产出为本脱敏裁决文档。
- 裁决问题：R655a（t385/qa-e2e 判 P2，六维终审 t388 pass）以兄弟范本 bbs user_info 类推，建议将 person::get / query_page 绑会话自限当前用户。本轮独立裁决该修复方向是否制造产品语义误判。
- 连接串仅以环境变量注入（形状 postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres），0 真值入库。

## 一、裁决结论（据实，不硬凑）

**合法通讯录互查设计，不修复；推翻 R655a 的「绑会话自限当前用户」修复方向。**
- person::get / list_next / list_prev 的语义是按 flag 查任意人（通讯录），与 bbs user_info 的「查当前登录自己」不同构；以后者惯例改写前者会直接摧毁通讯录互查功能。
- 认证门槛真实存在：`/api/person` 注册 `PermissionLevel::Authenticated`，匿名实测 401，不存在匿名批量 harvest。
- 空白 cursor 首 100 人是标准游标分页入口，`count` 有 `clamp(1,100)` 上限，不是新增的越权漏洞。
- 真 PII（mobile/email）无脱敏、无管理员分层属产品/合规决策，不是 IDOR 缺陷；若产品确需收紧，正确方向是脱敏或权限分级，而非绑会话只允许查自己（见第六节）。

## 二、源码锚点复核（独立逐行，属实）

- `crates/control/src/person.rs:43-48` `person_flag_clause` 生成 `((id=$n) OR (unique_id=$n) OR (name=$n))` 三键；`:65-68` `get(pool, Path(flag))` 无 Session。
- `:100-125` SQL `SELECT id,unique_id,name,mobile,email,locked FROM auth_person` 仅绑路径 flag，回显 cross-person PII；`:135-201` `query_page` 无 Session，`unique_id>$n OR $n='' OR $n='-'` 空白 cursor 首 100 人，`count.clamp(1,100)`。
- `crates/control/src/routes.rs:31/34-41` 注册 get/list，主路由 `backend/src/lib.rs:120` merge，生产可达；`rbac.rs:435` /api/person 为 Authenticated，`token.rs:157-159` 无凭据 401。
- 对照范本 `crates/bbs_assemble_control/src/lib.rs:1914-1926` user_info 带 `session:Extension<Session>` 且 SQL 绑 session.person_unique 自限——语义是查自己。
- `crates/control/src/person.rs` grep is_admin/require_admin 为 0；backend control crate 无脱敏先例。

## 三、全栈 oneshot 真测试（独占 PG，EXIT 0）

- 环境：独占 PG 容器端口以 <PORT> 占位；DATABASE_URL 仅环境变量；fresh_scratch(DROP+CREATE+run_migrations) + seed 三个合成身份；`create_app` 挂真实 auth_middleware + authorize_middleware，`shared::testing::send_request` oneshot。
- 命令：`cd oa4rust/backend && DATABASE_URL=<TEST_POSTGRES_URL> cargo test --test r657a_person_pii_decision_probe`（占位，真值不入库）。
- 结果：1 passed / 0 failed，EXIT 0。五臂如下：
- ARM1 登录 alice 按 bob 的 unique_id/name/id 三键查详情，均 200 回显 bob 的 mobile/email canary —— 跨人互查能力坐实。
- ARM2 空白与减号 cursor 一次返回 alice+bob 两名 PII —— 批量 harvest 面坐实。
- ARM3 对照 bbs user_info 仅回自己 mobile、不含跨人 canary —— 范本自限语义坐实。
- ARM4 匿名详情与匿名列表均 401 —— 认证门槛坐实。
- ARM5 源码守卫：get 段无 Session、PII 列、三键、空白 cursor、bbs 自限 SQL 全部命中。

## 四、决定性裁决依据（推翻 R655a 方向）

- 4.1 前端消费链坐实互查是合法功能（推翻 R655a 局限披露）：`frontend/apps/desktop/src/views/OrgViewer.vue:1561` 消费跨人 mobile（`手机 ${mobRow?.mobile}`）；`OrgDirectoryApp.vue:106` 展示通讯录联系人 phone/email；`Personal.vue:28-29` 的 user.mobile/email 是查自己。两类语义并存，通讯录互查是产品明示功能，grep /api/person 零命中只因前端走契约别名与字段消费，不能据此判盲读。
- 4.2 范本不同构：bbs user_info 是用户中心查自己；person::get 是通讯录按 flag 查他人。R655a 用前者推导后者应绑会话，属语义误判。
- 4.3 认证门槛真实：匿名 401 实测坐实，不存在 R655a 所虑的匿名直达 harvest。
- 4.4 空白 cursor 是标准分页首屏（带 100 上限），分页端点本就用于遍历花名册；将其定性为新增漏洞等同于否定分页功能本身。

## 五、三分裁决（据实）

- 结论：**合法设计，不修复**（L1 级别：无需新条目）。R655a 判 P2 的事实基础（跨人可读 PII）属实，但其修复方向（绑会话自限）错配产品语义，不能采纳。
- 不判 P0/P1：真实认证门槛存在，匿名不可达，无写操作。
- 残余风险据实记为产品/合规项而非安全缺陷：PII 明文回显、无角色分级，若合规要求应为独立的产品需求（第六节），不为凑轮次硬改成 IDOR 修复。

## 六、若产品确需收紧的替代方案（不破坏互查）

- 对 mobile/email 做字段级脱敏（如仅后四位可见），保留按 flag 查人的通讯录语义。
- 引入角色分级：普通用户查互查的白名单字段，管理员或本人可见完整 PII。
- 对批量分页查询加审计日志与速率限制，而非禁止空白 cursor 首屏。
- 以上均须产品确认后另立条目，本轮不实施。

## 七、Fail Loud 与脱敏

- 未跑 GUI 端到端，以全栈 oneshot（真实中间件链）替代并据实披露。
- 前端跨人消费链以源码逐行坐实（4.1），非运行时抓包；契约别名路径与字段映射据源码判定。
- 临时 PG 容器与临时契约探针用完即删；工作树零源码改动，唯一入库产出为本文档。
- 0 真值：无真实域名/IP/端口/口令/姓名/手机/邮箱；测试身份、连接串、canary 全为占位；LEAK=0。

## 八、校验口径

- docSha：本文件 UTF-8 字节 sha256，读者对交付文件自行复算（口径 = 文件字节 sha256；具体值见交付报告，不在文档内自引用以避免悖论）。
- runnerSha：sha256(JSON.stringify(meta)) = 3b0d8f458651767c7727ab13584bc2e96fdbac3ce23306bda38b485943a9b8ba；meta 键为 task / round / handler / head / fixture_sha / fixture_bytes / test_exit / test_passed / verdict / leak，与文档字节 sha 口径不同，据 meta 分列，不可由文档字节复算。
