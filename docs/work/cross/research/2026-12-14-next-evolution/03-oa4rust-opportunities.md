# OA4Rust · 下一步最值得进化什么

- 日期：2026-12-14
- 性质：只读代码审计（未跑全量测试、未构建），证据来自仓库源码、配置、测试与既有报告
- 范围：`oa4rust/`（backend Rust/axum workspace、frontend Vue3 桌面端、mobile uni-app、e2e、CI），对照 `docs/work/oa4rust/` 的 plans/audits/notes
- 口径修正：任务描述里的「97 个 crate」实际是 **89 个 crate 目录 / 71 个 workspace 成员 / 18 个空壳目录**（`oa4rust/backend/Cargo.toml` 的 members 71 条）；`oa4rust/README.md:7` 仍写「96 crates」，已失真
- 规模实测：后端 71 个 crate 共 403,195 行 Rust；前端 `oa4rust/frontend` 436 个测试文件；移动端 17 页；桌面 34 条路由 / 30 个视图

## 证据等级

| 级别 | 含义 |
|---|---|
| 实读 | 直接读源码/配置/测试并引用行号 |
| 文档 | 仓库文档或既有审计的自述，未逐条复核 |
| 推断 | 由结构推出、没有实测（文中标明） |

---

## 一、架构

**现状总评**：依赖图是干净的分层（143 条边、无环），但「分层」只有两层：`shared` 之下全员平铺。71 个 crate 的切分更像把 legacy Java 模块名逐个搬过来，而不是按运行时边界切；真正承担基础设施的 `shared` 成了单点，最大的业务文件成了无法审阅的黑洞。

### 1. `shared` 是事实上的单点上帝 crate：65/71 依赖它，会话、DB、中间件、迁移、测试替身全在里面

- **证据**：`oa4rust/backend/crates/shared/Cargo.toml`（被 65 个 crate 以 `shared = { path = "../shared" }` 引用，全图 143 条边中 65 条指向它）；`oa4rust/backend/crates/shared/src/lib.rs:26`（`pub mod mock_client;`）与 `:34`（`pub mod testing;`）——两者都不是 `cfg(test)`，测试替身随生产二进制发布；`oa4rust/backend/crates/shared/src/session.rs:35`（`SessionManager` 同时持有内存会话表、可选 DB 池、负缓存、人员状态缓存）；`shared` 共 15,118 行 / 33 文件，其中 `session.rs` 1,300、`db/rewriter.rs` 1,175、`db/mod.rs` 1,160、`middleware/security.rs` 1,115、`middleware/rbac.rs` 953。
- **现状与问题**：任何 `shared` 改动都会让几乎所有 crate 重编译；`shared` 同时承担 HTTP 响应/错误、会话、鉴权、限流、存储、迁移、SQL 方言、进程定义、指标、测试工具十几种职责，没有内部边界。为 mock 引入的 `trait RowGet` / `trait ControlClient` / `trait ControlPool` 只在 `shared` 自身和 `file_assemble_control` 使用（`file_assemble_control/src/lib.rs` 10 处、`src/tests.rs` 28 处），却让整个 workspace 的生产库带上 dyn 抽象。
- **建议动作**：先做「可逆拆分」：在 `shared` 内部按 `http`（response/error/middleware）、`db`（pool/migrate/crud/dialect）、`auth`（session/rbac/token）、`testkit`（testing/mock_client，改 `#[cfg(any(test, feature = "testkit"))]`）划模块，用 `pub use` 保持旧路径不破；再逐个 crate 迁移 import；最后把 `shared` 缩成 re-export 壳并移除依赖。每步用 `cargo tree` + 依赖方向测试兜底。
- **预期收益**：缩短增量编译时间（65 个依赖者受益）、让安全边界可审、把测试替身移出生产产物；长期能让不同域按需依赖，而不是全员依赖全部基础设施。
- **成本与风险**：触及几乎每个 crate 的 import；重导出期两套路径并存，容易出现循环依赖或重复实现；需要严格的「禁止 `shared::testkit` 进入生产」检查。
- **与现有计划是否重叠**：部分。master plan（`docs/work/oa4rust/plans/2026-12-09-001-…`）是行为/生命周期闭环，未把 crate 拓扑作为目标；三端路线图关注前端与流程，不含此项。
- **优先级初判**：A

### 2. 业务代码集中在无法审阅的巨型文件里，且全链路用无类型 JSON

- **证据**：`oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs` 27,901 行；`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 12,579 行；`oa4rust/backend/crates/attendance_assemble_control/src/lib.rs` 9,545 行；`oa4rust/backend/crates/file_assemble_control/src/lib.rs` 5,881 行；全 workspace 有 562 处 `Json<Value>` 签名、7,562 处 `serde_json::Value`；`processplatform_assemble_surface/src/lib.rs:16294` 的 `u2_task_list_row` 是手写 23 字段映射（修好的字段吞噬当初就出在这里）。
- **现状与问题**：一个 `lib.rs` 同时放路由、handler、SQL、DTO 映射和测试辅助；`Value` 边界让字段名、可空性、类型都没有编译期约束，只能靠运行时测试和人工映射发现。字段吞噬不是一次事故，而是这种结构的必然产物。巨型文件也让 review、grep、合并冲突成本极高。
- **建议动作**：按子域拆模块（如 `processplatform/…/task.rs`、`work.rs`、`workcompleted.rs`），先做纯移动（`git mv` + `mod` + `pub use`）保证零行为变化；对产品面 Top 20 端点引入 `#[derive(Serialize)]` 的响应结构体，保留 legacy 形状作为兼容层；给 `Value` 边界加「字段清单快照」契约测试（对真实 SELECT 列做断言，而不是对源码文本）。
- **预期收益**：可审阅性、可安全重构、字段错误在编译期而非用户界面暴露；review 粒度从「28K 行文件」降到「500 行模块」。
- **成本与风险**：拆分期间的路径漂移会打断大量测试；typed DTO 与 legacy 形状必须逐字段对齐，前端字段名是外部契约，不能顺手改名。
- **与现有计划是否重叠**：部分。IA note（`docs/work/oa4rust/notes/2026-12-07-001-…`）只点了字段吞噬的受害面，字段映射已在 R47 修复；模块拆分未见计划。
- **优先级初判**：A

### 3. 拓扑叙事与运行现实不符：71 个 crate、一个二进制、零 feature 开关、18 个空壳目录

- **证据**：`oa4rust/README.md:7`「96 crates」；`oa4rust/backend/crates/` 下 89 个目录，18 个没有 `Cargo.toml`（`bbs`、`bbs_assemble_control`、`bbs_core_entity`、`console`、`meeting`、`meeting_assemble_control`、`meeting_core_entity`、`portal`、`portal_assemble_designer`、`portal_core_entity`、`process_designer`、`processplatform_assemble_bam`、`processplatform_assemble_designer`、`program_center`、`program_init`、`query_assemble_designer`、`query_assemble_surface`、`query_core_express`）；全 workspace 无任何 `#[cfg(feature …)]`，也无 crate 声明 `[features]`；`oa4rust/backend/src/lib.rs` 把 65 个 router 合并进一个 `create_app`。
- **现状与问题**：目录结构暗示「多服务 / 多模块可裁剪」，运行时却是一个全量二进制，没有任何编译期裁剪能力；空目录让人以为模块还在，README 的 crate 数也对不上。新人无法从拓扑判断哪些是产品面、哪些是兼容面。
- **建议动作**：删除 18 个空目录或在其中写明裁撤原因与日期；更新两份 README 的 crate 数与结构图；加一个拓扑守卫测试（workspace members 数、无空壳 crate、依赖方向）；明确写下「这是模块化单体，不是微服务」，并据此决定是否需要 feature 开关（见第三节第 4 条）。
- **预期收益**：降低认知负担，避免「以为有服务其实没有」的误判；为后续裁剪 API 面提供清晰清单。
- **成本与风险**：低。删目录可能影响脚本里的路径引用，需先 grep。
- **与现有计划是否重叠**：否。
- **优先级初判**：B

