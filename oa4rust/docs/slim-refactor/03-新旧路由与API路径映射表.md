# oa4rust 大瘦身 · 新旧路由/API 路径映射表（t1 范围裁决）

## 零、目标路径规范（总则）

1. **前端**：去掉无语义的 `/app` 前缀。所有以 `/app` 开头的路由整体去掉该段；`meta`、`name`、组件与守卫语义不变。旧路径按需保留**一层** redirect 兼容，不叠加多级别名。
2. **后端**：去掉无语义的 `/api` 前缀；去掉 `/program_center` 冗余层级（crate 名泄漏到 URL），统一并入 `/program`。
3. **不改的边界**：
   - `createWebHistory('/oa4rust/')` 的 base 是部署上下文注入，**保留**。
   - 网关 `/oa4rust-api`、`/oa4rust-ws` 前缀由入口统一注入，前端 API/WS 字面量保持，**保留**。
   - 非 `/api` 系统端点（`health`、`ok`、`ws`、`write`、`signature`、`mcp`、`sse`）**保留原样**。
   - 移动端 `pages/*` 页面路径本身无 `/app`，**不改**。
4. **同步范围**：源码调用点、路由注册、测试断言（含 `backend/tests/facade_contract.rs`）、生成物（`generated_routes.rs`、`openapi`）、契约与文档须一并更新。

## 一、前端桌面端路由映射（main.ts，共 167 条 path）

**规则**：`/app/<rest>` → `/<rest>`；`/app/admin/<rest>` → `/admin/<rest>`；相对 `children` 段去掉 `/app` 语义后保持相对结构。

| 旧路径 | 新路径 | 备注 |
|---|---|---|
| `/app` (AppShell) | `/no-op` | 外壳路由父节点，去掉前缀后为根布局；子路由同步 |
| `/app/dashboard` | `/dashboard` | 工作台 |
| `/app/process` / `/app/workbench/started` | `/process` / `/workbench/started` | 审批 |
| `/app/workbench/today` | `/workbench/today` | 今日 |
| `/app/org` / `/app/org/directory` / `/app/org/person/:id` / `/app/org/accounts` | `/org` / `/org/directory` / `/org/person/:id` / `/org/accounts` | 组织 |
| `/app/im` / `/app/personal` / `/app/settings` / `/app/calendar` | `/im` / `/personal` / `/settings` / `/calendar` | 个人域 |
| `/app/content/files` / `/content/documents` / `/content/channels` / `/content/review` / `/content/detail/:id` | `/content/files` / `/content/documents` / `/content/channels` / `/content/review` / `/content/detail/:id` | 内容 |
| `/app/meeting` / `/app/attendance` / `/app/bbs` / `/app/recycle` / `/app/note` / `/app/search` | 去 `/app` 同名 | 业务域 |
| `/app/admin/*` (52 条，六组) | `/admin/*` | 管理侧全部 |
| `/app/admin/log-viewer` | `/admin/log-viewer` | 日志查看器（单入口） |
| `/app/admin/notifications` | `/admin/notifications` | 通知 |
| `/app/admin/settings` → `/app/settings` | `/admin/settings` → `/settings` | redirect 同步 |
| `/app/studio/*` → `/app/admin/*-designer` | `/studio/*` → `/admin/*-designer` | 设计器 redirect 同步 |
| 兼容别名 `log-viewer` → `/app/admin/log-viewer` | `log-viewer` → `/admin/log-viewer` | 仅一层 redirect（C9） |

> 实现提示：以 `/app` 为前缀的 167 条 path 字面量按上规则批量改写；旧路径兼容 redirect 仅保留一层，不新增多级别名。侧栏数据 `src/components/admin/adminNav.ts` 中 52 条 `/app/admin/*` 同步改为 `/admin/*`，`label` 仍与 `meta.title` 同源。

## 二、移动端映射
- `oa4rust/mobile/src/pages.json` 页面路径（`pages/*`）与 tabBar **不变**。
- 仅 `src/services/http.ts`、`src/services/index.ts` 及调用点中的 `/api/<...>` 按第三节规则改写；`setApiBase` 注入逻辑保持。
- `/api/authentication/refresh`（约 117、145 行）→ `/authentication/refresh`。

## 三、后端 API 路径映射（Rust，约 4575 条 `.route("/api/...")`）

