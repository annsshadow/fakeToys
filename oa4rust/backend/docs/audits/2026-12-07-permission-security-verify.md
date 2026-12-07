# 验收第7条 独立权限与安全验证报告

- 日期：2026-12-07
- 执行人：audit-guard（第三方独立审计）
- 性质：只读核验 + 成稿；未改任何业务代码、未提交 git
- 验证对象：验收汇总第7条 —— 管理/审核/文件分享服务端权限校验、catch-all 不误跳登录、日志只读零写端点
- 方法：全仓源码检索（ops_grep / ops_read_files），逐项定位 file:line，区分「前端仅 roles 判断」与「后端强制校验」

## 结论速览

| 子项 | 判定 | 一句话说明 |
|---|---|---|
| ① catch-all 不误跳登录 | 部分达成（体验风险，非安全放行） | 未登录未知路由跳登录=预期；已登录用户访问未知路由会被送登录页=误跳体验问题；契约冻结不得改 |
| ② 服务端权限校验 | 基本达成，存在覆盖缺口（风险 R1/R2） | 审核/管理/分享均有后端强制校验；但中间件 admin 写前缀仅组织类 7 条，cms/file/share 依赖 handler 层 u2_require_admin / require_owner 兜底 |
| ③ 日志只读家族零写端点 | 达成 | 6 条 GET + 3 条既有 POST 过滤（既有发现，未扩大）；无新增写端点；x_cms_log 唯一写入为服务端内部 INSERT |

---

## 一、catch-all 路由不误跳登录

### 证据

- `oa4rust/frontend/apps/desktop/src/main.ts:695` —— `{ path: '/:pathMatch(.*)*', redirect: '/login' }`：catch-all 唯一动作是重定向到登录页，且**自身不携带 meta**（`requiresAuth` 未设置）。
- `oa4rust/frontend/apps/desktop/src/main.ts:38` —— `{ path: '/login', name: 'Login', ..., meta: { requiresAuth: false } }`：登录路由明确免认证。
- `oa4rust/frontend/apps/desktop/src/main.ts:43` —— 受保护业务路由 `meta.requiresAuth: true`。
- `oa4rust/frontend/apps/desktop/src/main.ts:693` —— OAuth 回调 `meta.requiresAuth: false`。
- `oa4rust/frontend/apps/desktop/src/main.ts:699-714` —— 全局守卫：

```ts
router.beforeEach(async (to) => {
  if (to.meta.requiresAuth !== false) {                                   // :700
    const session = useSession()
    await session.init()
    if (!session.isAuthenticated && to.name !== 'Login' && !to.path.startsWith('/oauth')) {
      return { name: 'Login', query: { redirect: to.fullPath } }          // :704
    }
    // 管理区仅向明确拥有 admin 角色的登录用户开放（后端 auth_role.name='admin'）。
    // fail-safe：... 未明确授权者回工作台，不硬拒为登录页。               // :706-707
    if (to.path.startsWith('/app/admin')) {                                // :708
      const roles = session.state.user?.roles ?? []
      const isAdmin = roles.some((role) => role.toLowerCase() === 'admin')
      if (!isAdmin) return { name: 'Dashboard' }                           // :711
    }
  }
})
```

### 分析

1. vue-router 在导航解析阶段先处理 redirect：未知路径命中 catch-all（:695）后被重写为 `/login`（name=Login，meta.requiresAuth:false），守卫（:700）对该 `to` 直接放行，不会二次拦截。
2. **未登录用户**访问未知路由 → 落到登录页：这是预期行为（匿名侧需登录），且守卫 :703-704 对未认证的受保护路由同样带 `redirect` query 跳登录。
3. **已登录用户**访问未知路由 → catch-all 仍送 `/login`，登录页 meta.requiresAuth:false 放行 → **已登录用户被送到登录页**，属误跳（404 体验缺失）。注意：这只发生在「不存在/手输错误 URL」，已登录的**已知业务路由**不会误跳。
4. fail-safe 正确：管理区非 admin 被送 `Dashboard`（:711）而非登录页（:707 注释明确），不存在「权限不足被误判为掉登录」的路径。