---

## 二、后端

**现状总评**：安全与错误处理的下限做得比多数项目好（fail-closed 的会话校验、CSRF Origin 校验、可信代理白名单、迁移校验和、静态列扫描棘轮）。问题不在某个漏洞，而在「面」：3,274 条路由、3,294 个 MCP 工具、391 张表、64 个环境变量，却只有约 323 个端点在 UI 里被真正消费；能力过剩、验证不足。

### 4. API 面与产品面严重失衡：3,285 条 OpenAPI 路径 / 3,294 个 MCP 工具 vs 前端实际调用约 323 个端点

- **证据**：`oa4rust/backend/crates/openapi/src/lib.rs`（49,739 行，3,285 个 path item）；`oa4rust/backend/crates/mcp_server/src/generated_routes.rs`（26,361 行，3,294 个 `path:` / 3,294 个工具名）；全 workspace `.route(` 调用 3,274 处；前端 `.ts/.vue`（排除测试）里传给 `api.get/post/put/delete` 的唯一端点为 323 个；`oa4rust/backend/crates/mcp_server/src/main.rs:43`（`MCP_API_KEY` 可选）、`:47-49`（非回环绑定且无 key 时只 warn）、`:26-30`（无 `DATABASE_URL` 时回退 `shared::testing::mock_pool()`）。
- **现状与问题**：后端几乎复刻了完整 legacy OA，而产品只用了其中约十分之一。没有被 UI 使用的端点依然有维护成本、安全审计义务和 500 风险；MCP 把每条路由暴露成一个工具，3,294 个工具对任何 LLM 客户端都不可用（工具选择爆炸），而且默认无鉴权、可回退 mock 池。`/openapi.json` 还是公开的（既有审计记为有意）。这不是「功能多」，而是「没有产品边界的平台」。
- **建议动作**：三步：(a) 给路由建分类元数据（`product` / `compat` / `internal` / `deprecated`），由路由注册处统一声明；(b) MCP 不再 1:1 生成，收敛为按任务编排的 50–100 个工具（或改成「搜索端点 + 调用端点」两段式），非回环绑定必须强制 `MCP_API_KEY`，生产禁止 mock 池回退；(c) 对 `compat` 面设冻结线：只修安全与 500，不再加功能，并在 OpenAPI 里标 `deprecated`。
- **预期收益**：攻击面与维护面直接缩小；MCP 从「不可用」变成「可用」；产品边界第一次可被机器检查。
- **成本与风险**：MCP 工具收敛会改变现有客户端契约；路由分类需要一次性梳理 3,274 条（可用生成脚本产初始分类再人工校正）；删除端点需确认外部消费者（contracts / e2e / 第三方）。
- **与现有计划是否重叠**：部分。既有计划做的是「端点可用性 / 权限 / 500 收敛」，没有做「产品面 vs 兼容面」的裁剪。
- **优先级初判**：S

### 5. 错误被伪装成「空列表成功」：数据库故障返回 200

- **证据**：`oa4rust/backend/crates/process_surface/src/lib.rs:17`（`pub async fn list_ids(pool: Extension<Pool>) -> Json<ActionResult<Value>>`）、`:21` 与 `:34`（池获取失败 / SQL 失败都 `return Json(ActionResult::legacy_success(Value::Array(vec![]), 0, 0))`）、`:126`、`:136`（同型），`:171`（正常返回）。全 workspace `legacy_success` 619 处。
- **现状与问题**：连接失败、SQL 错误与「真的没有数据」在响应上完全一致，调用方和监控都无法区分；这违反 `AGENTS.md` 第 11 条 Fail loud，也会让 500 棘轮与安全回归门禁看不到真实故障。
- **建议动作**：把这些分支改成 `AppError::internal_with_source(...)`（workspace 已有 2,714 处正确用法），补一个失败池用例断言返回 5xx 而不是 200；加一条静态门禁：`legacy_success` 不得出现在 `Err(_)` / 池失败分支（可先做棘轮基线）。
- **预期收益**：故障可见、可报警、可棘轮；小改动，高确定性。
- **成本与风险**：低。需确认前端能处理 5xx（现有错误态组件应已覆盖），并逐个判断哪些确实是「可选数据缺失」而非故障。
- **与现有计划是否重叠**：否（错误处理虽有基建，但这条具体路径未被覆盖）。
- **优先级初判**：A

### 6. 数据模型：227 条只进不退的迁移、391 张表只有 12 个外键引用、107 组重复编号

- **证据**：`oa4rust/backend/migrations/` 227 个 `.sql`；全量统计 `CREATE TABLE` 391、`CREATE INDEX` 238、`ALTER TABLE` 1,854、`DROP TABLE` 365、`DROP COLUMN` 848、`REFERENCES`/`FOREIGN KEY` 仅 12；107 个编号前缀重复（`006`×2、`007`×3、`089`×4 等）；运行器 `oa4rust/backend/crates/shared/src/migrate.rs` 只执行正向迁移、逐条事务、校验和入 `schema_migrations`，回滚文件不会被自动应用。
- **现状与问题**：没有可用的基线快照，新库要重放 227 条含 365 次删表的历史；重复编号让顺序只靠文件名字典序；关系完整性几乎完全交给应用层（软删除 + 无外键），孤儿行只能靠代码自觉。这不是「迁移写错了」，而是「schema 没有收敛点」。
- **建议动作**：(a) 从当前生产 schema 生成一份 squash 基线（`000_baseline.sql`），新库只跑基线 + 后增量，老库靠 `schema_migrations` 跳过；(b) 新迁移强制唯一单调编号并加 lint；(c) 对 3–5 组关键从属关系（如任务→人员、内容→栏目、文件→所有者）评估加 FK 或至少加孤儿行巡检；(d) 明确回滚策略（可逆迁移需 down 脚本，破坏性迁移需备份步骤）。
- **预期收益**：新环境搭建从「重放全部历史」变成「基线 + 增量」；schema 漂移与孤儿数据可检测；迁移 review 变简单。
- **成本与风险**：基线必须与 `schema_migrations` 口径严格对齐，否则老库会重复执行；加 FK 可能暴露既有脏数据，需要先清理；重命名编号会破坏已应用记录，只能对新文件生效。
- **与现有计划是否重叠**：部分。既有审计做过生命周期/数据一致性检查，但没有 schema 基线收敛计划。
- **优先级初判**：A

### 7. 管理面只在前端守卫：任何登录用户都能读 `/log/list`