**规则 A（通用）**：`/api/<rest>` → `/<rest>`。各 `crates/*/src/routes.rs` 中以全路径注册的 `.route(...)` 同步改写；汇聚处（相关 `lib.rs`/`router`）无 `.nest("/api")`，故为逐条改写或统一剥离，二选一但须全量一致。

**规则 B（program_center 特例）**：`/api/program_center/<rest>` → `/program/<rest>`（348 条）。与既有 3 条 `/api/program/*`（applications、appstyle/current/style、datastructure/modules/all）合并为同一命名空间，改写后为 `/program/*`。

| 旧前缀族 | 新前缀族 | 路由条数（约） |
|---|---|---|
| `/api/processplatform/*` | `/processplatform/*` | 1353 |
| `/api/organization/*` | `/organization/*` | 387 |
| `/api/program_center/*` | `/program/*`（规则 B） | 348 |
| `/api/attendance/*` | `/attendance/*` | 253 |
| `/api/query/*` | `/query/*` | 190 |
| `/api/portal/*` | `/portal/*` | 177 |
| `/api/general/*` | `/general/*` | 123 |
| `/api/person/*` | `/person/*` | 122 |
| `/api/meeting/*` | `/meeting/*` | 122 |
| `/api/queryview/*` | `/queryview/*` | 122 |
| `/api/file/*` | `/file/*` | 113 |
| `/api/message/*` | `/message/*` | 98 |
| `/api/cms/*` | `/cms/*` | 68 |
| `/api/data/*` | `/data/*` | 55 |
| `/api/document/*` | `/document/*` | 54 |
| `/api/bbs/*` | `/bbs/*` | 50 |
| `/api/unit/*` | `/unit/*` | 48 |
| `/api/authentication/*` | `/authentication/*` | 37 |
| `/api/calendar_assemble_control/*` | `/calendar_assemble_control/*` | 34 |
| `/api/appinfo/*` | `/appinfo/*` | 34 |
| `/api/correlation/*` | `/correlation/*` | 34 |
| `/api/hotpic/*` | `/hotpic/*` | 30 |
| `/api/anonymous/*` | `/anonymous/*` | 28 |
| `/api/log/*` | `/log/*` | 12（契约保护，仅改前缀） |
| `/api/console/*` | `/console/*` | 7 |
| 其余 `/api/<域>/*` | `/<域>/*` | 按规则 A 统一 |
| `/health`、`/ok`、`/ws/*`、`/write/*`、`/signature/*`、`/mcp/*`、`/sse/*` | 不变 | 非 `/api`，保留 |

**逐族示例**
| 旧 | 新 |
|---|---|
| `/api/attendance/admin/list/all` | `/attendance/admin/list/all` |
| `/api/attendance/assemble/control/attendanceappealInfo/audit` | `/attendance/assemble/control/attendanceappealInfo/audit` |
| `/api/program_center/market/install` | `/program/market/install` |
| `/api/program/applications` | `/program/applications` |
| `/api/log/list` / `/api/log/{id}` | `/log/list` / `/log/{id}` |
| `/api/console/logs/{type}` | `/console/logs/{type}` |

## 四、契约/测试同步清单
- `backend/tests/facade_contract.rs`（约 52-55 行）六变体断言：`/api/log/*` → `/log/*`；门面 `/api/audit/logs` → `/audit/logs`（如一并改前缀，须保持与 `backend/src/facade.rs` 约 44 行同源）。
- `backend/crates/mcp_server/src/generated_routes.rs`：重跑 `gen_mcp_tools.py` / `gen_openapi_paths.py`，校验 tool_name→path 映射零漂移，GENERATED_TOOL_COUNT 随之更新。
- `backend/crates/openapi/src/lib.rs`：path item 同步。
- 前端 `tests/contracts`、`adminNav.test.ts`（侧栏/路由双向校验）、E2E nav 断言：按新路径更新。
- 文档：既有 `backend/docs/audits/*` 中记录旧路径的段落按迁移结论补充说明（不篡改历史审计原文，另附迁移说明）。

## 五、验收口径
- 全量改完后：搜索 `'/api/`、`"/api/`、`/app/` 在前端路由/后端路由注册中应为 0 命中（部署注入的 `/oa4rust-api`、base `/oa4rust/` 除外）。
- 契约测试、生成物一致性守卫、mount coverage 守卫、typecheck/build、完整测试全绿。
- 本地 Docker 编译测试通过后再部署远端测试服验证。