### 契约冻结（不得软化）

- `oa4rust/frontend/apps/desktop/src/main.test.ts:242-243` 锁定 `"path: '/:pathMatch(.*)*'"` 与 `"redirect: '/login'"`。
- `oa4rust/frontend/apps/desktop/src/pcIa.uxFlow.contract.test.ts:56` 锁定整串 `{ path: '/:pathMatch(.*)*', redirect: '/login' }`。

### 判定

部分达成：不存在「正常已知路由误跳登录」的安全放行；但已登录用户访问未知路由会被送登录页，属体验风险（R3）。因契约冻结，本轮只记录不改码。

---

## 二、服务端权限校验（区分前端 roles 判断 vs 后端强制校验）

### 2.1 全局中间件层（后端强制，统一入口）

- `oa4rust/backend/src/lib.rs:217-239`：顶层 Router 统一挂载 `authorize_middleware`(:220) → `auth_middleware`(:224) → `csrf_middleware`(:228) → `rate_limit_middleware`(:232) → cors(:234) → security_headers(:238)。所有业务路由（含管理/审核/文件/分享/日志）都经过认证 + 授权 + CSRF + 限流四层。
- `oa4rust/backend/src/main.rs:305-325`：MCP `/mcp` 子路由同样挂 `authorize_middleware`(:310)/`auth_middleware`(:314)/`csrf_middleware`(:318)/`rate_limit_middleware`(:322)。
- `oa4rust/backend/crates/shared/src/middleware/rbac.rs:602-637`：`authorize_middleware` 无 Session → 401(:619-621)，`check_permission` 判 `Forbidden` → 403(:632-635)，其余放行(:625-631)。
- `oa4rust/backend/crates/shared/src/middleware/token.rs:135-181`：`auth_middleware` 双锁（豁免 ∧ 注册表 Public 才早退 :149-155），无凭据 401(:157-163)，会话校验失败 401(:174-180)。
- `oa4rust/backend/crates/shared/src/middleware/token.rs:65-115`：`csrf_middleware` 对 POST/PUT/PATCH/DELETE + Cookie 认证校验 Origin，不匹配 403。

### 2.2 前端 roles 判断（非安全边界）

- `oa4rust/frontend/apps/desktop/src/main.ts:708-711`：管理区仅用 `session.state.user?.roles` 判断 admin，非 admin 回 Dashboard。这是**UI 层可用性控制，不是安全边界**——真正的拒绝必须在后端。

### 2.3 后端 handler 层强制校验（审核 / 管理 / 分享）

**审核（服务端强制 admin）**：
- `oa4rust/backend/crates/attendance/src/lib.rs:514` `pub async fn audit_appeal`，:516 注入 `Extension<Session>`，:519-524：
  `if !is_admin(&pool.0, &session.person_unique).await && !is_attendance_admin(&pool, &session.person_unique).await? { return Err(AppError::Forbidden); }`
  注释 :519 明确记录「此前任何登录人可批任意申诉」已修复——真实的服务端审核权限校验。
- `oa4rust/backend/crates/attendance_assemble_control/src/lib.rs:716` `attendanceappealInfo_audit` 为对应 assemble 层入口。

