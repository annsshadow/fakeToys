# OA4Rust 项目文档

> 本目录是 OA4Rust（`oa4rust/`）的统一文档入口，覆盖项目定位、架构、模块、接口、流程、环境、运行、示例、FAQ、维护约定与轮次进度。
> 所有内容基于当前分支 HEAD（`24e0da31f`，2026-12-22）代码实测梳理。**当前代码是唯一事实来源**；`docs/work/cross/ops/2026-11-14-001-current-state.md` 是 2026-11-15 历史快照（快照分支 `docs/ledger-l330-closure`），仅作历史参考，与 HEAD 冲突时以代码为准。路径引用均以仓库根（`fakeToys/`）为基准。

## 文档导航

| 分册 | 内容 | 对应问题 |
| --- | --- | --- |
| [01-架构.md](01-架构.md) | 项目定位与整体架构 | 这是什么项目？怎么组织的？ |
| [02-模块.md](02-模块.md) | 模块划分与核心功能 | 74 个 crate（`backend/Cargo.toml`） / 三端各负责什么？ |
| [03-数据与API.md](03-数据与API.md) | 关键数据结构与接口说明 | 响应信封、错误类型、核心 API 路径 |
| [04-流程.md](04-流程.md) | 主要业务流程 | 登录、审批、IM、部署回滚等全链路 |
| [05-环境.md](05-环境.md) | 环境依赖与配置 | 数据库 / 环境变量清单 |
| [06-安装与运行.md](06-安装与运行.md) | 安装与运行方式 | 从零到跑通三端的操作步骤 |
| [07-示例.md](07-示例.md) | 典型使用示例 | 登录调用、审批、WebSocket、MCP 示例 |
| [08-常见问题.md](08-常见问题.md) | 常见问题与注意事项 | 64MB 栈、CSRF 403、Cookie 跨域等坑 |
| [09-维护.md](09-维护.md) | 后续维护与更新约定 | 门禁命令、文档同步、审计节奏 |
| [10-进度.md](10-进度.md) | 轮次进度快照 | 当前做到哪一轮？如何接续？ |

## 30 秒速览

- **OA4Rust = 企业级 OA 系统（三端一体）**：Rust（axum + tokio）后端 + Vue3 桌面 Web + uni-app 移动端；项目独立交付，从未上线、无存量包袱。
- **三端 monorepo**：`oa4rust/backend/`（Rust axum workspace，74 crates，单二进制；`backend/Cargo.toml`）、`oa4rust/frontend/`（Vue3 桌面 Web + 共享包 `{apis,core,sdk,ui,locales}`）、`oa4rust/mobile/`（uni-app：H5 / 微信小程序 / App）。
- **实现进度**：74 个 workspace 成员 crate；handler / 端点数以运行时 `/openapi.json` 为准，历史台账 `docs/work/oa4rust/notes/2026-11-08-011-oa4rust-endpoint-inventory.md` 仅供追溯，不把历史数字当作当前真值。
- **运行形态**：单进程监听 `OA4RUST_BIND_ADDR`（默认 `0.0.0.0:3000`），启动时自动执行幂等 SQL 结构变更（顶层 245 个 `.sql` 文件：130 正向 + 115 回滚，另有 `archive/` 归档；`backend/migrations/` 实测），默认托管前端静态产物（SPA 回退）；`--http` 挂载 MCP 端点 `/mcp`；WebSocket 实时通道 `/ws/realtime`；自动化 Webhook 投递 worker 随主进程启动。
- **依赖**：PostgreSQL 14+（主库，MySQL 8 经方言抽象兼容）；单实例部署：会话内存 + PostgreSQL 持久化、限流进程内计数，不依赖外部缓存（`backend/src/main.rs:146-150`）。
- **许可**：AGPL-3.0-or-later（见各源码文件头）。

## 一图看懂目录

```
fakeToys/
├── docs/projects/oa4rust/ # ← 本文档集
└── oa4rust/
    ├── backend/           # 🦀 Rust 后端（axum workspace，74 crates；backend/Cargo.toml）
    │   ├── crates/        #    业务/实体/基础设施 crate
    │   ├── src/           #    单二进制入口（main.rs / lib.rs）
    │   ├── migrations/    #    245 个顶层 SQL 变更脚本（130 正向 + 115 回滚；历史归档在 archive/；backend/migrations 实测）
    │   ├── deploy/        #    nginx 反代模板 + 早期灰度切流脚本（历史归档）
    │   └── docs/          #    审计 / 实现进度 / 运维与安全文档
    ├── frontend/          # 🖥️ 桌面 Web（apps/desktop）+ 共享包（packages/{apis,core,sdk,ui,locales}）
    ├── mobile/            # 📱 uni-app 移动端（17 页面，H5/微信小程序/App；现量复核：mobile/src/pages.json）
    ├── tests/contracts/   # 三端 API 契约守卫（vitest）
    ├── e2e/               # Playwright E2E（需 live 后端）
    └── vendor/            # Windows 本机 GNU 工具链（不入 git，README 可复现）
```

