# OA4Rust 项目文档

> 本目录是 OA4Rust（`oa4rust/`）的统一文档入口，覆盖项目定位、架构、模块、接口、流程、环境、运行、示例、FAQ、维护约定与轮次进度。
> 所有内容基于当前代码实测梳理（2026-10-26 快照，2026-11-15 现量复核）。全仓唯一权威现量入口为 `docs/work/cross/ops/2026-11-14-001-current-state.md`（2026-11-15 复核），分册与本文若与现量冲突，以该文件为准。路径引用均以仓库根（`fakeToys/`）为基准。

## 文档导航

| 分册 | 内容 | 对应问题 |
| --- | --- | --- |
| [01-架构.md](01-架构.md) | 项目定位与整体架构 | 这是什么项目？怎么组织的？ |
| [02-模块.md](02-模块.md) | 模块划分与核心功能 | 71 个 crate（现量复核：backend/Cargo.toml:100-172） / 三端各负责什么？ |
| [03-数据与API.md](03-数据与API.md) | 关键数据结构与接口说明 | 响应信封、错误类型、核心 API 路径 |
| [04-流程.md](04-流程.md) | 主要业务流程 | 登录、审批、IM、部署回滚等全链路 |
| [05-环境.md](05-环境.md) | 环境依赖与配置 | 数据库 / Redis / 环境变量清单 |
| [06-安装与运行.md](06-安装与运行.md) | 安装与运行方式 | 从零到跑通三端的操作步骤 |
| [07-示例.md](07-示例.md) | 典型使用示例 | 登录调用、审批、WebSocket、MCP 示例 |
| [08-常见问题.md](08-常见问题.md) | 常见问题与注意事项 | 64MB 栈、CSRF 403、Cookie 跨域等坑 |
| [09-维护.md](09-维护.md) | 后续维护与更新约定 | 门禁命令、文档同步、审计节奏 |
| [10-进度.md](10-进度.md) | 轮次进度快照 | 当前做到哪一轮？如何接续？ |

## 30 秒速览

- **OA4Rust = 企业级 OA 系统（三端一体）**：Rust（axum + tokio）后端 + Vue3 桌面 Web + uni-app 移动端；项目独立交付，从未上线、无存量包袱。
- **三端 monorepo**：`oa4rust/backend/`（Rust axum workspace，71 crates，单二进制；现量复核：backend/Cargo.toml:100-172）、`oa4rust/frontend/`（Vue3 桌面 Web + 共享包）、`oa4rust/mobile/`（uni-app：H5 / 微信小程序 / App）。
- **实现进度**：71 个成员 crate 已全部真实化（`done`，无桩），2645 个真实 handler（现量复核：docs/work/cross/ops/2026-11-14-001-current-state.md:165）；跟踪文件为 `docs/work/oa4rust/notes/2026-11-08-011-oa4rust-endpoint-inventory.md`（脚本自动生成，单一信息源），现量以 `docs/work/cross/ops/2026-11-14-001-current-state.md` 为准。
- **运行形态**：单进程监听 `:3000`，启动时自动执行幂等 SQL 结构变更（顶层 227 个 `.sql` 文件：121 正向 + 106 回滚，另有 `archive/` 归档；现量复核：backend/migrations 目录实测），默认同时托管前端静态产物（SPA 回退）；可选 `--http` 挂载 MCP 端点 `/mcp`；WebSocket 实时通道 `/ws/realtime`。
- **依赖**：PostgreSQL 14+（主库，MySQL 8 经方言抽象兼容）；单实例部署：会话内存 + PostgreSQL 持久化、限流进程内计数，不再依赖外部缓存（现量复核：backend/src/main.rs:106-110）。
- **许可**：AGPL-3.0-or-later（见各源码文件头）。

## 一图看懂目录

```
fakeToys/
├── docs/projects/oa4rust/ # ← 本文档集
└── oa4rust/
    ├── backend/           # 🦀 Rust 后端（axum workspace，71 crates；现量复核：backend/Cargo.toml:100-172）
    │   ├── crates/        #    业务/实体/基础设施 crate
    │   ├── src/           #    单二进制入口（main.rs / lib.rs）
    │   ├── migrations/    #    227 个顶层 SQL 变更脚本（121 正向 + 106 回滚；历史归档在 archive/；现量复核：backend/migrations 目录实测）
    │   ├── deploy/        #    nginx 反代模板 + 早期灰度切流脚本（历史归档）
    │   └── docs/          #    审计 / 实现进度 / 运维与安全文档
    ├── frontend/          # 🖥️ 桌面 Web（apps/desktop）+ 共享包（packages/{apis,sdk,ui,locales}）
    ├── mobile/            # 📱 uni-app 移动端（17 页面，H5/微信小程序/App；现量复核：mobile/src/pages.json）
    ├── tests/contracts/   # 三端 API 契约守卫（vitest）
    ├── e2e/               # Playwright E2E（需 live 后端）
    └── vendor/            # Windows 本机 GNU 工具链（不入 git，README 可复现）
```

---

## 2026-11-14 现量补记

本节记录 2026-10-26 快照之后的变化；上文各分册若与本节冲突，**以本节为准**。

| 面 | 现量 | 来源 |
| --- | --- | --- |
| 编译期联网 | `utoipa-swagger-ui` 两处启用 `vendored` feature，build 脚本改走内嵌 zip；`cargo check -p openapi --offline` 通过 | `oa4rust/backend/Cargo.toml`、`Cargo.lock` |
| 旧绕法 | 「从别的 `target/debug/build/.../out/` 拷 Swagger UI zip」已作废，不要再写进运行手册 | 交接文档 P2-1 |
| 交付台账 | `x_portal` 共享读臂（P0-1）业务无新需求，整条关闭；本地环境债（P2-1）三条关闭 | `oa4rust/docs/plans/handoff-2026-11-08.md` §4 |
| crate 口径 | `[workspace].members` 为 **71**；连同根包共 **72** 个 `Cargo.toml`（现量复核：backend/Cargo.toml:100-172） | `oa4rust/backend/Cargo.toml` |
| 移动端 | `mobile` 仍含 H5 与微信小程序双构建（`dev:mp-weixin` 仍在）；移除小程序端的是 **laiyipao**，不是本项目的 mobile | `oa4rust/mobile/package.json` |

P0-1 关闭的是「要不要新增共享读臂」这个新需求，**不是**删归属门：两条端点
`creator = 会话人 OR is_admin`、NULL fail-closed 的判据仍在。将来业务真提共享范围，
另立新需求条目，不重开 P0-1。

### Swagger UI（2026-11-15 补记）

`/swagger-ui/` 已挂载，指向既有的 `/openapi.json`。实现刻意不用
`SwaggerUi::url("/openapi.json", ApiDoc::openapi())`：那个形状会再注册一条
`/openapi.json` 路由，与 `src/main.rs` 里带 `OnceLock` 缓存的 handler 重叠，
`Router::merge` 会直接 panic，还会在启动时第二次生成 4733 个 path item。
现在用 `Config::new(["/openapi.json"])` 只把页面指向既有端点，文档本体仍走缓存。
行为面 3 支 Rust 测试钉住：裸路径补斜杠、页面可取、静态资源可取、
初始化脚本指向 `/openapi.json`、SwaggerUi 单独成 Router 时不带文档路由。
