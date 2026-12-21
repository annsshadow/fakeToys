# 自动化规则写接口（t984）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`processplatform_service_processing/src/approval_automation.rs`、`src/routes.rs`、本 note。

## 1. 取证

- 管理出口就在 `approval_automation.rs`：
  - `automation_rules_list` :273-300（`u4_session` + `shared::middleware::is_admin` :278）；
  - `automation_enabled_set` :304-321（同样鉴权 :310）。
- 路由注册在 `routes.rs:64-65`：
  `GET /processplatform/service/processing/automation/rules`、`POST .../automation/enabled`。
- ⚠️ 发现的既有不一致：只读列表返回的是**进程内静态表** `AUTOMATION_RULES`，而本单的写接口落到数据库表 `x_automation_rule`（迁移 126）。两者尚未统一，记在这里。

## 2. 新增

`approval_automation.rs`：
- `validate_rule_input(body)`：`name` 非空；`event_type ∈ ALLOWED_EVENT_TYPES`（当前只有 `task_completed`）；`action_type ∈ {webhook,message}`；`action_config`：webhook 必须 http(s) URL，message 必须 title 非空且 title <=100 字、body <=2000 字。错误信息以**字段名**开头（`name:` / `event_type:` / `action_type:` / `action_config.url:` / `action_config.title:` / `action_config.body:`）。
- `automation_rule_create`：admin 门禁 → 校验 → `INSERT ... ON CONFLICT (name) DO NOTHING RETURNING ...`；冲突按既有约定返回 400 `name: 已存在`。
- `automation_rule_update`：admin → `enabled` 必填布尔 → `UPDATE ... RETURNING`；无行 404。
- `automation_rule_delete`：admin → `DELETE ... RETURNING`；无行 404。

`routes.rs`：新增
```
POST /processplatform/service/processing/automation/rule
PUT  /processplatform/service/processing/automation/rule/{id}
DELETE /processplatform/service/processing/automation/rule/{id}
```

## 3. 测试

不依赖数据库（本机可跑）：`rule_write_tests`
```
accepts_valid_inputs                     ... ok
rejects_bad_inputs_with_field_names       ... ok
create_requires_session                  ... ok   （无会话 401）
create_rejects_non_admin                 ... ok   （is_admin fail-closed → 403）
test result: ok. 4 passed; 1 ignored
```

带库（`#[ignore]`）`rule_crud_roundtrip`：创建 → 冲突 400 → 更新 enabled → 删除 → 重复删除 404。
~~当前失败：`创建应成功: Forbidden`~~ → **已修并转绿**：`is_admin`（shared_http/src/middleware/rbac.rs）要求 auth_person 行存在、角色 name=admin、角色未删未停用；原夹具的 `INSERT INTO auth_person` 少了真 NOT NULL 列（如 password_hash），语句被静默忽略。补齐 (id, unique_id, name, password_hash, locked) 并对 role/person_role 用 expect 而非忽略错误后：

```
test approval_automation::rule_write_tests::rule_crud_roundtrip ... ok
test result: ok. 1 passed
```

覆盖：创建 → name 冲突 400（带字段名）→ 更新 enabled → 删除 → 重复删除 404。

## 保留的记录：只读列表 vs 写接口的不一致

`automation_rules_list`（approval_automation.rs）返回的是**进程内静态表** `AUTOMATION_RULES`（外加进程内 enabled 开关），而本单的写接口（POST/PUT/DELETE）写的是**数据库表** `x_automation_rule`。两者尚未统一：后台看到的是静态表，改的是库。下一步应让只读列表也读库（同一张表）。

## 4. 注入反证

把 event_type 白名单判据改成 `if false && !ALLOWED_EVENT_TYPES.contains(&event_type)`：

```
test ... rejects_bad_inputs_with_field_names ... FAILED
panicked: 必须拒绝: ("a", "unknown_event", "message", Object {"title": String("t")})
```

文件 SHA256 还原一致（restore=True），复跑 4 passed。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check --workspace --all-targets` | 0（48.45s） |
| `rule_write_tests`（不带库） | 0（4 passed） |
| `rule_crud_roundtrip`（带库） | **1**（Forbidden，夹具问题，见 §3） |
| `node scripts/check-docs-integrity.mjs` | 0 |