- **证据**：前端 `oa4rust/frontend/apps/desktop/src/main.ts:247-259`（`beforeEach` 里 `roles.some(role => role.toLowerCase() === 'admin')`，非 admin 重定向到工作台）；后端 `/log/list` 注册在 `oa4rust/backend/crates/cms_assemble_control/src/routes.rs:484`，handler 在 `cms_assemble_control/src/lib.rs:6185`（`pub async fn log_list(pool: Extension<Pool>)` → 直接 `list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[])`，无 admin 检查）；授权注册表 `shared/src/middleware/rbac.rs` 对未命中路径兜底 `Authenticated`，而 `shared/src/middleware/security.rs:177-197` 的 `requires_admin` 只覆盖 `/person`、`/unit`、`/role`、`/group` 等写操作前缀。
- **现状与问题**：`/admin/log-viewer` 的 admin 限制只存在于浏览器路由；直接带会话调 `/log/list` 即可读审计日志。同类管理页（设置、公告、推送运维）需要逐一核对，当前模型靠路径前缀清单，漏一条就是一条。
- **建议动作**：给管理面定义后端策略（注册表显式 `Admin`，或用 `/admin` 语义前缀映射到真实端点清单），至少覆盖 `/log/*`、系统设置、公告、推送；补一个「所有前端 admin 路由所调端点都要求 Admin」的对照测试，把前端路由表与后端注册表当两份权威做一致性校验。
- **预期收益**：关闭真实越权读面；把「前端守卫」降级为 UX，而不是安全边界。
- **成本与风险**：低-中。可能误伤运维账号（既有注释说监控账号未必是 admin），需要区分「运维只读」与「业务 admin」，可用独立角色而不是放宽到 Authenticated。
- **与现有计划是否重叠**：部分。既有安全审计/权限验证做过注册表双锁一致性，但这条具体端点未见结论。
- **优先级初判**：A

### 8. 双数据库方言由 1,175 行字符串重写器维持，CI 只验证 PostgreSQL

- **证据**：`oa4rust/backend/crates/shared/src/db/rewriter.rs:5`（`rewriter — PostgreSQL → MySQL SQL 重写器`）、`:33`（`pub fn rewrite_pg_to_mysql(sql: &str) -> String`）；`shared/src/db/dialect.rs:4`（`use crate::db::rewriter::rewrite_pg_to_mysql`）、`:11-16`（占位符、类型转换、JSON 列、标识符引号、ILIKE 差异）；CI 的 `DATABASE_DIALECT=postgres`（`.github/workflows/oa4rust-ci.yml` unit-tests job）。
- **现状与问题**：业务 SQL 全部按 PG 写，再在运行时做词法重写以兼容 MySQL；这是极难正确维护的一层（引号、注释、字符串字面量、类型转换都要自己解析）。CI 只有 PG，MySQL 路径即使有单元测试也不是真实数据库验证。
- **建议动作**：先确认 MySQL 是否仍是真实部署目标：若不是，删掉重写器与方言分支，只留 PG；若是，建一个 MySQL service job（哪怕只跑冒烟迁移 + 关键端点）并把重写器改成基于 `sqlparser` 的 AST 级转换或干脆参数化方言。不要继续用字符串替换扩大方言。
- **预期收益**：删掉即减少 1,600+ 行脆弱代码与一个未验证运行时分支；保留则获得真实验证。
- **成本与风险**：删除可能影响仍在用 MySQL 的部署；保留则 CI 成本上升、迁移需要适配。
- **与现有计划是否重叠**：否。
- **优先级初判**：B

### 9. 配置散落在 153 个调用点、64 个环境变量上，只有 AuthConfig 被集中校验；密钥可缺省

- **证据**：`oa4rust/backend/crates` 下 `env::var(` 153 处、去重 64 个变量名；唯一集中的配置类型在 `shared/src/config.rs:8-80`（`AuthConfig::from_env` 校验 public origin / Secure cookie / TTL，生产缺值即 fail）；`shared/src/session.rs:86`（`hmac_secret: std::env::var("SESSION_HMAC_SECRET").ok()`，缺省时落库的是裸 token）；`mcp_server/src/main.rs:43`（`MCP_API_KEY` 可选）。
- **现状与问题**：同一个部署事实（数据库、TLS、代理、存储、LDAP、OAuth、短信、MCP）没有单一 schema：默认值与校验分散，只有 auth 三条有生产 fail-closed；缺 `SESSION_HMAC_SECRET` 不会失败，只会静默降级为明文会话 token。
- **建议动作**：建 `Config::from_env()`（typed，含必填/可选/默认/生产必填集合），把所有 `env::var` 收口进去；生产模式下 `SESSION_HMAC_SECRET` 必填且长度为强随机；`.env.example` 与代码用同一清单生成/校验；加一个「新增 env 必须登记」的门禁。
- **预期收益**：部署错误在启动时暴露，而非在生产静默降级；配置文档不再漂移。
- **成本与风险**：中。153 处调用点需要逐个迁移，且测试大量依赖 env 全局状态。
- **与现有计划是否重叠**：部分。既有计划有部署/配置检查，但无统一配置模型。
- **优先级初判**：B

### 10. 可观测性只有两个 HTTP 指标，没有告警

- **证据**：`oa4rust/backend/crates/shared/src/metrics.rs`（手写计数器 + 12 桶延迟直方图，只有 `oa4rust_http_requests_total` 与 `oa4rust_http_request_duration_seconds` 两个指标名；route 标签用 MatchedPath 控制基数，上限 1,024）；`/metrics` 在 `shared/src/middleware/rbac.rs:172-175` 注册为 Authenticated；性能基线报告（`docs/work/oa4rust/audits/2026-12-10-002-…`）只验证了指标准确性，没有任何告警规则。
- **现状与问题**：出问题时能看到「哪个路由慢/错」，看不到连接池饱和、慢 SQL、后台任务堆积、登录失败率、业务失败率；没有 trace 导出，跨 crate 调用只能靠日志字符串；也没有告警，指标只是「可看」不是「可知」。
- **建议动作**：补 DB 池（等待时间/占用）、每路由 5xx 比率、慢查询、会话/清理任务、业务关键计数（登录失败、审批创建失败）等指标；加 OTLP trace 导出或至少结构化 JSON 日志 + request_id 贯穿；为 5xx 比率、p95、池等待写最小告警规则（Prometheus 规则文件即可）。
- **预期收益**：从「事后看日志」到「事前被告警」；性能回归和故障定位成本大降。
- **成本与风险**：低-中。指标基数要控制（沿用 MatchedPath + 上限）；OTLP 会引入依赖。
- **与现有计划是否重叠**：部分。master plan 的可观测性维度已点出「无告警」，但未实施。
- **优先级初判**：B

### 11. 性能只有 5 个接口的 debug 串行基线，617 条无 LIMIT 查询只被棘轮钉住

