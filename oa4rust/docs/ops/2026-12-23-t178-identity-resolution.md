# t178 身份解析统一与跨列碰撞拒绝

- 元数据补录（t267）：任务 t178 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（三提交见 :29 改动节） ｜ 判定 未记录（§结果 有回归数据，无 verdict）

## 背景与结论
- 根因不是单个 OR，而是**会话身份模型混用**：登录会话存 `unique_id`，大量代码把它当
  `auth_person.id` 用；而 `id` 与 `unique_id` 是两列独立唯一键，无跨列约束
  （`oa4rust/backend/migrations/001_create_auth_tables.sql:5-6`）。
- 旧判据 `(p.unique_id = $1 OR p.id = $1)`：攻击者 `unique_id` 恰等于管理员 `id` 时被
  当成管理员（t115 F2 / t131 B3 / t175 复核）。
- 本次：新增共享解析器 `shared_db::identity`（`unique_id` 优先、跨列碰撞即拒绝、
  缺失/歧义一律 fail-closed）；9 处副本收敛到同一解析；注册入口拒绝跨列碰撞并校验
  注册开关；`icon`/`u2` 的 flag 解析统一（多行歧义 400）；MCP 独立服务文案改为
  `MCP_API_KEY`。

## 复现 / 反证
真库事务内对照（`oa4rust-t8-pg`，结束后 `ROLLBACK`，无残留）：

| 场景 | 旧 OR 判据 | 新 resolve_expr |
| --- | --- | --- |
| 碰撞：管理员 `id='t178-red-admin'`，攻击者 `unique_id='t178-red-admin'` | `is_admin = t`（提权） | `resolved_id = NULL`（拒绝） |
| 正常：管理员 `unique_id='t178-red-admin-u'` | `t` | `t178-red-admin`（仍识别） |

注册入口（源码反证）：`git show HEAD:…/regist.rs` 无 `PERSON_REGISTER`、无
`auth_person WHERE id` 预检查；现在 `regist.rs:18`/`:25` 有开关，`:113` 有 id 碰撞
检查（注册表里 `POST /person/regist` 仍是 Public，见 `rbac.rs` 历史条目）。

说明：本轮未在修前运行 Rust 测试留存 RED 日志（改动与用例同批完成），以旧/新 SQL
对照与 HEAD 源码反证作为复现证据；新增用例在修复后为 GREEN。

## 改动（3 个分组提交）
### `004e8bd3b` fix(identity): shared identity resolver replaces cross-column OR in is_admin copies (t178)
- `oa4rust/backend/crates/shared_db/src/identity.rs`（新）
  - `:16` `IDENTITY_LOOKUP_SQL`：两列分别子查询，单行返回 `by_unique_id` / `by_id`。
  - `:22` `IdentityResolution { Resolved/NotFound/Ambiguous }`；`:49` `classify`
    （unique 优先；两列命中不同人 = 歧义）。
  - `:62` `resolve_expr(ph)`：可嵌入 WHERE，歧义/缺失为 NULL；`ph` 仅限代码内 `$N`。
  - `:78` `resolve_person_id`：SeaORM 连接上的 fail-closed 解析。
- `shared_db/src/lib.rs` 声明 `identity`；`shared/src/lib.rs` 再导出。
- `shared_http/src/middleware/rbac.rs:84` `is_admin` 保持两列分别解析；`:122`/`:140`/
  `:169` `person_has_role`/`person_has_group` 先把会话身份解析成 `auth_person.id`。
- 9 处跨列 OR 收敛：`attendance_core_entity:49`、`correlation_core_entity:40`、
  `calendar_core_entity:54`、`organization_core_entity:83`、`general_core_entity:48/:62`、
  `hotpic_core_entity:97`、`jpush_core_entity:43`、`processplatform_core_entity:32`、
  `organization_assemble_control/src/u2_person.rs:32`；同文件 `:62` 起
  `resolve_team_leader` 跨列碰撞返回 400 而非静默取一行。
