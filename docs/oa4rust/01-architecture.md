# 01 · 项目定位与整体架构

---

## 文档口径（2026-12-11 复核）

> 本册以当前仓库代码为唯一事实来源：后端 `oa4rust/backend`、桌面 `oa4rust/frontend`、移动 `oa4rust/mobile`；数字均标注取证口径。

| 项 | 现量 | 依据 |
|---|---|---|
| crate 口径 | `crates/` 下 71 个 crate（71 个 `Cargo.toml`），后端为单一 cargo workspace | `oa4rust/backend/crates/*/Cargo.toml` |
| 路由组装 | `create_app()` 内 65 处 `.merge()`，把各 crate 的 Router 合成一棵 axum 树 | `oa4rust/backend/src/lib.rs` |
| API 文档路由 | `/swagger-ui/` 已挂载，指向带缓存的 `/openapi.json` | `oa4rust/backend/src/main.rs`、`oa4rust/backend/crates/openapi` |

## 1. 项目定位

OA4Rust 是 Rust 实现的企业级 OA 平台：后端为单二进制 axum 服务，配套桌面 Web 端（Vue 3 + Vite）与移动端（uni-app）。核心定位：

1. **单二进制后端**：Rust（axum + tokio + PostgreSQL）承载全部业务 API、WebSocket 实时通道、MCP 工具服务与前端静态托管。
2. **统一契约**：所有接口返回统一响应信封 `ActionResult<T>`（`shared/src/response.rs`），路径与字段形状由 `oa4rust/tests/contracts/` 三端契约守卫对账。
3. **独立部署**：后端、桌面端、移动端同仓独立构建；运行所需外部依赖仅 PostgreSQL（Redis 可选）。

**现量（2026-12-11）**：`crates/` 下 71 个 crate，`create_app()` 内 65 处 Router `.merge()`；业务 handler 全量以 `/openapi.json` 为准。

## 2. 总体架构

```
                    ┌──────────────────────────────────────────────┐
                    │              浏览器 / 移动端 / MCP 客户端       │
                    └───────┬──────────────┬───────────────┬───────┘
                            │ Cookie 会话   │ WebSocket     │ JSON-RPC
                            ▼              ▼               ▼
   ┌─────────────────────────────────────────────────────────────────────┐
   │        oa4rust 单二进制（axum Router，监听地址读 OA4RUST_BIND_ADDR）  │
   │                                                                     │
   │  静态托管: frontend/dist/web（SPA 回退, OA4RUST_WEB_DIST 可覆盖）      │
   │  /openapi.json   /health   /ws/realtime[*]   /mcp（--http 时挂载）    │
   │                                                                     │
   │  中间件洋葱（外→内）:                                                  │
   │    trace → security_headers → cors → rate_limit                     │
   │      → csrf → auth(会话识别) → authorize(RBAC) → 业务 handler         │
   │                                                                     │
   │  lib.rs create_app(): 65 处 crate Router .merge() 成一棵 Router      │
   │  （构造需 64MB 栈，见 .cargo/config.toml /STACK 说明）                 │
   └──────────┬──────────────────────┬───────────────────┬───────────────┘
              │ deadpool-postgres     │ Redis（可选）      │ BlobStorage 抽象
              ▼                       ▼                   ▼
   ┌──────────────────┐   ┌──────────────────┐   ┌──────────────────────┐
   │ PostgreSQL 14+   │   │ Redis 7          │   │ Fs / Pg / Db 三实现   │
   │ （主库；MySQL 8   │   │ 会话存储 / 分布式 │   │ （shared/storage.rs， │
   │  经方言抽象兼容） │   │ 限流 / PubSub 总线│   │  storage_from_env）  │
   └──────────────────┘   └──────────────────┘   └──────────────────────┘
```

## 3. 三端 monorepo 组织

`oa4rust/` 是 pnpm workspace 根（`pnpm-workspace.yaml`：`frontend/apps/*`、`frontend/packages/*`、`mobile`），前后端共用一个目录但工具链独立：

| 端 | 技术 | 位置 | 职责 |
| --- | --- | --- | --- |
| 后端 | Rust（stable）/ axum / tokio / deadpool-postgres / utoipa | `oa4rust/backend/` | 全部业务 API、WebSocket、MCP、静态托管 |
| 桌面 Web | Vue 3.5 + Vite 8 + naive-ui + pinia + vue-query + unocss | `oa4rust/frontend/apps/desktop/` | 完整 OA 桌面端（`views/` 189 个文件） |
| 共享包 | TypeScript | `oa4rust/frontend/packages/{apis,sdk,ui,locales}/` | API 转发层 / 传输与状态 SDK / 组件与主题 / 多语言 |
| 移动端 | uni-app（Vue3 + Vite + TS） | `oa4rust/mobile/` | H5 / 微信小程序 / 原生 App，`pages.json` 注册 17 个页面 |
| 契约守卫 | vitest | `oa4rust/tests/contracts/` | 三端端点 × 后端注册路由对账 |
| E2E | Playwright | `oa4rust/e2e/` | 端到端流程（需 live 后端） |