- **证据**：性能基线（`docs/work/oa4rust/audits/2026-12-10-002-performance-baseline-round2.md:8-30`）只测登录 + 4 个列表接口，debug 构建、单机 PG14、warm-up 5 + 50 次串行；无 LIMIT 扫描基线 `oa4rust/backend/docs/audits/artifacts/limit_unbounded.tsv` 共 617 条 unbounded + 113 条 parent_key（CI 注释 `.github/workflows/oa4rust-ci.yml:525` 起，只允许变小）；CI 无 benchmark job。
- **现状与问题**：毫秒级数字本身不是问题，问题是「没有回归门禁、没有并发/负载、没有慢查询证据」；617 条无界 SELECT 里既有必须全遍历的导出，也有分页缺失的列表，棘轮只防止变多，不推动收敛，也没有索引证据。
- **建议动作**：release 构建下用 criterion 或自定义 harness 对 Top 10 端点设 p95 预算并在 CI 跑对比；对 parent_key 113 条逐端点决策（分页 / 限流 / 保留并注释理由）；用 `EXPLAIN (ANALYZE, BUFFERS)` 对基线端点采集一次，找缺索引与顺序扫描；把慢查询日志接进指标。
- **预期收益**：性能从「一次性的数字」变成「可回归的契约」；避免数据量上来后才发现的 N+1/全表扫描。
- **成本与风险**：中。基准稳定性在 CI 上难保证（需固定 PG 参数、取中位数、允许噪声带）；盲加分页可能破坏导出/聚合语义（计划 §6.3/6.5 已警告）。
- **与现有计划是否重叠**：部分。性能维度在 master plan 里有目标，limit-scan 已有棘轮，但没有基准门禁。
- **优先级初判**：B

---

## 三、前端

**现状总评**：桌面端的可访问性投入是真实的（跳过链接、路由播报、表单/表格/搜索/加载 a11y 安装器），移动端覆盖率也高。但前端的测试策略是「钉住源码文本」，这直接锁死了重构与格式化；设计系统实际是四层叠加、其中两层几乎没用；PWA 缓存策略则把 API 响应也缓存了。

### 12. 契约测试锁死源码文本：436 个测试文件里 237 个直接读源码，Biome 门禁因此退休

- **证据**：`oa4rust/frontend` 共 436 个 `*.test.ts`，237 个使用 `readFileSync` 读源文件，216 个用 `toContain(` 断言源码文本；典型 `frontend/apps/desktop/src/views/R41.accountManagement.contract.test.ts:8-27`（读 `AccountManagementView.vue`、`main.ts`、`domainFacades.ts`）、`:29-31`（把精确模板字符串作为锚点）、`:73-87`（断言路由块逐字内容、redirect 全集、裁撤页名不出现）；`.github/workflows/oa4rust-web.yml:78-80`（Biome 门禁退休理由：「契约测试按 sha256 钉住 script/style 原文…该门禁自加入起从未绿过」）。
- **现状与问题**：这些测试确实抓住过真实回归（重定向集合、a11y 结构），但代价是把实现形状当契约：改一个 class 顺序、换一种等价写法、格式化代码都会红。结果是没人敢重构，格式化工具无法启用，测试套件从「保护行为」变成「保护文本」。
- **建议动作**：分批迁移：保留断言「行为/语义」的部分（挂载组件 + mock `@oa4rust/sdk` + 断言 role/aria/可见文本/调用路径），删除「精确源码字符串/相邻性/行数」的断言；把「裁撤功能不得回归」集中成一份 manifest 测试（读路由表与页面清单即可）；迁移完成后重新启用 Biome。不要直接删除测试，先逐条判断它原本防的是什么。
- **预期收益**：解锁 UI 重构与格式化；测试从「改代码就红」变成「改行为才红」；新人不再被 200 多个源码快照淹没。
- **成本与风险**：高工作量（237 个文件，但模式重复，可脚本化辅助）；迁移过程中可能丢掉真正有价值的断言，需要逐条 review。
- **与现有计划是否重叠**：否（既有计划只做前端契约覆盖，没有质疑「契约=源码文本」这一形式）。
- **优先级初判**：S

### 13. 设计系统四层并存：o2-design.css 被用 555 次，Naive UI 只当了一个空 Provider，UnoCSS 插件没有应用级配置，Tailwind 几乎没用

- **证据**：`frontend/apps/desktop/src/styles/o2-design.css`（18KB，`@import "tailwindcss"` + `@theme` + 手写 `:root` 令牌）；桌面端 41 个 `.vue` 中 `o2-*` class 使用 555 处，Tailwind 风格 class 行只有 8 处；`naive-ui` 在桌面端仅两处 import：`apps/desktop/src/main.ts:6` 与 `:292`（`h(NConfigProvider, null, { default: () => h(RouterView) })`，没有任何 naive 组件）；`apps/desktop/vite.config.ts:14` 同时启用 `UnoCSS()` 与 `tailwindcss()`，但桌面端没有 `uno.config`，唯一的 UnoCSS 配置在 `frontend/packages/ui/src/unocss.config.ts`，而桌面端并未引入 `@oa4rust/ui` 的样式；`naive-ui` 同时是 desktop/ui/root 的依赖。
- **现状与问题**：真正的设计系统是 `o2-design.css` 的自定义类；Naive UI 只提供了一层无 theme 的 Provider（却带来整个依赖），UnoCSS 在桌面端基本是空转，Tailwind 只承担少量工具类。四套令牌/类名体系并存，样式来源无法从一处回答「这个间距从哪来」。
- **建议动作**：以 `o2-design.css` 为唯一令牌源，收敛成明确的 layers（tokens / primitives / components）；若不再用 naive 组件，移除 `NConfigProvider` 与依赖；UnoCSS 要么在桌面端接入统一配置并真正使用，要么移除插件与 devDependency；Tailwind 只保留 `@theme` 令牌能力或用 UnoCSS 替代其一。
- **预期收益**：单一事实源、依赖变少、样式调试可预测；也顺带减小 `naive` chunk（当前构建里约 75KB）。
- **成本与风险**：低-中。移除 Provider 需确认没有隐藏的 naive 组件；改变 class 体系会触碰大量模板，最好与第 12 条一起做。
- **与现有计划是否重叠**：部分。三端路线图 L1 已登记「页面与 o2-design.css 令牌不一致」，但没有处理四层并存。
- **优先级初判**：A

### 14. Service Worker 把包括认证 API 在内的所有 GET 响应无限缓存，退出登录也不清

- **证据**：`frontend/apps/desktop/public/sw.js:4-5`（`CACHE_NAME = 'oa4rust-v1'`，只预缓存首页资源）、`:22-33`（fetch 事件对**所有** GET 请求网络优先、成功后 `cache.put(event.request, responseClone)`，失败回退缓存）、`:10-19`（activate 只清旧版本缓存）；注册在 `apps/desktop/src/registerSW.ts:9-11`（仅 PROD + 安全上下文）；注销/退出登录路径没有 `caches.delete`（全前端 grep 只在 sw.js 内出现 `caches`）。
- **现状与问题**：缓存键是请求 URL，不含用户身份；同一浏览器换人登录或退出后，离线/网络失败时仍可能从缓存拿到上一个用户的 `/who`、列表、详情数据。缓存无上限、无过期、无失效策略，长期使用会持续膨胀。`CACHE_NAME` 固定为 v1，部署新资源后旧缓存仍在。
- **建议动作**：只缓存静态构建产物（precache manifest + 带 hash 的资源），API 请求一律 network-only；退出登录/切换用户时清空缓存；用构建版本号作为缓存名并在 activate 清理旧版本；加 LRU/配额上限。
- **预期收益**：消除共享设备上的数据串号风险，避免陈旧数据，控制存储增长；桌面端 763KB 的产物体量说明离线收益本来就有限。
- **成本与风险**：低。离线体验会退化（本来也只缓存了首页），需要确认产品是否真有离线诉求。
- **与现有计划是否重叠**：否。
- **优先级初判**：A

