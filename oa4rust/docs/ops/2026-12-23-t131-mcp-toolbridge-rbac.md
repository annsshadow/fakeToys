# t131 MCP ToolBridge 无鉴权派发与 is_admin 混淆修复

- 元数据补录（t267）：任务 t131 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（3 个分组提交见 §改动） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 背景与结论
- `/mcp` HTTP 子应用此前只要求「登录」：内部 ToolBridge 路由不携带调用者身份，
  curated 工具（如 `person_create` → `POST /person`）绕过主路由的 admin/owner 门禁。
  A1 止血为入口整体 admin；B1+B2 再把 Session 透传进内部路由，使其复用同一套 RBAC。
- `is_admin` 用 `unique_id = $1 OR id = $1` 匹配角色。`unique_id` 与 `id` 是两个
  独立唯一索引，可碰撞：攻击者 `unique_id` 恰等于管理员 `id` 时被判定为 admin
  （t115 F2 / t132 复核）。B3 改为先解析调用者、歧义即拒绝。

## 改动（3 个分组提交）
- `d25b45995` fix(mcp): /mcp 入口在 RBAC 注册表按 admin 收紧 (t131 A1)
  - `oa4rust/backend/crates/shared_http/src/middleware/rbac.rs:449`：`register_exact("/mcp", Admin)`。
  - `rbac.rs:908`：注册表断言 `mcp_endpoint_is_registered_admin`。
- `89134990c` fix(mcp): ToolBridge 透传调用者 Session 并复用主应用 RBAC (t131 B1+B2)
  - `oa4rust/backend/crates/mcp_server/src/tool_bridge.rs:1420`：`session_scoped_authorize`
    （仅当请求带 `Session` 时执行主应用 `authorize_middleware`；stdio / API-key 无
    Session，保持本地信任开关）。
  - `tool_bridge.rs:1404`：该中间件挂在核心 router 上；`:1536` `call_tool_with_session`，
    `call_tool` 保留为无 Session 包装。
  - `oa4rust/backend/src/main.rs:303`：`mcp_handler` 取 `Extension<Session>`；
    `:336` 调 `call_tool_with_session`。
  - `main.rs:265` `apply_mcp_auth_layers` 抽出同一套层用于测试；`main.rs:855`
    `mcp_tools_call_requires_admin_before_dispatch`（普通登录用户 403 且 handler 未执行）。
  - `oa4rust/backend/crates/mcp_server/src/tests.rs:245`：
    `session_scoped_authorize_applies_rbac_only_with_session`（带普通 Session 的
    `POST /person` → 403；无 Session → 200 直达 handler）。
- `9f905aecc` fix(rbac): is_admin 先解析调用者身份，禁止 unique_id/id OR 混用 (t131 B3)
  - `rbac.rs:82-124`：CTE `caller`（分别按 `unique_id`、`id` 解析）+ `resolved`
    （两者都命中且不同 → NULL 拒绝；否则取唯一命中），再与角色表比较 `p.id`。
  - `rbac.rs:1090`：真库碰撞用例（管理员 `id=cov-ia-adm`，攻击者
    `unique_id=cov-ia-adm`；断言攻击者非 admin、管理员按 `unique_id` 仍命中）。

## 依据
- t115 F1/F2 审计、t132 复核（`team.json` 归档）：OR 混用可提权；最小修复为先解析
  规范 id 再比较，并记录 bind 会话的取舍。
- 主应用层序：`authorize` 在 `auth` 之后、写前缀 `/person` 由 `requires_admin` 收紧；
  `/mcp` 原先无注册表条目 → 兜底 `Authenticated`。

## 验证（容器 `oa4rust-t8-fixed`，真库 `oa4rust-t8-pg`）
- RED（A1 注册表）：`left: None right: Some(Admin)`；修复后 ok。
- RED（A1 层）：普通登录用户 POST /mcp tools/call `person_create` → `left: 200 right: 403`；
  修复后 ok 且 handler 未派发。
- B1+B2：`cargo test -p mcp_server --lib session_scoped_authorize_applies_rbac_only_with_session` → ok。
- B3：旧 SQL 对新 SQL 的同 fixture 对照（psql 事务内）：
  `old_sql_is_admin = t`、`new_sql_is_admin = f`、`new_sql_admin_by_unique_id = t`；
  `cargo test -p shared_http --lib is_admin_does_not_confuse` → ok。
- 回归：`cargo test -p shared_http --lib` 198 passed；`cargo test -p mcp_server --lib`
  30 passed；`cargo test -p oa4rust --bin oa4rust` 12 passed；`cargo fmt --check` 干净；
  `cargo clippy -p shared_http -p mcp_server -p oa4rust --all-targets` 无警告。

## 结果
- `/mcp` 需要真实 admin；内部 ToolBridge 对 HTTP 调用者执行与主应用相同的路由级
  RBAC；`is_admin` 不再因 unique_id/id 碰撞提权。改动仅限 `oa4rust/`。

## 遗留风险 / 未完成
- `is_admin` 在唯一 id 被他人 `unique_id` 占用时会对 bind 会话（Session 存 id）
  判为非 admin：安全方向 fail-closed，但 bind 管理员会失权。根治需登录时把
  `auth_person.id` 写入 Session（t132 建议，本次未做）。
- 其他 crate 仍复制了 `is_admin_db` 的 OR 写法（attendance/calendar/organization/
  general/correlation/processplatform/jpush/hotpic 等），本次只修共享 `rbac.rs`。
- Medium 未做：session 禁用闸 fail-open 与软删链接行过滤由 t153 跟进；OpenAPI
  `docs_router` 仍挂在鉴权层外（`main.rs:161` 附近）；`require_owner` 双 lowercase
  可能把大小写不同的两个身份归一（尚无测试）；独立 HTTP 的 `MCP_API_KEY` 仅启动时
  校验绑定安全性。
- 未做真实浏览器流程：MCP 端点由 API 客户端使用，本次以层/派发单测与真库 SQL
  对照验收。
