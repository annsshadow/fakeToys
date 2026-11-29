# R646a calendar_assemble_control setting_create 跨人冒名写甄别

> Kind: 验证型甄别（零源码改）。真父 HEAD=03af0845145639f9273d4268c59b5b9eba2a7aed。
> 本轮为独立复核：侦察初判 P2，队长要求核对 cal_setting.person 是否真被授权/隔离/读过滤消费，不采信初判、不硬凑。

## 一、锚点（独立复核属实）

- `crates/calendar_assemble_control/src/u2.rs:1149-1197 setting_create(pool, Option<Session>, Json<Value>)`。
- `:1154 require_session(session)?` 裸丢弃身份——未绑定 sess、未取 session.person_unique（正确范本 `:340/:369 calendar_create` 用 `let sess=require_session(session)?; let person=sess.person_unique.clone()`）。
- `:1180-1183 person` 取自请求体 `body.get("person")`，完全非会话身份。
- `:1184-1191 INSERT INTO cal_setting (...,person,...) VALUES (...)` 无归属校验、无 creator 谓词。
- 路由 `routes.rs:132-133 POST /api/calendar_assemble_control/setting → setting_create`；前端 `CalendarApp.vue:244 settingCreate` 真实消费但只传 `{name:'日历设置'}`（不传 person/code，code 空→400，属演示桩）。
- 兄弟正确门：`:83-106 person_can_manage_calendar`、`:109-132 person_can_manage_event`（按属主/admin 判定）、`:323-329 setting_ismanager` 用会话身份。
- 台账避重：全仓 grep cal_setting 仅 security_gate_tests_b70.rs:6（匿名写会话门注释）、tests.rs:329/375/382（O10 单测）、u2.rs 本体；current-state.md 对 setting_create/cal_setting/日历设置 0 命中，从未专项甄别；b70 仅覆盖“会话存在档”，未覆盖冒名身份。

## 二、决定性疑点：person 是否真被消费（核心裁决依据）

- DDL `migrations/074_u2_small_modules.sql:86-96` cal_setting.person 为普通 TEXT，无外键、无唯一、无归属约束；`:98 uq_cal_setting_code` 仅 code 唯一。
- 全仓 `"person"` 输出点仅 4 处：`:309 setting_list_all` 展示输出、`:522`（cal_calendar.createor，他表）、`:1143`（calendar_create 回显）、`:1181`（setting_create 读取 body）。
- `setting_get_by_code:1201-1222` / `setting_get:1226-1247`：SELECT 了 person 但 json! 根本不输出；无会话、无 WHERE person 归属过滤（全局可读）。
- `setting_list_all:288-319`：无会话、无 WHERE person 过滤，person 仅作展示字段回传。
- 全仓无任何 `WHERE person` / `AND person` / 将 cal_setting.person 作数据隔离键的授权判定。**冒名填他人 person 不产生跨人数据访问或越权操作**。

## 三、oneshot 真测（独占 PG，直调 pub handler）

- 独占 PG + fresh_scratch(oa_r646a_cal) + run_migrations；`DATABASE_URL` 仅环境变量注入，形如 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`，不入库。
- 命令：`cd oa4rust/backend && DATABASE_URL=... cargo test -p calendar_assemble_control --test r646a_calendar_setting_create_idor_audit -- --nocapture` → **EXIT 0，2 passed / 0 failed**。
- `R646A_UNAUTH_APP_LAYER=401`（app 层裸 POST 经 auth_middleware 拒绝）。
- `R646A_ARM1_IMPERSONATION_PERSISTED=1 person=Some("<TEST_PERSON_B>")`：会话 A 携带 body.person=<TEST_PERSON_B> → success + person 原样落库。
- `R646A_ARM2_LIST_DISPLAYS_IMPERSONATED_PERSON=1`：list_all 展示被污染的 person。
- `R646A_ARM3_GET_ENDPOINTS_OMIT_PERSON=1`：get_by_code / get 不输出 person（无跨人数据访问）。
- `R646A_ARM4_NO_SESSION=401`；`R646A_ARM5_DUP_CODE_REJECTED=1`（重复 code→23505，请求缺陷非越权）。
- `R646A_SOURCE_GUARD=discard_identity=1 person_from_body=1 no_owner_predicate=1 person_not_isolation_key=1`。
- 夹具 183 行/8058 B，sha256=4651255233e82c3aff2d43ed198139ec9282d9f0cdad90c0380f87805c6f06a6；oneshot 日志 sha256=8395cecc46a8445fe4c3900014ac162bbb0b6cfad68a3031010b1eff8137ef4e。二者入 gitignored `oa4rust/test-results/`，源码树夹具已删、git 零残留。

## 四、行为变化与危害

- 变化：持任意有效会话，POST 携带他人 personId 创建 cal_setting 行，person 字段按请求体原样落库，并在 setting_list_all 展示为他人。
- 危害性：person 仅展示层误导（署名/归属显示错乱）；不影响任何授权判定、数据隔离或读过滤，无跨人数据访问、无越权写他资源、无数据丢失，属完整性/展示层轻微问题。
- 减级/不升级依据：需有效会话（不判 P0/越权认证前）；person 无消费链使 R641a/R643a 式“跨人覆写/软删他人资源”的危害不成立（不判 P1/P2）；但“body 身份未绑定会话、可冒名填任意 person”确属可复核的缺陷且 list_all 展示被污染（不降 L1）。

## 五、三分裁决

- 可达真缺陷 **1 项，P3**：setting_create 身份盲写——会话身份被丢弃、person 取自请求体、无归属校验，致他人 person 可被冒名写入并在 list_all 展示错乱；因 person 非隔离/授权键、无跨人数据访问，判 P3 展示/完整性轻微缺陷。
- 不可达/无实质危害 L1：0（冒名写真实落库、展示污染可复现，非纯演示桩）。
- 正常行为：匿名 401（会话门有效）、重复 code 被唯一约束拒绝、get_by_code/get 全局可读且不输出 person（符合“读公开”分层约定）。

## 六、校验口径与真值

- 文档字节 sha256 = 见提交后记录（docSha 按文件字节计算，与 runnerSha 口径不同）。
- runnerSha = e401f5bda9d2d802a6b650b1234ffb9fb1787a1c62b8baaf28bfbcf3095cfa80（= sha256(JSON.stringify(meta))，meta 为结构化运行元数据，无法由文档字节复算，据实分列）。
- 真值：0 泄露。连接串以 `<TEST_HOST>:<PORT>` / `<USER>` / `<PASS>` 占位，全仓无真域名/IP/口令/个人路径。
