# t397 oa4rust 配置读权限门与 GET 写 CSRF 收口

## ① 问题

t392 复核确认的 P2 安全面（全部仍成立）：

- **越权读配置**：`GET /appconfig/{appId}`（cms routes.rs:611 → cms lib.rs:10612-10635）只落在
  Authenticated 前缀，handler 不取 Session，返回应用配置（含安全相关开关）。
- **越权读系统参数**：`GET /config/system` 与旧形状 `GET /config/system/config`（file
  routes.rs:234-235 → file lib.rs:2233-2284）无 Session，返回 `x_system_config` 全量 name/value。
- **GET 写**：`GET touch/expire|passexpired|touchdetained`（pp routes.rs:1066-1068 →
  touch.rs:10-26/29-45）在会话门后全表 `UPDATE PP_C_TOUCH_EXPIRE` 时间戳。
- **GET 写**：`GET /work/list/count/application/{applicationFlag}/process`（routes.rs:1084）与
  `GET /work/list/application/process/{count}/{applicationFlag}`（routes.rs:675）在
  `u4_require_ppc_actor` 之后 `UPDATE PP_C_WORK`（work.rs:169-204）。

前两类是跨用户配置泄露；后两类是 GET 写，绕过 CSRF（Origin 校验只针对写方法）和
`requires_admin`（按 HTTP 方法判定）。前端对 touch/work 两条路径 0 命中，改成 POST 不影响 UI。

## ② 根因

- 配置读 handler 只依赖模块级 `Authenticated` 前缀，没有 handler 级授权；无属主的系统级
  配置被当作普通业务数据读。
- 写操作沿用 legacy 的 GET 形状（`mockputtopost`/只读别名时代），而 CSRF 与 admin
  中间件按 HTTP 方法区分读写，GET 注册让两道门同时隐形。

## ③ 改动

- `cms_assemble_control/src/lib.rs` `appconfig_u2_get`：新增
  `Option<Extension<shared::session::Session>>`，`require_session` → `u2_require_admin`
  （门在 `shared::db::acquire` 之前）。
- `file_assemble_control/src/lib.rs` `config_system_config`：同上收口。
- `processplatform_assemble_surface/src/routes.rs`：touch 三条与 work count 两条
  （`_p2` 与 main）共 5 条 `get(...)` → `post(...)`；`manage` 只读变体保持 GET。
- 用例：
  - cms `security_gate_tests.rs::appconfig_get_requires_admin`：匿名 401、非 admin 403、
    真库 admin 正控制（无库自动跳过）。
  - file `security_gate_tests.rs::t397_config_system_get_requires_admin`：同上。
  - pp `security_gate_tests.rs::get_write_aliases_are_registered_as_post`：源码级钉死
    5 个 handler 不再出现在 `get(...)`、必须在 `post(...)`。
  - pp `tests_u2.rs:466` 的 legacy 路径探针 GET → POST。
- 重新生成并保持一致的生成物：`openapi/src/lib.rs`、pp `tests_generated.rs`、
  `parity/src/generated_tests.rs`、`mcp_server/src/generated_routes.rs`、
  `tests/contracts/backend-route-methods.fixture.ts`。

## ④ 验证

Windows GNU 工具链下链接 `printpdf.dll` 会报
`ld.exe: error: export ordinal too large: 78491`；按仓库既有口径加
`RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` 后正常。

- `cargo test -p processplatform_assemble_surface --lib get_write_aliases_are_registered_as_post`
  → 1 passed。
- `cargo test -p cms_assemble_control --lib appconfig_get_requires_admin` → 1 passed。
- `cargo test -p file_assemble_control --lib t397_config_system_get_requires_admin` → 1 passed。
- `cargo test -p processplatform_assemble_surface --lib` → 802 passed / 1 failed / 12 ignored。
  失败为既有 `dto_contract_id_time_row_other_modules_match_select`：它读取的 control.rs、
  keylock.rs、datarecord.rs 本 diff 均未触碰，且单跑可稳定复现，与本任务无关。
- `cargo test -p cms_assemble_control --lib` → 443 passed / 0 failed / 4 ignored。
- `cargo test -p file_assemble_control --lib` → 136 passed / 1 failed / 29 ignored。
  失败 `tests::tests::b3_non_admin_can_delete_own_file_entity` 报
  `Unavailable("database connection failed: db error")`，是该环境无 PostgreSQL 的既有
  环境依赖（同文件其它真库用例被 ignored），与本 diff 无关。
- `python scripts/check_generated_tests_up_to_date.py` → OK。
- `python scripts/check_openapi_up_to_date.py` → OK。
- `python scripts/check_generated_artifacts_up_to_date.py` → OK。

## ⑤ 遗留与风险

- admin 正控制臂依赖 PostgreSQL 种子（person-admin → role-admin），无库环境自动跳过；
  本环境的 401/403 离线臂已实跑通过。
- pp DTO 契约失败与 file `b3_non_admin_can_delete_own_file_entity` 失败不是本 diff 引入，
  但会让全量套件非全绿，需对应 owner 处理。
- touch/work 的权限维度不变（会话 / owner），本改动只把 CSRF 维度从 GET 收回到 POST；
  `requires_admin` 对 touch 仍不适用（handler 只要求会话）。