---

## 2026-12-22 现量补记（HEAD `24e0da31f`）

本节以 HEAD 代码为准，记录与早期快照的差异；各分册若与本节冲突，以代码为准。

| 面 | 现量 | 来源 |
| --- | --- | --- |
| 编译期联网 | `utoipa-swagger-ui` 两处启用 `vendored` feature，build 脚本改走内嵌 zip；`cargo check -p openapi --offline` 通过 | `oa4rust/backend/Cargo.toml`、`Cargo.lock` |
| 旧绕法 | 「从别的 `target/debug/build/.../out/` 拷 Swagger UI zip」已作废，不要再写进运行手册 | 交接文档 P2-1 |
| 交付台账 | `x_portal` 共享读臂（P0-1）业务无新需求，整条关闭；本地环境债（P2-1）三条关闭 | `oa4rust/docs/plans/handoff-2026-11-08.md` §4 |
| crate 口径 | `[workspace].members` 为 **74**（`crates/` 下 74 个 crate）；连同根包共 75 个 `Cargo.toml` | `oa4rust/backend/Cargo.toml` |
| 迁移脚本 | 顶层 245 个 `.sql` = 130 正向 + 115 `*_rollback.sql`，最大正向编号 128；15 个正向脚本无配对回滚 | `oa4rust/backend/migrations/` |
| `shared` 拆分 | `shared` 为转发 facade，实现在 `shared_db` / `shared_http` / `shared_testkit`；`shared::*` 导入路径保持不变 | `oa4rust/backend/crates/shared/src/lib.rs` |
| 前端共享包 | 新增 `@oa4rust/core`（框架无关 ApiClient / 类型 / WebSocket / SSE / BPMN）；`@oa4rust/sdk` 为 Vue 绑定并保留 `@oa4rust/sdk/core` 兼容层 | `oa4rust/frontend/packages/{core,sdk}/package.json` |
| 自动化 Webhook 投递 | 生产 outbox worker + HMAC-SHA256 签名 + DenyPrivate SSRF 防护 + 持久化真 kill switch（`automation.global_enabled`）+ 优雅停机排空 | `oa4rust/backend/crates/processplatform_service_processing/src/automation_outbox.rs`、`backend/docs/security/automation-webhook-outbox.md` |
| 迁移回滚入口 | `--rollback-to <version>` 默认 dry-run，`--rollback-to <version> --apply` 执行；启动仍只自动应用正向脚本 | `oa4rust/backend/src/main.rs:83-126`、`crates/shared_db/src/migrate.rs` |
| 移动端 | `mobile` 含 H5 / 微信小程序 / App 构建（`dev:h5` / `dev:mp-weixin` / `dev:app`），`pages.json` 注册 17 个页面路由 | `oa4rust/mobile/package.json`、`mobile/src/pages.json` |

P0-1 关闭的是「要不要新增共享读臂」这个新需求，**不是**删归属门：两条端点
`creator = 会话人 OR is_admin`、NULL fail-closed 的判据仍在。将来业务真提共享范围，
另立新需求条目，不重开 P0-1。

### Swagger UI（2026-11-15 补记）

`/swagger-ui/` 已挂载，指向既有的 `/openapi.json`。实现刻意不用
`SwaggerUi::url("/openapi.json", ApiDoc::openapi())`：那个形状会再注册一条
`/openapi.json` 路由，与 `src/main.rs` 里带 `OnceLock` 缓存的 handler 重叠，
`Router::merge` 会直接 panic，还会在启动时第二次生成 4733 个 path item。
现在用 `Config::new(["/openapi.json"])` 只把页面指向既有端点，文档本体仍走缓存；4733 个 path item 为 `main.rs:50` 源码注释所记的生成规模，实时值以 `/openapi.json` 为准。
行为面 3 支 Rust 测试钉住：裸路径补斜杠、页面可取、静态资源可取、
初始化脚本指向 `/openapi.json`、SwaggerUi 单独成 Router 时不带文档路由。
