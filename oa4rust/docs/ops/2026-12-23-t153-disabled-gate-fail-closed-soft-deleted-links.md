# t153 禁用闸 fail-closed 与软删链接授权修复

- 元数据补录（t267）：任务 t153 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（3 个分组提交见 §改动） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 背景与结论
- ① 禁用闸 fail-open：`SessionManager::person_is_disabled` 在「有连接池但取连接/查询失败」
  或「auth_person 查无此行」时一律返回 false（放行），且把放行结果写入 30s 缓存。
  数据库抖动或会话指向已删账号时，被禁用/已删身份仍可用满 30 秒甚至永久放行。
- ② 软删链接仍授权：授权判定只过滤了组与角色本身的 `deleted_at`，没有过滤
  组-角色/组-成员链接行的 `deleted_at`。历史导入的软删链接行仍会授权。
- 修复原则：禁用闸错误路径一律拒绝且不写缓存（fail-closed）；授权链路补齐链接行过滤；
  不改 schema、不改 API 形状。

## 改动（3 个分组提交）
- `90a9d32cc` fix(oa4rust): t153 禁用闸 fail-closed（shared_http）
  - `oa4rust/backend/crates/shared_http/src/session.rs:338`：`person_is_disabled`
    取连接失败、查询失败、查无此人 → 返回 true（拒绝）且**不写缓存**；
    查到行才计算 locked/deleted_at 并写缓存。未配置连接池仍放行（「未配置」非错误）。
  - 同文件测试：O9 夹具改为 id ≠ unique_id（原先 id==unique_id 掩盖差异）；
    新增 `disabled_gate_unknown_person_is_rejected`、
    `disabled_gate_db_error_fails_closed_and_not_cached`、
    `disabled_gate_rejects_soft_deleted_person`，以及 GREEN 对照
    `disabled_gate_without_pool_stays_open`。
- `8d839f010` fix(oa4rust): t153 组/角色链接软删过滤（organization_assemble_express）
  - `oa4rust/backend/crates/organization_assemble_express/src/endpoints_group2.rs:59`：
    `group_has_role` 的 SQL 追加 `gr.deleted_at IS NULL`。
  - `oa4rust/backend/crates/organization_assemble_express/src/endpoints.rs:477`：
    `person_has_role` 的 join 追加 `m.deleted_at IS NULL`、`gr.deleted_at IS NULL`
    （同属明确授权判定路径）。
  - `oa4rust/backend/crates/organization_assemble_express/src/tests_u2.rs`：
    新增真库用例 `group_has_role_ignores_soft_deleted_link`、
    `person_has_role_ignores_soft_deleted_links`（活跃链接 true 对照、软删链接 false、无 500）。
- docs(oa4rust): t153 台账（本文件）

## 依据
- ① 原实现注释自称「失败只是禁用清单读不到」（fail-open 的取舍）；但 t150 预案与
  t153 契约要求以不可变身份为准、错误即拒绝。`auth_session.person_id` 回填的是
  `auth_person.unique_id`（session.rs:440），unique_id 可变，故仅按 unique_id 查询
  仍有「改名/重建账号复用旧会话」的缺口——目标态 P2（Session.person_id +
  auth_session.person_uuid 回填）本轮不做，已单独立项。
- ② migrations/037_add_deleted_at.sql:31/:35 已给两张链接表加 `deleted_at`；
  当前代码只硬删链接（全仓无 `UPDATE x_org_group_(role|member) SET deleted_at`），
  软删行只可能来自历史导入/旧系统，但授权查询必须防御。
- 既有断言调整（收紧，未删除）：新契约下 3 个旧用例的前提失效，逐一修正：
  - `failing_pool_threshold_check_fails_open_and_persist_is_silent`：
    「失败池下 validate 成功」与新语义矛盾；改为钉「会话已进内存」(count==1)
    并显式断言失败池下 validate 必须 None。
  - `pg_validate_session_falls_back_to_db_and_rehydrates`：补 auth_person 夹具
    （id≠unique_id），不再依赖「无行放行」。
  - `t210_null_created_at_does_not_panic_validate_session`：scratch 库补 auth_person
    行（与同组 locked 用例一致），否则测不到 created_at 的 NULL 解码。

## 验证（真库 `oa4rust-t8-pg`，`DATABASE_URL` 指向该库）
- ① RED（临时回退源码改动后运行）：
  `cargo test -p shared_http --lib session::tests::disabled_gate -- --nocapture --test-threads=1`
  → 2 failed：`disabled_gate_unknown_person_is_rejected`（"会话指向不存在的登录名时必须拒绝"）、
  `disabled_gate_db_error_fails_closed_and_not_cached`（"查询错误必须 fail-closed"）；
  两个 GREEN 对照通过。恢复修复后同命令 5 passed（含既有 O9 用例）。
- ② RED（临时回退 group_has_role 的 SQL 过滤）：
  `cargo test -p organization_assemble_express --lib group_has_role_ignores_soft_deleted_link -- --nocapture`
  → 1 failed：`left: {"value": true}` vs `right: {"value": false}`；
  恢复后 `cargo test -p organization_assemble_express --lib has_role -- --nocapture --test-threads=1` 4 passed。
- 回归：`cargo test -p shared_http --lib` → 202 passed；
  `cargo test -p organization_assemble_express --lib` → 160 passed。
- `cargo fmt --all -- --check` 通过；`cargo clippy -p shared_http -p organization_assemble_express --all-targets` 退出码 0。

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：修复后同命令 5 passed（含既有 O9）；has_role 4 passed；`shared_http` 202 passed；`organization_assemble_express` 160 passed。

## 遗留风险
- P2 未做：Session 仍不带规范 person id，unique_id 改名/账号重建后的旧会话仍可能被
  迁移到新账号（t150 预案已列，需迁移 `auth_session.person_uuid` 并改全部 create_session 调用点）。
- 全站可用性代价：数据库不可用时禁用闸拒绝所有会话 → 全站 401（安全优先的既定取舍）。
- 软删链接的其余 30+ 读取点（列表/展示）本轮未改，仍可能展示软删关系；
  授权判定路径（group_has_role、person_has_role）已覆盖。部署前建议审计：
  `SELECT count(*) FROM x_org_group_role WHERE deleted_at IS NOT NULL;`（member 同）。
- 真库用例依赖 PostgreSQL；无库环境按 `is_db_available()` 跳过，跳过不等于通过。
- 纯后端修复，无 UI 交互变化，未做浏览器验收。