**管理（服务端强制 admin）**：
- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:8602-8608` 定义 `u2_require_admin`（`is_admin` 否则 `Forbidden`），调用点密集：:196/:1005/:1023/:1040/:1057/:1075/:1092/:1109/:1127/:1144/:1161/:1179/:1196/:1213/:1231/:1248/:1743/:3461/:3480/:3815/:5928/:6193/:6327/:6353/:6638/:7502/:7592/:7755/:9095/:9930/:10248/:10425/:10448/:10919/:11002/:11091/:11138/:11181/:11259 等 38+ 处。
- `oa4rust/backend/crates/file_assemble_control/src/lib.rs:4631-4637` 同构 `u2_require_admin`。
- 组织类写操作在中间件层也有 admin 门禁：`oa4rust/backend/crates/shared/src/middleware/constants.rs:469-481` `ADMIN_WRITE_PREFIXES = [/api/person, /api/unit, /api/role, /api/group, /api/organization/person, /api/organization/group, /api/organization/assemble/personal]`；`security.rs:175-197` `requires_admin()` 仅对 POST/PUT/DELETE 命中上述前缀才 true（含自服务改密/头像例外）。

**文件与分享（服务端强制 owner / session）**：
- 删除文件：`oa4rust/backend/crates/file_assemble_control/src/lib.rs:5030` `u2_file_delete_by_id` → :5047 `require_owner(&pool, &session, &owner)`（先查 FILE_FILE.person 再校验归属）。
- 按引用批量删除：:5062 → :5067 `u2_require_admin`（manager-only）。
- 创建分享：:5305 `u2_share_create` → :5307 强制 `Extension<Session>`，:5334-5344 必填校验（fileId/shareType/password），:5350-5352 以 `session.person_unique` 限定 FILE_SHARE.person，:5385-5387 写入归属当前会话用户——服务端 own-scope，非任意越权。
- 删除分享：:5422 → :5435-5436 `require_owner`；屏蔽分享：:5452 → :5465-5466 `require_owner`。
- 保存到我的文件夹：:5524 `u2_share_save_to_folder` → :5533 `require_session`（无会话 401）+ :5535-5544 校验 shareId/fileId 有效对。
- 审核/管理/分享三个业务面均确认为**后端强制校验**，不是前端 roles 判断。

### 2.4 覆盖缺口（风险，不改码）

- **R1（中）** 中间件层 admin 写前缀只覆盖组织类 7 条（`constants.rs:469-481`）；`/api/cms`, `/api/file`, `/api/share`, `/api/program_center` 等写路径在 `ADMIN_WRITE_DEPRECATED_PREFIXES`（`constants.rs:452-467`，已 deprecated）中，**中间件层只要求 Authenticated**。这些路径的 admin 保护依赖各 handler 主动调用 `u2_require_admin` / `require_owner`。目前 cms(:8602 + 38 处) / file(:4631) 确有覆盖，但这是「约定式兜底」而非「中间件强制」——任一新增写 handler 漏加即成为「任何登录用户可写」的缺口。`rbac.rs:515-517` 的 `let Some(level) = permission else { return Authenticated }` 未命中早退也不 consult `requires_admin`，进一步说明注册表路径需显式登记。
- **R2（低）** `get` 动词别名写族（`mockdeletetoget`）：`oa4rust/backend/crates/cms_assemble_control/src/security_gate_tests.rs:173-178` 明确记录「csrf_middleware 与 requires_admin 两道中间件只看方法 ⇒ GET 一律放行，这一族是全仓最危险的写面」，现已按 owner/admin/派生三档用 `soft_delete_after_gate` 收口（:180-199）；`processplatform_assemble_surface/src/lib.rs:1397` 等多处同类注释。属已识别并修复的既有面，但 GET 写别名天然绕过方法型门禁，后续新增需持续走 `U2Gate` 收口。

### 判定

基本达成：审核/管理/文件分享三个面均有真实服务端强制校验（session / owner / admin / Forbidden），前端 roles 判断仅作 UI 控制。但中间件 admin 前缀覆盖不完整（R1）与 GET 写别名风险（R2）如实记为风险，本轮不改码。

---

## 三、日志只读家族零写端点

### 证据

- `oa4rust/backend/crates/cms_assemble_control/src/routes.rs:462-467`：6 条日志路由全部 GET：`/api/log/list`(:462)、`/list/app/{appId}`(:463)、`/list/category/{categoryId}`(:464)、`/list/document/{documentId}`(:465)、`/list/level/{operationLevel}`(:466)、`/api/log/{id}`(:467)。
- `oa4rust/backend/crates/cms_assemble_control/src/routes.rs:696-698`：3 条既有 POST 过滤端点 `/api/log/filter/list/{id}/next|prev/{count}`、`/api/log/list/filter/{page}/size/{size}` —— **既有发现**（写门禁矩阵标 R7-已认证无门禁，函数体全表假分页），本轮核验确认**未扩大**，不计入新增写端点。
- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:6112-6118`：`// /api/log/list ... 查真实表 x_cms_log，运行时由 document 操作日志写入，只读家族，不加写端点`；`log_list` 调 `list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[])`。
- 全 backend grep `INSERT/DELETE/UPDATE x_cms_log`：唯一命中 `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:11708` `INSERT INTO x_cms_log (id, doc_id, person_id, operation_level, operation_type, operation_detail)` —— 服务端发布通知内部写入，**不是外部 API 端点**。
- `oa4rust/backend/src/facade.rs:13`：注释「绝不新增任何写端点；绝不新增 x_cms_log 写入路径；/api/log/list 六变体与…保留」；:42-44 `/api/audit/logs` 复用 `get(cms_assemble_control::log_list)`（只读门面）。
- `oa4rust/backend/tests/facade_contract.rs:36-47` `facade_has_no_write_endpoints`：断言 facade 只含 `routing::get`，禁 `post/put/delete/patch`，并禁 `insert/delete x_cms_log`（:44-45）。
- `oa4rust/backend/tests/facade_contract.rs:49-68` `legacy_log_and_console_endpoints_are_not_deleted`：锁定 `/api/log/list` 六变体 + `/api/log/{id}` 字面（:52-61，注明「第三方审计只读家族」）与 `/api/console/logs/{type}`(:63-66) 零删除。
- `oa4rust/backend/crates/openapi/src/lib.rs:9797-9864`、`mcp_server/src/generated_routes.rs:5747-5787` 为同一批 GET 的镜像；:12464-12494 / :7187-7203 为 3 条既有 POST 的镜像，无额外写路由。

