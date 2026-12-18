# e2e-live 业务种子（P1-5）：本轮做到哪、403 查到哪

- 日期：2026-12-19（工作树取证时间 2026-12-18）
- 任务：t345（承接 t313 的 skip 定性）
- 改动面：`.github/workflows/oa4rust-web.yml`（e2e-live job 的 seed 步骤之后新增一步）+ 本文件

## 1. 已落的种子（部门 + 名册）

新增步骤 `Seed E2E organization data（幂等；部门 + 名册）`：

```sql
INSERT INTO x_org_unit (id, name, parent_id, level, sort, creator)
VALUES ('e2e-unit', 'E2E 测试部门', NULL, 0, 0, 'e2e-admin')
ON CONFLICT (id) DO NOTHING;
INSERT INTO x_org_person (id, name, unit_id, creator, person)
SELECT 'e2e-person-' || g, 'E2E 测试成员 ' || g, 'e2e-unit', 'e2e-admin', 'e2e-person'
  FROM generate_series(1, 3) g
ON CONFLICT (id) DO NOTHING;
```

- schema 依据（只读 migrations）：`022_create_org_assemble_tables.sql` 的 `x_org_unit` / `x_org_person`。
- 这两条 SQL **在 t313 的一轮一次性 PG 上真实执行过**：`INSERT 0 1`（unit）与 `INSERT 0 1`（person），随后用例越过了 `live-gui-expanded.spec.ts:165`（无部门）与 `:169`（无名册）两条 skip。
- **未验证**：workflow 本身没有在本机执行（没有 Actions 环境）。幂等性靠 `ON CONFLICT (id) DO NOTHING`。

## 2. 403 查到哪一层（未定案）

现象（t313 实测）：选中部门后，人员列表区域显示 403「没有权限执行该操作」，`org-person-list` 不渲染。

已核实的代码路径：

| 层 | 位置 | 结论 |
|---|---|---|
| 路由 | `organization_assemble_control/src/u2_router.rs:64` | `POST /organization/assemble/control/person/list/filter/{page}/size/{size}` |
| handler | `u2_person.rs:939-950` | 只做 `require_session_opt`（无会话是 401）+ 归属收窄 `owner_scope("creator", actor)`；handler 自己不产生 403 |
| 写方法门 | `shared_http/src/middleware/security.rs:179-199` | POST 命中 `ADMIN_WRITE_PREFIXES` 时要求 admin |
| 角色判定 | `shared_http/src/middleware/rbac.rs:76-96` | `is_admin`：该 person 的某个角色 `name='admin'`、`deleted_at IS NULL`、`disable=false` |

- 播种的 `e2e-role` 就是 `name='admin', disable=false`（`oa4rust-web.yml` 的 Seed 步骤），所以**RBAC 这一层应当放行**。
- 剩下最可能是 Origin/CSRF 那道门（CORS 白名单来自 `APP_PUBLIC_ORIGIN`，`security.rs:30-66`）；`e2e/LIVE_E2E_ENVIRONMENT.md:113` 记录过同一现象（403 `ExceptionAccessDenied`，当时靠代理层规范化 Origin 解决）。
- **未定案**：没有再起一轮实例抓响应体确认是哪道中间件返回的 403。

### 2.1 本轮追加的代码证据（attempt 3）

- `shared_db/src/error.rs:200`：`AppError::Forbidden => (StatusCode::FORBIDDEN, "ExceptionAccessDenied")`。
  也就是说观测到的 `403 ExceptionAccessDenied` 是**任何** `AppError::Forbidden` 的通用映射，
  它本身**不能**区分是 RBAC（`rbac.rs` 的 `PermissionLevel::Forbidden`）还是别的中间件。
  要定案必须抓响应体/日志的调用点，或逐道中间件注入。
- 仍待定：`is_admin`（`rbac.rs:76-96`）对播种的 `e2e-role`（name=admin、未删、未停用）本应返回 true，
  所以「RBAC 拒绝」与现有代码推理矛盾；这个矛盾没有在实例上验证，不作结论。

## 3. 未完成

### 2.2 定案（t347）：403 来自 CSRF 门的 Origin 不匹配，不是 RBAC

在真实实例上抓到证据，结论如下。

**实例搭建**（Linux 容器 + 一次性 PG）：