### 15. 移动端与 SDK 是两套运行时：Vue 3.4.21/Pinia 2.3.1 vs Vue 3.5.13/Pinia 4.1.0，三个 Vue 副本、两个 Pinia 大版本，HTTP 客户端也被 fork

- **证据**：`oa4rust/mobile/package.json:29-30`（`"pinia": "^2.3.1"`、`"vue": "3.4.21"`）、`:36`（`"@oa4rust/sdk": "workspace:*"`）、`:41`（`"vite": "6.4.5"`）、`:21`（uni-app 为 `3.0.0-alpha-5020620260914001`）；`frontend/packages/sdk/package.json:18-19`（`"pinia": "^4.1.0"`、`"vue": "^3.5.13"`）；`oa4rust/pnpm-workspace.yaml:53-72` 明确记录「不要把 vue 3.4.21 覆盖到 3.5.42」及 2026-11-20 实测的 uni-app H5 白屏原因；已安装副本实测：Vue 3.4.21 ×2 + 3.5.42 ×1，Pinia 2.3.1 + 4.1.0；`oa4rust/mobile/src/services/http.ts:7-13` 自述「与桌面端 @oa4rust/sdk 的 ApiClient 语义对齐」，并自建 12KB 的 HTTP 层，而 SDK 的 `api.ts` 有 26KB。
- **现状与问题**：版本分裂本身是有意且被文档证明的（Vue 3.5 会弄坏 uni-app），但「SDK 被 mobile 依赖」在类型层面成立、在运行时层面不成立：mobile 只 import 类型和 `extractErrorMessage`，真正逻辑各自实现。两套 HTTP/错误/刷新语义靠注释保持对齐，长期必然漂移；SDK 若被 mobile 误用运行时代码，会出现双 Pinia 实例的 `getActivePinia` 类故障。
- **建议动作**：把 SDK 拆成 runtime-agnostic core（类型 + fetch 客户端 + 错误模型，`peerDependencies` 声明 vue/pinia 可选）与 Vue bindings（store/app/router）；mobile 只依赖 core；给 SDK 加「不得被 mobile 引入运行时 store」的 import 边界检查；记录一份双端 HTTP 语义对照测试（同一组请求/错误在两端跑）。
- **预期收益**：消除双运行时隐患，统一 API 语义，减少两套客户端维护成本。
- **成本与风险**：中。SDK 拆分会影响桌面端 import；mobile 的 HTTP 层有自己的 uni.request 适配，不能简单替换成 fetch。
- **与现有计划是否重叠**：部分。版本分裂在 `pnpm-workspace.yaml` 已被文档化并有意保留，但没有「拆 core/bindings」的计划。
- **优先级初判**：A

### 16. 可访问性：桌面端是达标的，H5 亮色有 6 类对比度违例、暗色只覆盖一页

- **证据**：`docs/work/oa4rust/audits/2026-12-09-001-enterprise-final.md:204`（桌面 24 条静态路由明暗两遍 0 违例；H5 亮色 15 页 6 类违例；H5 暗色只覆盖「我的」页 4 组违例）、`:226`（H5 亮色：占位符 3.68/3.95、o2-subtitle 4.39、section-hint 4.22、focus-cta **1.0**、发起按钮 **1.67**）、`:227`（「我的」页暗色：o2-title **1.37**、o2-subtitle 3.50、退出登录 3.32、eyebrow 2.76）。
- **现状与问题**：桌面端有系统的 a11y 安装器和 0 违例；移动端 H5 的焦点态与关键按钮在最需要看清的地方对比度不足，暗色主题基本没有验证（只有一页可达）。这不是「没做 a11y」，而是「只做了桌面端」。
- **建议动作**：先修 1.0/1.67/1.37 三处（焦点可见性、主按钮、暗色标题），再把暗色根补到全部 H5 页面并重扫；把 axe + 对比度扫描接进 CI（Playwright 对 H5 构建产物跑），设违例基线棘轮。
- **预期收益**：真实可用性提升（低视力、强光环境），并把一次性的 t70 扫描变成持续门禁。
- **成本与风险**：低-中。改色需同时维护品牌一致性；暗色铺开可能暴露更多问题。
- **与现有计划是否重叠**：部分。既有审计已定案并修了一部分（t56/t68/t69），剩余项尚未排期。
- **优先级初判**：B

---

## 四、质量

**现状总评**：后端门禁的「想法」很好（安全回归、种子路由、启动存活、静态列扫描），前端覆盖率也有硬阈值。但大量门禁是「形状正确」而非「行为正确」：生成式 parity 只断言非 404，766 条 SKIPPED 占位被当成测试，88 个依赖数据库的测试在无库时静默通过，E2E 完全不在 CI。

### 17. 门禁形式主义：2,811 条 parity 只断言「路由存在」，766 条 SKIPPED 占位，88 个 DB 测试无库即静默通过，E2E 不进 CI

- **证据**：`oa4rust/backend/crates/parity/src/lib.rs:5-10`（「asserts the given route is registered (not 404)」）、`:45-55`（macro 文档：behavior 只有 `login_returns_token` / `list_returns_array` / `route_exists`）；`parity/src/generated_tests.rs` 61,901 行；后端测试统计：`#[tokio::test]` 6,047、`#[test]` 704、`#[ignore]` 143；34 个文件共 766 条 `// SKIPPED:` 占位（如 `cms_assemble_control/src/tests_generated.rs:96`「update_control_config requires Session parameter」、`organization_assemble_control/src/tests_generated.rs:587`、`attendance_assemble_control/src/tests_generated.rs:264`）；88 个测试文件用 `is_db_available()`（如 `attendance_assemble_control/src/security_gate_tests_idor_b6.rs:22`），无库时打印 skip 后 `return`，用例算通过；`oa4rust/playwright.config.ts` 存在且 `oa4rust/package.json` 有 `test:e2e`，但 `.github/workflows/oa4rust-web.yml` 只跑到构建（`:67-95`），无 E2E job；7 个 e2e spec 大量 `test.skip(true, …)`（测试服不可达/路由已裁撤/无 seed 数据）。
- **现状与问题**：数字很好看（数千测试全绿），但其中一大块只证明「路由注册了」；SKIPPED 不是测试；DB 测试在本地无库时假绿，CI 有库才真跑；E2E 作为唯一验证真实用户路径的层，完全依赖人工。门禁越多，越容易把「绿」误当「验证过」。
- **建议动作**：(a) 无库时让 DB 测试明确失败或标 `#[ignore]` 并要求 `DATABASE_URL`，不要静默 `return`；(b) 清理 SKIPPED 占位：要么实现（补 Session fixture），要么删掉并在报告里登记；(c) parity 对产品面端点改成断言状态码/鉴权/响应 schema，而不是非 404；(d) 在 CI 加最小 E2E 冒烟（迁移 + seed + 登录 + 3 条主流程，H5 用 Playwright），夜间跑全量；(e) 每条门禁写清「它不可能抓住什么」。
- **预期收益**：测试数字重新可信；真实回归（登录、审批、内容）有自动化保障；本地与 CI 结果一致。
- **成本与风险**：中-高。E2E 需要稳定的 seed 与测试服；parity 升级可能暴露大量真实 500；删除 SKIPPED 会降低表面数字（需要文化上接受）。
- **与现有计划是否重叠**：部分。integration-scenarios 已因端点裁撤而退休，说明团队已在收敛；但没有把 E2E 接进 CI，也没有处理 DB 静默跳过。
- **优先级初判**：S