**前端共享包分层**（移动端刻意只 `import type` 复用 SDK 类型，避免拖入桌面运行时与双份 Vue）：

- `@oa4rust/apis`：API 转发层（`create-request`、forwarders、覆盖率测试）。
- `@oa4rust/sdk`：`ApiClient`（401 自动 refresh 重试）、`app`、`auth`、`session`、`router`、`theme`、`i18n`、`websocket`、`widget`。
- `@oa4rust/ui`：共享组件 / 视图 / 主题（unocss）。
- `@oa4rust/locales`：多语言文案。

## 4. 后端 crate 体系

后端是 **71 个 crate 的 cargo workspace**（`crates/`），分四类（命名按 `assemble_control` / `service_processing` / `core_entity` 等职责约定）：

| 类别 | 命名模式 | 例子 | 说明 |
| --- | --- | --- | --- |
| 业务入口 crate | 模块名或 `*_assemble_control` / `*_service_processing` 等 | `auth`、`bbs_assemble_control`、`processplatform_assemble_surface` | 持 axum Router + handler，直接写 SQL（tokio-postgres） |
| 实体/表达 crate | `*_core_entity` / `*_core_express` | `organization_core_entity` | 领域模型与 DTO |
| 基础设施 | `shared`、`orm`、`auth`（部分）、`mcp_server`、`openapi`、`realtime`、`search`、`preview`、`signature` | 跨模块复用，不计入业务域统计 |
| 适配器 | `ldap`、`sms`、`captcha_store`、`jpush` | — | 外部系统对接 |

每个业务 crate 的标准内部结构（以 `bbs_assemble_control` 为例）：

```
crates/bbs_assemble_control/src/
├── lib.rs              # pub fn router(pool) -> Router，路由注册
├── routes.rs / u2.rs   # 路由表与 U2 波次实现
├── tests.rs            # 手写单测
└── tests_generated.rs  # 脚本生成的 handler 测试（tests_generated.rs）
```

**单一入口组装**：`backend/src/lib.rs` 的 `create_app()` 将 65 处 crate Router 链式 `.merge()`；`backend/src/main.rs` 负责：环境加载 → schema 脚本执行 → Redis 初始化（失败降级）→ LDAP 同步 worker（可选）→ `create_app` → 挂载 `/openapi.json` / `/mcp`（`--http`）→ 静态 SPA 托管 → 监听 `OA4RUST_BIND_ADDR`。

## 5. 关键架构决策（已定案，勿反复）

| 决策 | 内容 | 依据位置 |
| --- | --- | --- |
| 单二进制单 Router | 全部 crate 路由合并为一个 axum Router；中间件只在顶层挂一次，避免重复/遗漏 | `backend/src/lib.rs`、`shared/src/router.rs` |
| 主线程栈余量 | `create_app` 巨型 Router 构造实测需 ~336 KB 栈（2026-12-01 测量）；Windows 主线程默认仅 1 MB 偏紧，故用 `/STACK:67108864` 留足余量（Linux 默认 8 MB 本就够用）。测试改用显式 1 MB 栈线程，兼作栈用量棘轮 | `backend/.cargo/config.toml`、`lib.rs` cors_guard 测试 |
| 会话 = HttpOnly Cookie | 浏览器安全基线；Redis 优先存储，不可达降级内存+DB | `backend/docs/security/browser-session-cookie.md` |
| 统一响应信封 | `ActionResult<T>`：`data/type/message/date/spent/size/count/position(/prompt)`，`None` 字段跳过序列化 | `shared/src/response.rs` |
| SQL 方言最小抽象 | 只抽象占位符/类型转换/引号/ILIKE 等实际用到的差异；PG 为主，MySQL 经 rewriter 兼容 | `shared/src/db/dialect.rs`、`2026-08-18-sql-dialect-abstraction.md` |
| schema 脚本内嵌启动 | 启动时自动跑幂等 SQL 脚本（`NNN_desc.sql`，忽略 `*_rollback.sql` 与 `archive/`），支持 `--migrate-only` | `shared/src/migrate.rs` |
| 桩零容忍 | 用脚本静态扫描 stub_/Null 桩计数，产物作为单一信息源文档 | `oa4rust/backend/scripts/` |

## 6. 部署与运行

- 监听地址：`OA4RUST_BIND_ADDR`（`backend/src/main.rs`），默认值见源码。
- 运行配置：`DATABASE_URL` 等环境变量，清单见 `docs/oa4rust/05-environment.md`。
- 静态托管：`frontend/dist/web`（`OA4RUST_WEB_DIST` 可覆盖）。
- 部署模板：`backend/deploy/`（nginx 反代模板）；许可证归属见仓库根 README。