- `postgres:16-alpine` 起空库，`MIGRATIONS_DIR=.../migrations ./target-linux/debug/oa4rust --migrate-only`
  → `migrations: 122 applied`，385 张表；
- 播种管理员：`auth_person('t347-admin')` + `auth_role(name='admin')` + `auth_person_role`；
- 后端：`rust:1.100-bookworm` 里跑预构建二进制，`OA4RUST_BIND_ADDR=127.0.0.1:3005`，
  `DATABASE_URL` 指向该 PG；登录 `POST /organization/assemble/authentication/authentication`
  得到 `oa4rust_session` cookie（响应 `role_list: ["admin"]`）。

**复现矩阵**（同一个会话、同一个 POST `/organization/assemble/control/person/list/filter/1/size/20`，
`APP_PUBLIC_ORIGIN` 未设置，即开发默认 `http://localhost:3000`）：

| # | 认证方式 | Origin | 状态 |
|---|---|---|---|
| A | Cookie（浏览器行为） | `http://127.0.0.1:5173`（playwright BASE_URL 的源） | **403** |
| B | Cookie | `http://localhost:3000`（默认 public_origin） | 200 |
| C | `Authorization: Bearer <同一 token>` | `http://127.0.0.1:5173` | 200 |
| D | Cookie | 无 Origin | **403** |

403 响应体（A/D）：

```json
{"count":0,"date":"2026-12-18 08:22:11","message":"forbidden","position":0,
 "prompt":"com.x.base.core.project.exception.ExceptionAccessDenied","size":-1,"spent":0,"type":"error"}
```

**判定：`shared_http/src/middleware/token.rs:65-115` 的 `csrf_middleware`。**

- C 证明：同一 token 换成 Bearer 就放行 —— 该门只作用于 Cookie 认证的写请求；
- B 证明：同一请求只换 Origin 就放行 —— 拒绝判据是 Origin；
- D 证明：缺 Origin 也拒 —— 与 `matches == false` 的分支一致；
- A 与 B 的差异正是 `Origin != APP_PUBLIC_ORIGIN`。

**不是 RBAC**：B 在同一会话下返回 200，说明该会话在 RBAC 层是放行的；若 RBAC 拒绝，B 也会 403。
**不是 handler**：handler 只做会话与归属收窄，不产生 403。
**不是 CORS**：tower-http 的 CorsLayer 对非预检请求只加/不加响应头，不改状态码；B 的 200 来自同一路由。

**修复**：`oa4rust-web.yml` 的 e2e-live「Start backend」步骤加
`APP_PUBLIC_ORIGIN: http://127.0.0.1:5173`（真实浏览器源，不放宽成 `*`）。

**修复后矩阵**（同实例，重启后端带该变量）：

| # | 认证方式 | Origin | 状态 |
|---|---|---|---|
| A | Cookie | `http://127.0.0.1:5173` | **200** |
| B | Cookie | `http://localhost:3000` | 403 |
| D | Cookie | 无 Origin | 403 |

A/B 正好反转，进一步证明判据就是 Origin 与 public_origin 的相等关系。

**残留/说明**：本结论来自本地容器实例 + 预构建二进制，没有在 GitHub Actions 上实跑 e2e-live；
生产同源部署不存在该问题（Origin == public_origin）。`shared_db/src/error.rs:200` 的通用 403 映射
仍会让响应体无法区分拒绝层，本节的区分靠的是上面的行为矩阵。

- **待审批任务 / 待审文档种子**：未做。需要先读任务与文档两张业务表的真实 schema 与「待办 / 待审」状态的判定条件，本轮没有完成。
- **权限**：403 未闭合（见 §2），因此即使补了组织数据，通讯录用例仍不能转绿。

## 4. 后续（建议单独派单）

1. 带响应体与 `RUST_LOG` 的本地实跑，确认 403 是 Origin/CSRF 还是别的中间件；若是 Origin，在 e2e 环境里把 `APP_PUBLIC_ORIGIN` 配成 `http://127.0.0.1:5173` 或让代理规范化。
2. 读 task / document 表的 schema 与状态机，补 1 条待办 + 1 条待审文档（幂等、测试标记前缀）。
3. 在 e2e-live 里实跑一次 `live-gui-expanded.spec.ts`，记录 passed/skipped/failed。
