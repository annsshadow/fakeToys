# t238 具名读端点属主/读权限门（cms + organization_assemble_express）

## 背景与结论

t237 审计（t234 批次）指出 4 个 P1 越权读端点：任意登录用户可按 id/名称读取
他人的文档字段、文件内容、脚本源码与手机号。本任务为 4 个端点补上既有的
属主/读权限门，并以跨用户 RED 用例反证「修复前可读、修复后被拒」。

## 改动（分组提交）

- fix：`crates/cms_assemble_control/src/lib.rs`
  - `document_u2_document_data`（:9195）：加 `Option<Extension<Session>>` 并走
    `cms_gate_document_read`（published 全员；draft 仅 creator/author_id 本人；
    admin 全开）。不存在回 `document not found` 信封，存在但无权 403。
  - `file_flag_appInfo_appInfoFlag_content`（:3684）：先按 app_id 取行，再用
    `cms_gate_owned_read("x_cms_file", "creator", row.id, …)`；无行保留
    `file not found` 信封，无权 403。
  - `script_uniqueName_app_flag_imported`（:6170）：SELECT 增 `creator`，用
    `cms_gate_owned_read("x_cms_script", "creator", row.id, …)`。
- fix：`crates/organization_assemble_express/src/endpoints.rs`
  - `person_mobile_flag`（:357）：`require_session` 前置（无会话 401，先于取库）；
    本人判定用 `auth_person(id = 行 id, unique_id = 会话 person_unique)`，
    非本人且非 admin 一律 403。
- test：
  - `crates/cms_assemble_control/src/tests_u2.rs`：
    `t238_named_read_endpoints_reject_cross_user`（真库；A 属主 200 success 信封，
    B 陌生用户 403）。
  - `crates/organization_assemble_express/src/tests_u2.rs`：
    `t238_person_mobile_requires_self_or_admin`（真库；本人 200，他人 403）；
    可达性断言 `/person/mobile/{flag}` 由落死池的 503 改为 401（门在取库之前）。

## 复现 / 反证（RED）

- 修复前 `t238_named_read_endpoints_reject_cross_user`：
  `stranger must not read document data` left 200 / right 403。
- 修复前 `t238_person_mobile_requires_self_or_admin`：
  `非本人非管理员不得读他人手机号` left 200 / right 403。
- script imported 首轮 RED 被掩盖：路由声明 `/script/{uniqueName}/app/{flag}/imported`，
  handler 取参却是 `Path((app_flag, unique_name))`，按 URL 语义传参查不到行，
  返回 200 error 信封。用例改用现有可命中的参数顺序后，门禁才真正被证伪；
  参数顺序差异记入遗留。

## 依据

- 既有门禁范式：`cms_read_gate` / `cms_gate_document_read` / `cms_gate_owned_read`
  （cms lib.rs:8235-8319），同型端点 `file_id`（:3824）、`script_id`（:5984）。
- 身份口径（t175/t178）：会话里是 `unique_id`，行上是 `id`，两者不可直接比较；
  本人判定必须经 `auth_person(id, unique_id)` 解析。
- 管理旁路统一走 `shared::middleware::is_admin`（t178 起 unique-first、歧义拒绝）。

## 验证（容器 `oa4rust-t8-fixed`，真库）

- RED→GREEN 定向：`t238_named_read_endpoints_reject_cross_user`、
  `t238_person_mobile_requires_self_or_admin` 均通过。
- 全量：`cms_assemble_control` 441 passed / 4 ignored；`organization_assemble_express`
  161 passed；两 crate 全部 test target 通过。
- `cargo clippy -p cms_assemble_control -p organization_assemble_express
  --all-targets -- -D warnings` 通过；改动行经 rustfmt 检查通过（仓库存在既有
  非 fmt 行，未全量格式化）。

## 结果

4 个 P1 收口。P2 未收口：本轮先完成 P1；t237 证据里的其余同型读端点由后续任务跟进。

## 遗留风险

- `/person/mobile/{flag}` 非属主返回 403，仍可据此推断该 id/姓名存在；彻底防枚举
  需统一返回空 map 或 404，属响应契约变更，需产品决策。
- `person_nick_name_flag`、`file_flag_appInfo_appInfoFlag_download` 等 P2 同型端点
  仍无门（见 t237 清单）。
- `x_cms_script` / `x_cms_file` 无 creator 的历史行在非 admin 下变为不可读（安全
  默认）；如需恢复访问要回填归属数据。
- `/script/{uniqueName}/app/{flag}/imported` 的路由参数顺序与 handler 取参顺序
  不一致，未在本任务修改，避免改变既有调用方语义。