### 18. 覆盖率口径有盲区：后端只有 `shared` 被量（且仅手动触发），前端覆盖率不含 `.vue`

- **证据**：`.github/workflows/oa4rust-ci.yml:544-599`（`shared-coverage` 只在 workflow_dispatch 触发，`cargo llvm-cov -p shared --lib`，行覆盖地板 92.5%，容器口径 93.28%）；`oa4rust/vitest.config.ts:63-75`（全局阈值 statements 97 / branches 84；coverage include 只有 `frontend/packages/sdk/src/**/*.ts`、`frontend/packages/apis/src/index.ts`、`frontend/apps/desktop/src/views/**/*.ts`、`contracts/**/*.ts`、`utils/**/*.ts`，**不含 `.vue`**）；`oa4rust/mobile/vitest.config.ts:43-46`（statements 99 / branches 91 / functions 99 / lines 99）。
- **现状与问题**：`shared` 之外的后端 crate（包括 53,974 行的 processplatform、28,810 行的 cms）没有任何覆盖率测量；前端只量 `.ts`，而页面逻辑主要在 `.vue` 里，覆盖率恰好绕开了最需要验证的部分；`shared` 的覆盖率门禁还是手动触发，平时不跑。
- **建议动作**：后端加 workspace 级覆盖率报告（先做棘轮，不设高地板）；前端用 `@vitest/coverage-v8` + Vue 插件把 `.vue` 纳入（或明确以组件级行为测试替代并记录理由）；`shared-coverage` 改为每 PR 跑；把覆盖率与「行为断言」绑定，禁止用源码文本断言刷覆盖。
- **预期收益**：覆盖率重新指向真实风险；发现「测试很多但关键页面没测」的盲区。
- **成本与风险**：中。`.vue` 覆盖需要正确配置，否则数字会失真；全 workspace 覆盖率工具链可能很慢。
- **与现有计划是否重叠**：部分。既有覆盖计划建立了前端阈值，但未覆盖 `.vue`。
- **优先级初判**：B

---

## 五、产品

**现状总评**：产品面已经收缩成「核心 OA」：桌面六域 30 个视图，移动端 17 页。功能不是最大的问题，**边界**才是：双端导航模型不一致，跨平台承诺（H5/App/小程序）只有两部分被构建验证。

### 19. 双端 IA 不一致：桌面六域导航模型只列 26 条目标路由，移动端 5 个 tab 是另一套

- **证据**：`frontend/packages/ui/src/components/pcPrimaryNav.ts:20-49`（`TARGET_IA_ROUTES` 26 条）、`:55-112`（六域：我的工作台 / 审批与任务 / 组织与人员 / 内容中心 / 系统管理 / 日志与审计）；桌面实际 34 条路由（`apps/desktop/src/main.ts`，含 `/calendar`、`/attendance`、`/personal`、`/oauth/callback/:platform`、详情 drill-down）；移动端 `oa4rust/mobile/src/pages.json` 17 页 + 5 个 tab（工作台 / 审批 / 通讯录 / 内容 / 我的）。
- **现状与问题**：同一产品在两端的「主要任务」不同：桌面把「账号管理」放在组织域、把日历/考勤/个人中心藏在头部或工作台；移动端却把考勤当主 tab、没有系统管理。目标 IA 列表与真实路由表也不一致（26 vs 34），无法作为唯一权威。
- **建议动作**：建一份跨端共享的 route/task manifest（路径、标题、域、端可见性、所需角色），desktop 路由、PC 导航、mobile pages/tabBar 都从它派生或对它做测试；明确「任务页」与「详情/工具页」的区分；把 admin 面在两端统一标成受角色保护。
- **预期收益**：双端心智模型一致，新增页面不再各写一套；也是第 7 条（admin 守卫）的配套。
- **成本与风险**：中。移动端 tabBar 数量受限（5 个），不可能完全对齐；需要先定义「哪些任务必须在移动端」。
- **与现有计划是否重叠**：部分。IA v2 计划和 IA next-targets note 已做过多轮梳理，但没有跨端 manifest。
- **优先级初判**：B

### 20. 「跨平台移动端」的承诺只被验证了 H5 与微信小程序，App 从未构建

- **证据**：`oa4rust/mobile/package.json` 自述 `uni-app：H5 / App / 微信小程序`，有 `build:app`、`dev:app` 脚本；`.github/workflows/oa4rust-web.yml:89-95` 只构建 H5 与 mp-weixin；`oa4rust/mobile/vitest.config.ts` 以 node 环境跑单元测试，`main.ts` 被显式排除（注释：入口行为由 H5 E2E 实跑覆盖，但 E2E 不进 CI）；桌面 PWA 的 `sw.js` 只在桌面端注册，移动端没有离线能力。
- **现状与问题**：App 端既没有 CI 构建，也没有真机/模拟器测试，甚至连构建是否通过都无人知道；H5 的 E2E 也不在 CI。对外宣称的三端里，只有小程序产物被构建，H5 被单元测试覆盖，App 是纯承诺。
- **建议动作**：要么把 App 构建加进 CI（至少 `uni build -p app` 通过）并说明真机验证流程，要么把产品文案与脚本降为「H5 + 微信小程序」；给 H5 加最小 Playwright 冒烟；在 README 里写清每个目标的验证级别。
- **预期收益**：承诺与证据一致，避免「用户装了 App 才发现没人测过」。
- **成本与风险**：低-中。App 构建可能需要 HBuilderX/原生环境，CI 未必能跑；降级文案则需要产品同意。
- **与现有计划是否重叠**：部分。三端路线图提到移动端，但没有把 App 构建纳入门禁。
- **优先级初判**：B

---

## 六、Top 5 推荐

1. **#12 把源码钉死型契约测试迁成行为测试**（S）——它是前端一切演进的前置条件：不解决，重构与格式化都会被 237 个读源码的测试挡住，Biome 也只能继续退休。
2. **#4 给 API/MCP 面建产品边界**（S）——3,274 条路由 / 3,294 个工具没有分类，安全与维护成本随行数线性增长；先分类再冻结 `compat`，比逐个修 500 更根本。
3. **#17 让门禁说真话**（S）——DB 静默跳过、SKIPPED 占位、parity 非 404、E2E 不在 CI，这四条决定了「全绿」是否可信；先修可信度，再谈覆盖率。
4. **#1 拆 `shared`**（A）——65/71 的扇入是所有 crate 的编译与安全边界瓶颈；按模块 + `pub use` 的可逆拆分能持续交付，不需要大爆炸重写。
5. **#7 管理面后端授权**（A）——`/log/list` 是可复现的真实越权读面，改动小、收益确定；顺手能把「前端守卫 ≠ 安全边界」这条原则固化成对照测试。

（#5 错误吞噬是「一天内可完成、收益确定」的补充项；若只做一件小事，做它。）

## 七、看着诱人但别做

