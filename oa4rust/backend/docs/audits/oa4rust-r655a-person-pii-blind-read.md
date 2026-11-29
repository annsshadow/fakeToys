<!-- R655a 通讯录 person.rs PII 身份盲读甄别（验证型，零源码改） -->

# R655a control/src/person.rs 通讯录 PII 身份盲读甄别

- 任务：t385；轮次：R655a；基线 HEAD：`207ef499844df1b41fbf44cbb6efe243ef519216`。
- 类型：验证型甄别（零源码改）；临时夹具真测后即删，证据副本置于 gitignored 目录。
- 连接串仅以环境变量注入（形状：`postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`），不入库。

## 一、锚点（独立逐行复核属实）

- `oa4rust/backend/crates/control/src/person.rs:65-68`：`pub async fn get(pool: Extension<Pool>, Path(flag): Path<String>)` —— 无 Session 参数。
- `:43-48` `person_flag_clause` 生成 `((id=$1) OR (unique_id=$1) OR (name=$1))`，即可按 id / unique_id / name 三键定位。
- `:100-104` SQL `SELECT id,unique_id,name,mobile,email,locked FROM auth_person WHERE {clause} AND deleted_at IS NULL`，仅绑路径 flag（`&[&flag]`）。
- `:109-125` 回显 `uniqueId/name/mobile/email/locked`（mobile/email 为真实 PII）。`:69-96` xadmin 特例返回虚拟详情，非 DB 记录，不影响本结论。
- `:135-140` `async fn query_page(pool:&Extension<Pool>,flag:&str,count:i64,is_next:bool)` 无 Session；`:145-165` 分页 SQL 含 `unique_id>$1 OR $1='' OR $1='-'`（prev 反向）；`:171-178` COUNT 全表；`:188-205` 逐行回显 mobile/email。flag 为 `''` 或 `'-'` 即返回首 100 人。
- `:226-232` `list_next`、`:250-256` `list_prev` 为 pub 包装，直调可达。路由 `control/src/routes.rs:31/34-41`，主路由 `backend/src/lib.rs:120` merge，生产可达。
- 权限反证：`shared/middleware/rbac.rs:435` `/api/person` 注册 `Authenticated`、`:450` `/api` 兜底 Authenticated；`security.rs:177-196` `requires_admin` 只管写（create/update/delete），读端点无归属门。

## 二、缺陷 vs 通讯录设计（独立裁决）

结论：确为缺陷，非“通讯录本可互查”的设计豁免。兄弟正确范本 `bbs_assemble_control/src/lib.rs:1914-1926` `user_info` 带 `session:Extension<Session>` 且 SQL 绑 `&[&session.person_unique]` 自限当前用户——证明本项目 PII 读取本应绑会话。get/query_page 却完全不接收身份、SQL 不绑会话，任一登录者可凭三键枚举或空白 cursor 批量 harvest 他人 mobile/email，与范本直接矛盾。

## 三、oneshot 真测（独占 PG，直调 pub handler）

- 环境：独占 PG 容器，端口以 `<PORT>` 占位；`DATABASE_URL` 仅环境变量；fresh_scratch(DROP+CREATE+run_migrations) + seed 两个合成身份；control crate 无 tower dev-dep，故直调 pub handler（参照 R651a 做法）。
- 命令：`cd oa4rust/backend && DATABASE_URL=<TEST_POSTGRES_URL> cargo test -p control --test r655a_person_pii_blind_read_audit -- --nocapture --test-threads=1`
- 结果：EXIT 0，`test result: ok. 3 passed; 0 failed`。
- 决定性输出：`R655A_ARM1_BLIND_READ_BY_ANY_FLAG=1`（id/unique_id/name 三键均回显他人 mobile/email）；`R655A_ARM1B_OWNER_READ_OK=1`；`R655A_ARM2_BLANK_FLAG_PAGINATION_HARVEST=1`（`''` 与 `'-'` 均返回多名用户 PII）；`R655A_SOURCE_GUARD no_session=1 flag_enum=1 blank_flag=1 returns_pii=1 sibling_self_scoped=1`。
- 夹具 sha256=1e0ab8e96ba9260b1bfff9036aa40ee216f5d2d0f10e4b8c4d08f1c446b85bf3（6472 字节，133 行）。

## 四、行为变化与危害

- 当前：任意登录用户换 flag 即可读他人 mobile/email/locked；空白 cursor 一次可取最多 100 人 PII。
- 期望（对照兄弟范本）：读 PII 应绑会话身份自限当前用户，或至少禁止空白 cursor 全表 harvest。
- 危害：个人敏感信息（手机/邮箱）批量泄露，可用于精准骚扰/撞库；locked 状态泄露可辅助账号探测。

## 五、三分裁决（据实，不硬凑）

- P2（1 项）：身份盲读 PII —— 生产经 auth_middleware 可达、三键可枚举、分页可批量 harvest、兄弟范本证明应绑会话。
- 不判 P1：需有效登录会话；纯读无写，不直接提权或篡改数据。
- 不判 P3：mobile/email 为真 PII，且 unique_id 可由多处列表端点获取，非仅展示层无害错乱。
- 不判 P0：无匿名未认证直达（生产挂 Authenticated），且无写操作。
- 局限据实披露：未跑 GUI 端到端；匿名裸 handler 在生产被中间件拦截，真测直调 handler 用于坐实 handler 自身无身份门；前端消费链未逐行坐实（前端直接 grep `/api/person` 零命中，属 o2server 契约路径），据此不作为降 L1 依据。

## 六、校验口径

- docSha：本文件 UTF-8 字节 sha256，读者对交付文件自行复算（口径 = 文件字节 sha256；具体值见交付报告）。
- runnerSha：`sha256(JSON.stringify(meta))` = 54d524753e0ff31a242c61e63d5cc9090a865b11ce508251dffa302d807ccc86；meta={`task`, `round`, `handler`, `head`, `fixture_sha`, `fixture_bytes`, `test_exit`, `test_passed`, `verdict`, `leak`}，与文档字节 sha 口径不同，据 meta 分列，不可由文档字节复算。
- 0 真值：无真实域名/IP/端口/口令/姓名/手机/邮箱；测试身份与 canary 均为合成占位；LEAK=0。
