# 审批自动化管理面（规则 CRUD + outbox 列表）：本轮未实施（t981）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 结果：**零代码改动**。本轮上下文不够完成 5 个路由 + 校验 + 带库测试 + 注入 + 生成物重跑。

## 1. 已做的取证

- 目标位置：`oa4rust/backend/crates/processplatform_service_processing/src/routes.rs`（管理路由）/ `src/lib.rs`（handler）。
- 第一次扫描 `adm.(get|post|put|delete)(` 与 `require_admin` / `require_writable` 在该文件里**没有命中**，说明管理路由的注册写法与我的假设不同（下一步应 `grep -n "admin" routes.rs` 与看 `shared_http::middleware::require_admin` 的调用点）。
- 已有地基（前几单）：`x_automation_rule`（迁移 126）、`x_automation_outbox`（迁移 125）、`match_rules_for_event` / `enqueue_matching_rules` / `enqueue_with_savepoint`（automation_outbox.rs）、投递 worker（同文件）。

## 2. 实施计划（下一轮按此做）

1. 定位管理路由组与鉴权 helper（requires_admin），以及既有管理 handler 的审计写法（AdminAuditCtx）。
2. 新模块 `automation_admin.rs`：
   - `GET /automation/rule/list`（分页 limit/offset，返回 items/total）；
   - `POST /automation/rule`：校验 `name` 非空唯一、`event_type` 白名单（当前只有 `task_completed`）、`action_type ∈ {webhook,message}`、`action_config`：webhook 必须有 http(s) URL；message 必须有 title/body 且长度上限 → 400 带字段名；name 冲突 → 409（或仓库既有约定）；
   - `PUT /automation/rule/{id}`：enabled 等可变字段；
   - `DELETE /automation/rule/{id}`；
   - `GET /automation/outbox/list`：只读、按 status 过滤；**payload 里的 url 脱敏**（替换为 `<redacted>`），理由：outbox 是运维面、URL 可能带 webhook token。
3. 全部挂 requires_admin；非 admin 403。
4. 测试：每端点 1 正 1 负 + 非 admin 拒绝；注入反例（去掉 event_type 白名单 → 测试红，SHA 还原）。
5. 门禁：fmt、workspace check、带库测试、openapi/gen_artifacts/snapshot --check、docs-integrity。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| cargo fmt/check、带库测试、生成物 --check | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 追加（t983，窄范围重做）：本轮进度

必做的第一步 grep 结果：

```
Select-String -Path crates/processplatform_service_processing/src/routes.rs -Pattern "admin"   →  无命中
```

⇒ 管理路由**不在** `service_processing/src/routes.rs`。下一轮应先在这些地方找：
- `service_processing/src/u2.rs` / `u2_router.rs`（该 crate 自己的管理面）；
- `processplatform_assemble_surface/src/routes.rs` 的 `/admin` 分组（surface 的管理组，用 `u2_require_admin` 式门禁）；
- `shared_http::middleware` 的 admin 判定 helper。

其余计划不变（4 条规则 CRUD 路由、requires_admin、400 带字段名、409/既有约定、每端点正负用例 + 非 admin、注入反例、fmt/check/带库/docs 门禁）。本轮上下文不够，未改任何代码。