1. **把 71 个 crate 拆成微服务/独立部署**。拓扑看起来像服务，但它们共享一个 PostgreSQL、一个 `shared`、一套迁移和一个前端；拆分会把进程内调用变成网络调用，把 227 条迁移变成多库协调，运维与一致性成本爆炸，收益只是「架构看起来现代」。正确目标是模块化单体 + 明确边界（#1/#3）。
2. **补齐全部 3,285 条 OpenAPI 端点对应的前端页面，继续追 legacy OA 全功能对齐**。产品面已经裁到核心 OA，约 90% 端点没有 UI 消费者；继续对齐只会加深 403K 行代码的维护面，并把安全审计义务扩展到没人用的路径。先问「这个产品到底服务谁」，再决定裁剪还是产品化（#4）。
3. **把 mobile 的 Vue 3.4/Pinia 2 统一升到 SDK 的 Vue 3.5/Pinia 4**。看起来能消除版本分裂，但 `oa4rust/pnpm-workspace.yaml:53-72` 记录了 2026-11-20 的实测：Vue 3.5 让 uni-app H5 tabBar 白屏；uni-app 还是 alpha 快照。正确方向是拆 SDK 的 runtime-agnostic core（#15），而不是升级移动端运行时。

---

## 补充核验与深化（attempt 5）

> 本节为 attempt 5 的独立抽查与深化，**不改写上文任何一行**。取证方式：直接读源码/配置/测试文件 + 脚本计数（遵守"不跑全量测试"约束）。所有"实测"数字来自本轮文件系统快照；与原文统计不一致处按"口径差/快照差"标注，不当作原文错误一概推翻。

### 一、八条关键论断抽查结果（PASS 4 / PARTIAL 3 / FAIL 1）

| # | 待核验论断 | 结论 | 独立证据（本轮实测） |
|---|---|---|---|
| 1 | 71 个 workspace 成员 / 18 个空壳 crate | **PASS** | `oa4rust/backend/Cargo.toml` `[workspace].members` 实测 **71** 项；`backend/crates/` 下 **89** 个目录，其中 **71** 个含 `Cargo.toml`、**18** 个为空壳：bbs、bbs_assemble_control、bbs_core_entity、console、meeting、meeting_assemble_control、meeting_core_entity、portal、portal_assemble_designer、portal_core_entity、process_designer、processplatform_assemble_bam、processplatform_assemble_designer、program_center、program_init、query_assemble_designer、query_assemble_surface、query_core_express。 |
| 2 | shared 扇入 65/71，且把测试替身编进生产 crate | **PASS** | 脚本统计 **65** 个 crate 的 `Cargo.toml` 含 `shared = { path = ... }`（65/71）；`oa4rust/backend/crates/shared/src/lib.rs:26` `pub mod mock_client;`、`:34` `pub mod testing;` 为**无条件公开模块**，`:44-48` 才用 `#[cfg(test)]` 挂 `tests`/`tests_generated`——即 mock/fixture 代码随 shared 编入所有 65 个依赖方，而不只在测试构建。`mock_client.rs:13-45` 的 `MockRow` 等确为测试替身。 |
| 3 | `processplatform_assemble_surface/src/lib.rs` 27,901 行 | **PARTIAL** | 实测该文件 **29,728 行**（另：`cms_assemble_control/src/lib.rs` 13,203 行、`attendance_assemble_control/src/lib.rs` 10,373 行）。"单文件近 3 万行、上帝 crate"结论成立，但精确行数已过时（原文 27,901 为更早快照），建议正文改用"约 3 万行"或带日期。 |
| 4 | 3,274 条路由 vs 前端约 323 个被消费端点 | **PARTIAL** | 后端全仓 `.route(` 字面量实测 **3,302** 处，量级成立；`crates/parity/src/generated_tests.rs:13` 自述 `Crates: 51 Routes: 2812 Tests: 2811`（映射口径 2,812）。前端"323 端点"本轮未独立复算（需扫描 API facade 调用点），暂标 PARTIAL——原文自己也用了"约"字。 |
| 5 | 227 条迁移 / 391 张表 / 仅 12 个外键 | **PARTIAL** | `backend/migrations/` 实测 **227** 个 `.sql`（PASS）、`CREATE TABLE` **391** 次（PASS，与原文一致）；`REFERENCES|FOREIGN KEY` 实测 **13** 处字样（原文 12，量级一致，差异应为快照/计法差）。`CREATE INDEX` 实测 225 vs 原文 238，同属快照差。 |
| 6 | parity 2,811 条只断言「非 404」 | **PASS** | `crates/parity/src/generated_tests.rs:13` 明写 `Tests: 2811`；`:36-39` 断言 `parts.status != StatusCode::NOT_FOUND \|\| !bytes.is_empty()`——POST 空 body 拿到 400/500 也算过；`crates/parity/src/lib.rs:6-8`、`:21-23` 文档明示"asserts the route is registered (not 404)"。生成的 61,940 行里 `behavior:` 出现 **0** 次（下节深化关键）。 |
| 7 | 436 个前端测试中 237 个读源码 | **FAIL（口径存疑，需修正）** | 本轮扫描 `oa4rust/frontend` 下 `*.test.*`（排除 node_modules/dist）共 **295** 个，其中 `readFileSync` **205** 个、`toContain(` **179** 个——与原文 436/237/216 均对不上，且 436 这个总数恰是原文自己 `03-oa4rust-opportunities.md:7` 给出的"规模实测"值。典型例证仍成立：`apps/desktop/src/views/R41.accountManagement.contract.test.ts:8-27` 读 3 个源文件、`:29-31` 精确模板字符串锚点、`:32-38` 按字符串切片。结论："锁死源码文本"现象真实且严重，但 436/237/216 三个数字不可复现，须标注口径（可能含 `.spec.*`、未排除其他目录或为旧快照）；建议正文改引本轮可复现值。 |
| 8 | Service Worker 把认证 GET 也缓存 | **PASS** | `oa4rust/frontend/apps/desktop/public/sw.js:22-34` 对**所有** GET（`:23` 仅排除非 GET）network-first 成功后 `cache.put(event.request, responseClone)`，`event.request` 带 Authorization/Cookie、响应可能含 PII；`:16` activate 只按版本清缓存，无退出登录清理。正面事实：`:39-41` message 处理有同源校验。 |

**抽查小结**：8 条中 4 条硬 PASS、1 条 FAIL（前端测试计数口径）、3 条 PARTIAL（均为"结论成立、精确数字过时/未独立复算"）。原文的核心判断都站得住，唯一需要修正的是第 7 条的数字与第 3/5 条的精确值。**两个易混概念已厘清**：原文 Top5 第 1 条的"契约测试转行为测试"指的是**前端** 205 个读源码测试（原文 #12）；队长点名"2,811 条只断言非 404"是**后端 parity**（原文 #17）。二者是不同机制，下一节分别给落地设计。

### 二、深挖：Top 5 第 1 条「契约测试转行为测试」的可执行落地设计

#### 2.0 先看清一个关键事实：行为契约的"骨架"已经存在，只是空转