### 判定

达成：日志家族对外仅 6 GET + 3 条既有 POST 过滤（既有发现未扩大），无新增写端点；x_cms_log 唯一写入为服务端内部 INSERT；只读门面与零删除由契约测试冻结。

---

## 四、风险清单（仅记录，不改码）

| 编号 | 严重度 | 问题 | 证据 | 建议（后续迭代） |
|---|---|---|---|---|
| R1 | 中 | 中间件 admin 写前缀仅组织类 7 条；/api/cms /api/file /api/share /api/program_center 仅 Authenticated，admin 靠 handler 约定式兜底 | constants.rs:452-481；rbac.rs:515-517 | 逐 handler 审计 u2_require_admin 覆盖；评估将写前缀登记入注册表（注意兼容公共读端点） |
| R2 | 低 | GET 动词别名写族天然绕过方法型 csrf/requires_admin | cms_assemble_control/src/security_gate_tests.rs:173-199 | 新增 GET 写别名必须走 U2Gate 三态收口 |
| R3 | 低 | 已登录用户访问未知路由被 catch-all 送登录页（404 体验缺失） | main.ts:695, :699-714 | 契约冻结下先记录；后续迭代评估登录态改 404/Dashboard（需同步改 2 处契约） |
| R4 | 提示 | 3 条日志过滤 POST 为既有写门禁发现，函数体全表假分页 | routes.rs:696-698 | 属 t32 日志查询性能/门禁既有发现，本轮未扩大 |

## 五、验收第7条最终判定

**部分达成（Partial）**，拆解如下：

- catch-all 不误跳登录：**部分达成** —— 无「正常已知路由误跳」安全放行；已登录用户未知路由被送登录页为体验风险 R3。
- 服务端权限校验：**基本达成** —— 管理/审核/文件分享均有后端强制 session/owner/admin 校验（非前端 roles 判断）；中间件 admin 前缀覆盖不完整（R1）与 GET 写别名（R2）如实记录为风险，本轮不改码。
- 日志只读零写端点：**达成** —— 对外零新增写端点，x_cms_log 仅服务端内部写，既有 3 条 POST 过滤未扩大，契约冻结零删除。

建议：第7条可按「部分达成、风险已登记」收口进入交付；R1 的 handler 覆盖审计与 R3 的登录态 404 属于后续迭代优化项，不构成本轮阻断。
