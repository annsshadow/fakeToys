# oa4rust 后端只读缺陷审计 round3

- 日期：2026-12-18（工作树取证时间）
- 任务：t367
- 方式：只读。先看最近 notes/audits 避免重复，再跑仓库已有的 4 个扫描器，最后深读 5 条高风险链路。
- 结论：**没有新的高置信度缺陷候选**（0 条建议派单）。下面另列 1 条低危潜在硬化点与 6 条「看过并排除」的近似项。

## 1. 已读的近期记录（避免重复）

`docs/work/oa4rust/notes` 最近 10 篇（DTO batch1–4、SLSA、e2e-live 三篇、coverage floor rationale）与
`docs/work/oa4rust/audits` 的 `2026-12-16-002-oa4rust-dto-backlog`、`2026-12-18-001-openapi-operation-conformance`、
`2026-11-21-002`（R300 全栈审计）、`2026-11-21-005`（R301 收敛）。
另外 `2026-12-18-002-entity-nullability-audit` 已经把实体列可空性 3 条不一致登记进基线。

## 2. 自动化扫描器结果（原文摘录）

| 命令 | 结果 |
|---|---|
| `python scripts/limit_scan.py` | exit 0：`SELECT 字面量 1936 条 / 145 个文件`；`分桶：aggregate=177 bounded=362 key_set=101 parent_key=65 scalar=34 single_row=837 subquery=27 unbounded=333`；`L-REST 基线态通过` |
| `python scripts/entity_nullability_audit.py` | exit 0：`不一致：A 可空列/非 Option 3，B 非空列/Option 0，缺列 0，合计 3`（全部已在 `2026-12-18-002` 入基线，不重复报） |
| `python scripts/scan_entity_column_mismatch.py` | exit 0：`total mismatches: 0` |
| `python scripts/scan_row_get_column_mismatch.py` | exit 0：若干 `NULLRISK`，逐条复查后全是误报（见 §4-5） |
| `python scripts/row_type_audit.py --check` | exit 0：`3 条基线候选，其中 3 条已定性误报` |

## 3. 深读的 5 条链路

1. **授权链**：`shared_http/src/middleware/token.rs`（auth/csrf）、`security.rs:179-199`（requires_admin）、
   `rbac.rs:483-547`（check_permission）、`oa4rust/src/lib.rs:182-198`（层顺序）。
2. **事务**：`organization_assemble_control/src/u2_org.rs:726-766`（三写原子）、
   `message_assemble_communicate/src/lib.rs:2760-2821`、`processplatform_assemble_surface/src/serialnumber.rs`、
   `processplatform_service_processing/src/lib.rs` 的 commit 点。
3. **分页/排序**：`shared_db/src/db/keyset.rs` 全文（200 行）。
4. **时间/时区**：grep `Local::now|date_naive()|Utc::now().date|with_timezone` 的 15 处。
5. **实体/序列化**：4 个扫描器 + `shared_http/src/session.rs` 的 NULL 读。

## 4. 候选清单（按格式逐条）

### R3-1（low，潜在；不建议派单，建议加一条守卫测试）

- **file:line**：`oa4rust/backend/crates/shared_http/src/middleware/security.rs:180`
- **机制**：`requires_admin` 只对 `POST | PUT | DELETE` 生效，`PATCH` 是写方法却不在其中；
  同时 `rbac.rs:491-493` 对未注册路径直接返回 `Authenticated`、不 consult `requires_admin`。
  当前全仓 **0 条 PATCH 路由**（`grep -rn '\.patch(' crates/` 无命中），所以现在**不可利用**。
  但一旦有人新增 `adm.patch(...)`，在 `Authenticated` 前缀下它会绕过 admin 判定。
- **复现/验证**：在任一 `Authenticated` 前缀的 router 里临时加一条 `patch(...)` 管理路由，
  以非 admin 会话请求：现状会进 handler；期望 403。
- **是否建议派单**：否（无现行漏洞）。建议加一条守卫测试：若路由表出现 PATCH，必须证明其 handler 自带 admin 门或扩展 `requires_admin`。

## 5. 看过并排除的近似项（不是缺陷，写明理由）

| 近似项 | file:line | 为何不算 |
|---|---|---|
| `/log` 家族读型端点无 handler 门 | `cms_assemble_control/src/lib.rs:5619-5640` | 已被 t272 修复（handler 层 `require_session`+`u2_require_admin`）；本审计复核工作树确认门在。 |
| `attendancestatisticalcycle` 在 PermissionRegistry 为 Public | `rbac.rs:307` | 它不是 `AUTH_EXEMPT_PATHS`（`security.rs` 的 destructive 测试断言 `!is_auth_exempt`），会话仍必需；且 create/delete handler 自带 `require_admin`。 |
| keyset Desc 丢 `null_flag` 会漏 NULL 行 | `shared_db/src/db/keyset.rs:137-144` | 误判：`KeyColumn::normalized()` 把 NULL 归一成同型最小值（`''` / `-infinity` / `-2147483649`），行值比较永远非 NULL；Desc 只需归一值即等价 NULLS LAST（模块文档 :16-22 写明了该推理）。 |
| `auth_person.locked` / `auth_session.created_at` 非 Option 读 | `shared_http/src/session.rs:338-346` | 误报：`locked` 实际是 `Option<bool>` + `unwrap_or(false)`；`created_at` 由 INSERT 显式写入，非空。 |
| 3 条实体列可空性不一致（`x_cms_view.app_id`、`file_file.length/reference_type`） | `cms_express/src/entities/cms_view.rs:13-14`、`file_core_entity/src/entities/file_file.rs:14,16` | 已在 `2026-12-18-002-entity-nullability-audit` 逐条记录并进基线，不重复报。 |
| `chrono::Local::now()` 写时间戳 | `file/src/lib.rs:406` 等 7 处、`processplatform_service_processing/src/lib.rs:4048` 等 | 这是 legacy 契约的「服务器本地墙钟」口径（同 `shared_db/src/error.rs:274` 的信封 date）；只有在部署 TZ 与业务时区不一致时才有偏差，属部署约束，不是可证伪的代码缺陷。 |

## 6. 限制

- 只读、没有起真库：所有判断基于源码与静态扫描器；R3-1 的复现需要临时路由 + 真库。
- 时间盒内深读的是 5 条链路；`processplatform_service_processing` 与 `cms_assemble_control` 这种万行级 crate
  没有逐行读完，未覆盖部分不能当作「已证明无缺陷」。
- 未 git add/commit/push。