- 后端 `crates/parity/src/lib.rs:61-150` 的 `parity_test!` 宏**已支持** `behavior:` 参数，实现三个分支：`"login_returns_token"`（`:106-120`，断言 2xx/4xx + JSON 有 `data` 字段）、`"list_returns_array"`（`:121-145`，断言 200 + `data` 字段 + 数组或对象）、`"route_exists"`（`:146`，空操作）。
- 但实测：`generated_tests.rs` 中 `behavior:` 出现 **0 次**；手工维护的 `crates/parity/src/behavior_tests.rs`（559 行，注释自称"Top 100 high-frequency routes"）实际只有 **45** 条 behavior 用例——其中 `route_exists` 18 条、`list_returns_array` 26 条、`login_returns_token` 1 条。也就是说"行为契约"覆盖率约为 45/2811 ≈ **1.6%**，且 `list_returns_array` 连 `data` 是 object 也放行（`lib.rs:136-144`），几乎不会失败。
- 生成器 `backend/scripts/generate_parity_tests.py`（545 行）从 `docs/audits/interface-alignment-report.json` + 源码 `.route(...)` 扫描生成 `generated_tests.rs`，输出路径写死在 `:52`，**没有任何 behavior 注入逻辑**。
- 前端侧：`apps/desktop/src/views/R41.accountManagement.contract.test.ts` 同一文件里 `:8-38` 是源码钉死断言，`:40` 起却有"运行时 mock 验证真渲染"的测试——说明**行为断言的雏形已在文件内共存**，迁移不必从零造架子。

结论：这不是"从零建行为测试"，而是"**把已有的 behavior 骨架接上生成器、加严断言、按试点替换**"，成本比原文估计低。

#### 2.1 后端 parity（2,811 条）——落地设计

**改哪些文件（精确）**：
1. `oa4rust/backend/crates/parity/src/lib.rs` — 扩充 `behavior` 分支（新增 `unauthorized_without_session`、`bad_request_on_empty_body`、`crud_roundtrip`、`schema_matches` 四类），并让每条断言"会失败"（去掉 `|| !bytes.is_empty()` 这类兜底）。
2. `oa4rust/backend/crates/parity/src/behavior_specs.rs`（**新建**）— 一张 `route → BehaviorSpec { method, expected_status, auth_required, response_schema, fixture }` 注册表；这是"行为真相"的唯一来源，人工维护、可 review。
3. `oa4rust/backend/scripts/generate_parity_tests.py` — 在 `:52` 输出逻辑处读取 `behavior_specs.rs`，为命中 spec 的路由用带 `behavior:` 的宏形式生成；未命中的仍走原 route_exists，保证零回归。
4. `oa4rust/backend/crates/parity/src/behavior_tests.rs` — 现有 45 条作为试点底稿，逐条加严。
5. `generated_tests.rs` — 由脚本重新生成，**不改手**（文件头 `:4` 写明 DO NOT EDIT）。

**如何让 2,811 条断言变成有行为意义的断言（分层，不搞一刀切）**：
- **L0 路由存在（现状保留）**：2,811 条全量维持，作为"接口没被删"的底线。
- **L1 鉴权语义（可自动生成）**：基于 `shared/src/middleware/rbac.rs` 与 `security.rs:177-197` 的受保护前缀表，对命中前缀的路由自动生成"无 session 必须 401/403"断言，公开路由断言"非 401"。这一层不需要人工写 fixture，覆盖率能一次性从 1.6% 拉到可观比例。
- **L2 响应形状（人工 spec）**：对 Top 200 高频端点在 `behavior_specs.rs` 写 JSON schema（必填字段 + 类型），替换 `list_returns_array` 的"数组或对象都行"弱断言。
- **L3 行为语义（fixture + seed）**：对 CRUD 主键路径写 round-trip（create→list→get→update→delete），用 `shared::testing::test_pool()` + seed；仅对核心域（auth/person/unit/attendance）做。

**先做哪 50 条试点**：以 `behavior_tests.rs` 现有 45 条为池——① 把 26 条 `list_returns_array` 的 `data` 断言从"array or object"加严为"array 或 `{ total, list:[] }` 形状"（改 `lib.rs:136-144`）；② 补 5 条 auth 相关 L1 断言（`/authentication`、`/authentication/check/token` 等，`behavior_tests.rs:13-47` 已有路由）；③ 每条加一条"故意改坏能变红"的变异记录。这 50 条全部落在已有文件里，不涉及新端点发现。

**如何度量"真覆盖"**（替代虚假的测试总数）：
- **变异分数（mutation score）**：注入 15 个典型变异（把 status 200 改成 201、删一个必填字段、翻转鉴权判断、把 `list` 返回空数组），统计被测试抓住的比例。试点目标 ≥ 60%，全量目标 ≥ 80%。
- **断言分层占比**：脚本统计 `generated_tests.rs` 中带 `behavior:` 的用例数 / 总用例数（当前 0/2811），作为新门禁指标，取代"多少条测试全绿"。
- **会失败的断言率**：随机抽 50 条，把对应 handler 的返回体换掉，看测试是否变红；变红率即真覆盖。

**预计工作量**：生成器改造 + `behavior_specs.rs` 框架 + 50 条试点 **3–5 人日**；L1 全量自动铺开 **3–5 人日**；L2 Top 200 人工 spec **8–12 人日**；L2/L3 全量 2,811 条约 **60–90 人日**（**不建议全做**，按 80/20 只覆盖 Top 200–300 端点）。

#### 2.2 前端契约测试（205 个读源码测试）——落地设计

**改哪些文件（精确）**：
1. `oa4rust/frontend/apps/desktop/src/views/R41.accountManagement.contract.test.ts` — 作为试点样板：删 `:8-38` 的 `readFileSync`/`between()` 源码断言，保留并强化 `:40` 起的运行时 mock 部分（断言渲染出的 role/aria/文本与 API 调用路径）。
2. `oa4rust/frontend/apps/desktop/src/test-utils/behaviorHarness.ts`（**新建**）— 统一 `mount + mock @oa4rust/sdk + 断言 role/aria/可见文本/请求 URL` 的工具，让迁移变成"套模板"。
3. `oa4rust/.github/workflows/oa4rust-web.yml:78-80` — 迁移完一批后重开 Biome 门禁（原文记录其退休理由是"契约测试按 sha256 钉住 script/style 原文"）。
4. `oa4rust/vitest.config.ts` — 保持阈值不变，但把 coverage include 的问题（原文 #18：不含 `.vue`）列为后续独立项，不在本次混改。

**让断言变行为的具体手法**：把"断言源码含某字符串"改为"挂载组件后断言 DOM 有 `role=region`/`aria-label`、点击后调用了 `GET /users/list`、列表渲染出 mock 的 N 行"；"裁撤功能不得回归"集中成一份 `routes-manifest.test.ts`（读路由表 + 页面清单数据，不读源码文本）。

**先做哪 50 条试点**：从 205 个 `readFileSync` 测试中优先选 `apps/desktop/src/views/` 下**已含运行时 mock** 的（如 R41），因为行为断言雏形已在；再挑 `apps/desktop/src/contracts/` 下 22 个里断言"重定向集合/a11y 结构"的——这两类最能在迁移后继续守住原本防的回归。

**如何度量"真覆盖"**：① 等价变更存活测试——改 class 顺序/换行/等价写法，迁移后的测试应仍绿；② 行为变异——把 mock 返回值或组件渲染条件改坏，测试应变红；③ 统计"读源码断言数"从 205 逐批下降的曲线，作为可量化进度指标。

**预计工作量**：harness + 50 条试点 **4–6 人日**；全量 205 条 **18–25 人日**（模式高度重复，可脚本辅助生成骨架，逐条 review 保留语义）。

#### 2.3 合并结论

前后端"契约转行为"合计"双 50 试点"约 **7–11 人日**（2–3 周），即可产出第一批真覆盖数据并验证"改行为才红、改写法不红"。这是原文 Top 5 第 1 条从口号变成可分阶段验收路线的关键一步；**优先级建议维持 S**，且应排在一切 UI 重构/格式化重生之前。
