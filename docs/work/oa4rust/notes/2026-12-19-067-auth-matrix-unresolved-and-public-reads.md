# 鉴权矩阵遗留：未解析 handler 归类 + 27 条公开读逐条核对（t593）

- 日期：2026-12-20
- 承接：`docs/work/oa4rust/notes/2026-12-19-066-auth-closure-matrix-real-routes.md`（t588）
- 范围：`shared_http/src/middleware/security.rs`（只加了一段限制注释 + 保留清单），本 note。

## 1. 方法

脚本（只读，未入库）解析真实路由表 `mcp_server/src/generated_routes.rs`（3297 条），handler 体按大括号配对，门判定 = 中间件模型（全局 auth + `requires_admin` + 自服务豁免）∪ handler 内显式 gate（`u4_require_*` / `require_admin*` / `is_admin` / `require_owner` / `u4_work_read_access` / `opt_session` / `authorize` / `check_permission` / `person_can_*` / 签名含 Session），调用闭包最多 2 跳。

汇总：admin 1799、auth(handler) 390、auth(middleware) 1080、public 27（+1 条 POST 公开读）。

## 2. 190 条未解析 handler 的归类

「未解析」= 该 handler 名在非测试源码里没有 `fn <name>`（闭包/宏生成/重导出）。按所在宏模板分组（模板 gate 用同一套门判据扫宏体）：

| 文件 | 宏 | 模板 gate | handler 数 | 处置 |
|---|---|---|---|---|
| cms_assemble_control/src/lib.rs | `appdict_depth_family` | 无显式 | 54 | 宏生成；模板无显式门，但路由非豁免 → 全局会话门；归属/权限无法静态确定 → **白名单** |
| cms_assemble_control/src/lib.rs | `data_path_write_handlers` | 无显式 | 40 | 同上（/data/document 写路径） |
| cms_assemble_control/src/lib.rs | （宏外/无宏） | ? | 34 | `closure`、`group_list_*` 等；多数是闭包或未能定位；**白名单** |
| 其它 cms/parity 生成文件 | - | - | 33 | 命中落在 `generated_tests.rs`（测试文件）→ **不算产品 handler** |
| cms_assemble_control/src/lib.rs | `data_path_read_handler` | auth | 7 | 宏模板含会话/归属 gate ✓ |
| cms_assemble_control/src/lib.rs | `u3_permission_save_handler` | 无显式 | 6 | **白名单**（权限管理写，需人工看） |
| empower/src/router.rs | （重导出） | ? | 4 | `pub use`；定义在 empower crate 深处/宏 → **白名单** |
| endpoints_group2.rs / endpoints_person2.rs | `group_tree_endpoint` / `person_tree_endpoint` / `person_unit_endpoint` | 无显式 | 12 | 组织树查询（POST 读），非豁免 → 全局会话门；**白名单** |

**白名单理由（统一）**：handler 体由 `macro_rules!` 在编译期展开或经重导出，词法层拿不到展开后的函数体；中间件层已保证「非豁免路径必须登录」，但 handler 内的行级归属/权限无法用静态脚本证明。**没有一条被判定为「无任何收口」**（它们都受全局会话门）。

## 3. 27 条公开读逐条核对（全部，不是抽检）

- 25 条：handler 只读（只有 SELECT），前缀注释理由成立（登录/验证码/第三方回调/分享落地/公开配置/组织只读项等）。
- `GET /processplatform/assemble/surface/application/list/complex/manage/{person}` → `application_list_complex_manage_person`（application.rs:47-84）：
  **含写**（`UPDATE PP_E_APPLICATION SET "xupdateTime" = NOW() WHERE xid = $1`），但函数首行是 `require_admin_opt(...)`（:55）→ 公开前缀下由 handler 收 admin，**不是匿名写漏洞**。属「GET 带写」的设计异味，记 M。
- `GET /person/nick/name/{flag}` → `person_nick_name_flag`（endpoints.rs:326+）：`.insert(` 是 `serde_json::Map::insert`（内存），handler 只有 SELECT → 只读，**误报**。
- 3 条闭包路由（application/list 的 closure 形态）：闭包体直接调同名真实函数（`application_list_key_key` 等），归为只读。

结论：**没有发现新的匿名写入口**。

## 4. 限制（已写进测试注释）

- handler 内的门靠源码启发式（正则 + 最多 2 跳调用闭包），**不是**类型检查的完整调用图；
- 宏生成的 handler 体不可静态枚举（白名单见 §2）；
- 「有意公开」的证明来自前缀注释 + handler 只读语义，不是运行时鉴权实测。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check -p shared_http --all-targets` | 0 |
| `cargo +1.100.1 clippy -p shared_http --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | **1**：唯一 diff 在 `crates/file_assemble_control/tests/office_preview_keys.rs`（并发任务的在途改动，不是本单文件）；本单文件已 fmt |
| `cargo +1.100.1 test -p shared_http` | 193 passed / 2 failed（`session::tests::t210_null_*` 带库用例，无 DATABASE_URL） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