- `calendar/src/lib.rs:81-86`：r602 以源码文本锁定 `require_owner(&pool, &sess,
  &createor)` 形参，按 clippy 建议改会破坏守卫，故局部 `#[allow(needless_borrow)]`。

### `7010b6b0b` fix(personal): reject cross-column registration collision, honor switch, unify flag resolution (t178)
- `personal/src/regist.rs:18` `parse_registration_switch`（仅 1/true/yes/on）、`:25`
  `registration_enabled`；`:62` `register_with_switch` 在开关关闭时返回
  `registration is disabled`；`:113` 预检查 `auth_person.id` 碰撞（含软删行，因解析
  不看 `deleted_at`）；`:202` `check_name` 同时检查两列。
- `personal/src/u2.rs`：`regist_mode` 复用 `registration_enabled`；`resolve_person_flag`
  统一解析（unique 优先、碰撞 400、仅 name 多行 400）。
- `personal/src/icon.rs`：同一解析口径替换 `(unique_id OR name OR id)` + `query_opt`。
- `mcp_server/src/runtime_guard.rs:30`：`OA4RUST_API_KEY` → `MCP_API_KEY`（`main.rs`
  实际读取的常量名）。

### 本提交 test/docs
- `personal/src/t178_registration_tests.rs`（新）：开关解析单测 + 3 个真库用例
  （id 相等、跨列碰撞、开关关闭）。
- `jpush_core_entity/tests/r616a_jpush_device_delete_owner_contract.rs:167`、
  `r626a_device_list_owner_fix_contract.rs:184`：谓词常量改函数后守卫锚点随符号
  改名，语义仍为「归属门存在且不再 OR 两列」。
- 本台账。

## 依据
- t175 报告（团队归档）：9 处副本矩阵、碰撞链、注册入口 Public 且不校验开关。
- t115 F2 / t132 / t131 B3 的历史结论与修法（先解析再比较）。
- `migrations/001:5-6` 两列独立唯一键；`002` 种子 `admin`。

## 验证（容器 `oa4rust-t8-fixed`，真库 `oa4rust-t8-pg`）
- `cargo check`（13 个受影响 crate）：Finished，无错误。
- `cargo clippy … --all-targets`（14 个 crate，含 calendar）：无警告。
- `cargo fmt --check`：干净（顺带规范化了 t159 遗留的三处未格式化代码：
  `shared/src/calendar_access.rs`、`calendar/src/security_gate_tests.rs`、
  `calendar_core_entity/src/security_gate_tests_t159.rs`）。
- 回归：`shared_http --lib` 205 passed；`mcp_server --lib` 30 passed；
  `--bin oa4rust` 12 passed；`shared` 59 passed；`shared_db` 全绿（含真库碰撞用例）；
  `personal` 153 passed（含 t178 4 个用例，真库运行非 SKIP）；
  8 个 core_entity + organization_assemble_control + mcp_server 全部 ok；
  `r597a_calendar_idor_contract` 4/4；`r602_event_list_idor_contract` 3/3。
  （`shared_http --lib` 比 t131 台账的 198 多 7，为 t178 及其后任务新增用例，无失败。）

## 结果
- 9 处 `unique_id OR id` 混用收敛到同一解析器；跨列碰撞不再提权；管理员按
  `unique_id` 或 `id` 仍能正常识别。

## 遗留风险 / 未完成
- t175 矩阵外的同类副本未改（本次严格按 9 处清单）：`organization_core_entity:44`
  `CREATOR_OWNER_PREDICATE`、`organization_assemble_control/src/u2_helpers.rs:84`、
  `organization_assemble_authentication/src/lib.rs:18`、
  `message_assemble_communicate/src/lib.rs:88`、`jpush/src/lib.rs:24`、
  `personal_extend/src/avatar.rs:187`。
- `Session` 仍存 `unique_id`；bind 会话依赖 `session.person_id` 的取舍未改
  （t132 单独立项）。
- `icon`/`u2` 的歧义分支只有共享 `classify` 单测，无端点级真库用例。
