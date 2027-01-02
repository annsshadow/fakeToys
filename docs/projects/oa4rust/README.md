# OA4Rust 项目文档

> 本目录是 OA4Rust（`oa4rust/`）的统一文档入口，覆盖定位、架构、模块、接口、流程、环境、运行、示例、FAQ、维护约定与进度快照。
> **本轮口径（2027-01-03）**：以仓库基线 `cfa7cd65a`（`cfa7cd65a14a10cc7451adf405dc2b4095964ebf`，2027-01-03）工作树内的 `oa4rust/` 源码、配置、脚本与 CI 为准，做静态核对。前版文档基于旧 HEAD `24e0da31f`（2026-12-22），其中 crate/迁移/前端页面/CI 等数字已过期，本轮全部重算；**当前代码是唯一事实来源**。`docs/work/` 下的旧快照仅作历史参考，与 HEAD 冲突时以代码为准。路径以 `fakeToys/` 仓库根为基准。
> **实测边界**：本轮未安装 `oa4rust/node_modules`，也没有可用构建产物（`backend/target` 缺失），因此未重新执行 Rust/前端测试或构建；文中测试、覆盖率、CI 通过情况均为**静态计数或引用仓库内配置/注释**，不冒充本轮实跑结果。

## 文档导航

| 分册 | 内容 | 对应问题 |
| --- | --- | --- |
| [01-架构.md](01-架构.md) | 项目定位与整体架构 | 这是什么项目？怎么组织的？ |
| [02-模块.md](02-模块.md) | 模块划分与核心功能 | 75 个 workspace crate 与三端各负责什么？ |
| [03-数据与API.md](03-数据与API.md) | 关键数据结构与接口说明 | 响应信封、错误类型、会话、核心 API 路径 |
| [04-流程.md](04-流程.md) | 主要业务流程 | 登录、审批、IM 实时、存储、迁移、部署回滚、MCP |
| [05-环境.md](05-环境.md) | 环境依赖与配置 | 工具链版本、环境变量清单、外部依赖 |
| [06-安装与运行.md](06-安装与运行.md) | 安装与运行方式 | 从零到跑通三端的操作步骤与当前有效命令 |
| [07-示例.md](07-示例.md) | 典型使用示例 | 登录调用、审批、WebSocket、MCP、新增 API |
| [08-常见问题.md](08-常见问题.md) | 常见问题与注意事项 | 栈、CSRF 403、Cookie、迁移校验和等坑 |
| [09-维护.md](09-维护.md) | 后续维护与更新约定 | 门禁、CI、文档同步、审计节奏 |
| [10-进度.md](10-进度.md) | 进度快照（2027-01-03） | 当前代码面有哪些能力？近期变更是什么？ |

## 30 秒速览（基线 `cfa7cd65a`）

- **OA4Rust = 企业级 OA 系统（三端同仓）**：Rust（axum 0.8 + tokio）后端 + Vue 3 桌面 Web + uni-app **H5** 移动端。项目独立交付；按项目既定口径从未上线，无 Java 存量系统切换包袱。
- **monorepo**：`oa4rust/backend/`（单一 cargo workspace：`crates/` 下 **75** 个成员 crate + 根包 `oa4rust`，共 76 个 Cargo 包，产出单二进制）；`oa4rust/frontend/`（唯一应用 `apps/desktop`，共享包 `{apis,core,sdk,ui,locales}`）；`oa4rust/mobile/`（`@oa4rust/mobile`，uni-app；**当前只保留 H5 目标**，`dev:h5`/`build:h5`）。
- **后端装配**：`backend/src/lib.rs` 的 `create_app()` 内 **65** 处 Router `.merge()`；同时存在两套数据库访问：主流业务 crate 用 deadpool-postgres `Pool`（tokio-postgres），多个 `*_core_entity` 与 `query_express`、`cms_express` 等使用同库的 SeaORM `DatabaseConnection`。
- **运行形态**：单进程监听 `OA4RUST_BIND_ADDR`（默认 `0.0.0.0:3000`）；启动时自动执行幂等 SQL 迁移（顶层 **249** 个 `.sql` = **132** 正向 + **117** 回滚；`archive/` 另有 5 个文件不参与自动迁移；最大正向编号 `130_general_approval.sql`）；默认托管 `frontend/dist/web`（`OA4RUST_WEB_DIST` 可覆盖，SPA 回退）；`--http` 额外挂载 MCP 端点 `/mcp`；WebSocket `/ws/realtime`、`/ws/realtime/room/{room_id}` 及其 `/stats`；自动化 Webhook outbox worker 随主进程启动。
- **API 文档**：`/openapi.json`（OnceLock 缓存）与 `/swagger-ui/`；`crates/openapi/src/lib.rs` 生成头标注 **3260 path items / 29 tags**（`src/main.rs` 注释中的 4733 是历史数字，不代表当前生成物）。
- **MCP**：`ToolBridge` 只对外暴露人工审定的 **65** 个工具（`tool_catalog.rs` 注释与 `CURATED_TOOLS`；按类别 system 7 / auth 25 / identity 9 / content 9 / business 15），内部路由仍保留完整路由表；HTTP `/mcp` 仅 `--http` 时挂载。
- **依赖**：PostgreSQL 14+ 为主库（`docker-compose.yml` 用 `postgres:14`）；MySQL 8 为可选方言兼容；单实例部署：会话内存 + PostgreSQL 持久化，限流进程内滑动窗口，不依赖外部缓存。
- **许可**：AGPL-3.0-or-later（源码文件头 SPDX）。

## 关键计数与证据（2027-01-03 静态核对）

| 面 | 现量 | 证据命令（在仓库根或注明目录执行） |
| --- | --- | --- |
| workspace 成员 | **75** | `awk '/^members = \[/{f=1;next} /^\]/{f=0} f && /"crates\//{n++} END{print n}' oa4rust/backend/Cargo.toml`；与 `find oa4rust/backend/crates -mindepth 2 -maxdepth 2 -name Cargo.toml \| wc -l` 一致 |
| Cargo 包总数 | **76** | `find oa4rust -name Cargo.toml -not -path '*/node_modules/*' -not -path '*/target/*' \| wc -l`（75 成员 + 1 根包）；`node scripts/check-warnings.mjs --list` 的 rust 项也显示 76 |
| `create_app` 路由合并 | **65** 处 `.merge(` | `grep -c '\.merge(' oa4rust/backend/src/lib.rs` |
| 迁移脚本（顶层） | **249** = 132 正向 + 117 `_rollback.sql` | `cd oa4rust/backend/migrations && ls *.sql \| wc -l; ls *_rollback.sql \| wc -l` |
| 归档 SQL | `archive/` 5 个 | `find oa4rust/backend/migrations/archive -name '*.sql' \| wc -l` |
| 桌面视图目录 | **250** 个文件 = 33 `.vue` + 217 `.ts`（其中 203 个 `*.test.ts`、14 个非测试辅助 `.ts`） | `find oa4rust/frontend/apps/desktop/src/views -type f \| sed 's/.*\.//' \| sort \| uniq -c` |
| 桌面路由表 | 37 条 `path:` 记录 / 36 个命名路由 / 35 条挂组件路由（AppShell 下 31 个业务子页） | `grep -c "path: '" oa4rust/frontend/apps/desktop/src/main.ts`；详见 02、03 |
| 移动端页面 | `pages.json` 注册 **17** 条，`src/pages/` 16 个页面目录；仅 H5 目标 | `oa4rust/mobile/src/pages.json`、`oa4rust/mobile/package.json` |
| 前端测试文件 | `oa4rust` 下 573 个 `*.test.ts`（不含 node_modules/dist）：desktop src 308、packages 84、mobile src 152、其余 29 | `find oa4rust -name '*.test.ts' -not -path '*/node_modules/*' -not -path '*/dist/*' \| wc -l` |
| Rust 测试属性 | 1322 个 `#[test]` + 6168 个 `#[tokio::test]`，共 **7490** 处属性（含生成的 handler 测试；不等于实跑用例数）；`#[ignore` 起始行 249 | `cd oa4rust/backend && grep -rE '^\s*#\[test\]' src crates tests --include='*.rs' \| wc -l` 等，见 10 |
| OpenAPI 生成物 | **3260** path items / 29 tags（生成头） | `sed -n '1,6p' oa4rust/backend/crates/openapi/src/lib.rs`；运行时以 `/openapi.json` 为准 |
| MCP 可见工具 | **65**（白名单），生成路由定义 3270 条 | `oa4rust/backend/crates/mcp_server/src/tool_catalog.rs`、`generated_routes.rs`（`grep -c tool_name: ...`） |
| 仓库 CI 工作流 | `.github/workflows/` 共 15 个；oa4rust 直接相关 `oa4rust-ci.yml`、`oa4rust-web.yml`，另有全仓 `supplychain-security.yml`、`warnings-gate.yml`、`docs.yml` 等 | `ls .github/workflows` |
| 告警门禁条目 | `scripts/check-warnings.mjs --list` 共 **19** 项 | `node scripts/check-warnings.mjs --list \| wc -l` |

## 一图看懂目录

```
fakeToys/
├── docs/projects/oa4rust/        # ← 本文档集（11 篇）
├── packages/shared-pc-theme/     # 桌面/H5 共享 GLASS 主题层（@shared-pc/theme，被 vite alias 引用）
└── oa4rust/                      # pnpm workspace 根（@oa4rust/mobile 等）
    ├── backend/                  # 🦀 Rust 后端：根包 oa4rust + crates/ 75 个成员
    │   ├── Cargo.toml            #    根包定义 + [workspace] members=75
    │   ├── rust-toolchain.toml   #    channel = 1.100.1（rustfmt、clippy）
    │   ├── src/                  #    main.rs / lib.rs / facade.rs / pub_uses.rs
    │   ├── crates/               #    75 个 crate（facade/core_entity/业务/基础设施）
    │   ├── migrations/           #    249 个顶层 SQL（132 正向 + 117 回滚）+ archive/（5 个）
    │   ├── scripts/              #    35 个脚本（生成器、列扫描、schema_diff、压测等）
    │   ├── tests/                #    36 个顶层条目（含 behavior_comparison/ 等）
    │   ├── deploy/               #    nginx 反代模板与早期灰度/演练脚本
    │   └── docs/                 #    audits/（150 个顶层条目：149 个文件 + `artifacts/` 1 个子目录；递归 166 个文件，其中 149 个 `.md`） / security / ops / plans / brainstorms / solutions
    ├── frontend/
    │   ├── apps/desktop/         #    Vue 3 + Vite 8 桌面 Web（@oa4rust/desktop）
    │   ├── packages/{apis,core,locales,sdk,ui}/
    │   └── dist/web/             #    构建产物目录（pnpm build 输出；不入 git）
    ├── mobile/                   # 📱 uni-app H5 移动端（@oa4rust/mobile，当前仅 H5）
    ├── tests/                    # contracts 守卫 + a11y + ignored_tests_allowlist.list
    ├── e2e/                      # Playwright live E2E（需后端+数据库）
    ├── e2e-mocked/               # Playwright mocked specs（根 playwright.mocked.config.ts）
    ├── scripts/                  # generate-api-tests.ts、silent-failure-scan.mjs 等
    ├── docs/                     # FAQ.md、ops/、plans/、reports/、audits/、slim-refactor/
    ├── vendor/                   # Windows 本机 GNU 工具链（不入 git）
    └── vitest.config.ts / playwright*.ts / biome.json / pnpm-workspace.yaml
```

## 相对前版（2026-12-22）的主要更正

| 主题 | 前版写法（已证伪/过期） | 基线 `cfa7cd65a` 现量 |
| --- | --- | --- |
| crate 数 | 旧稿口径不一（早期资料曾流传更小的过期数字），本文档集前版已改为 75；但源码注释里仍有 96/80 的旧说法 | workspace members 与 `crates/` 目录均为 **75**；根包另计为第 76 个 Cargo 包；以清单与目录为准，不信注释里的历史数字 |
| 数据访问 | “ORM 早期抽象、多数业务 crate 已直用 tokio-postgres” | **双栈并存**：deadpool-postgres + SeaORM（18 个 crate 依赖 sea-orm，`crates/orm` 为 SeaORM 共享层）；`create_app` 显式创建 `SeaORM DatabaseConnection` 并注入多个 router |
| 移动端 | H5 / 微信小程序 / App 三构建，`dev:mp-weixin`、`build:app` | **仅 H5**：`package.json` 只保留 `dev`/`dev:h5`/`build`/`build:h5`/`test`/`test:coverage`/`typecheck`；小程序/App 脚本已移除。`mobile/README.md` 自述也如此（其路径措辞有旧残留） |
| 桌面视图 | README 236 文件（32 vue + 204 ts）或 02 的 240 文件（32 vue） | **250** 文件 = 33 `.vue` + 217 `.ts`（203 个测试 + 14 个辅助）；样式引入 Tailwind v4 令牌 o2-design.css + GLASS 桥接 pct-bridge.css |
| 桌面依赖 | 仅列 naive-ui/pinia/vue-query/unocss | 另含 `tailwindcss 4.3.5`、`motion-v 2.13.0`、`lucide-vue-next 1.0.0`、`vue-sonner 2.0.9`、`@vueuse/core 15.1.0`；Vite `^8.3.5`、Vue `^3.5.13`、vue-router `^5.5.3` |
| 迁移脚本 | 247 = 131 + 116，最大 129 | **249 = 132 + 117**，最大正向 `130_general_approval.sql`；未配对早期脚本仍为 15 个；版本表实名 `schema_migrations`，带 sha256 校验和漂移拒绝 |
| OpenAPI 规模 | “4733 个 path item”当作现量 | 生成物 `crates/openapi/src/lib.rs` 头：**3260 path items / 29 tags**；4733 只保留为 `main.rs` 历史注释 |
| MCP 面 | 暗示把后端全部路由包装成工具 | `ToolBridge` 仅暴露人工审定的 **65** 个工具；生成路由定义 3270 条只作内部候选清单 |
| 中间件链 | authorize → timeout → handler | authorize → timeout → **panic_guard** → handler（最外 body_limit，另有 MCP 独立同构层） |
| CI | `oa4rust-supply-chain.yml`；oa4rust-ci 12 个 job | `oa4rust-ci.yml` **14** 个 job（新增 `changes`、`ignored-tests-gate` 等）；`oa4rust-web.yml` 4 个 job；供应链改为全仓 `supplychain-security.yml`；`oa4rust-web` 的 lint 不再是 CI 门禁 |
| 告警门禁 | 20 项 | `node scripts/check-warnings.mjs --list \| wc -l` = **19** 项 |
| 路由/示例 | 文档示例的 `/sso`、`/sso/encrypt` 等 | 实际为 `/authentication/sso`、`/authentication/sso/encrypt` 等；另有只读 canonical `/api/v2/*` 门面；详见 03/07 |

## Swagger UI 与离线构建（保留仍有效的说明）

- `/swagger-ui/` 指向既有 `/openapi.json`（`Config::new(["/openapi.json"])`），刻意不使用 `SwaggerUi::url("/openapi.json", ApiDoc::openapi())`：后者会再注册同名路由导致 `Router::merge` panic，并重复生成文档。
- `utoipa-swagger-ui = { version = "10", features = ["axum", "vendored"] }`，构建走 vendored 资源；仓库根 `oa4rust/backend/swagger-ui-v5.17.12.zip` 亦在树内。旧“从别的 target/debug/build 拷 zip”的绕法已作废。
- 其余分册如与本页数字冲突，以本页 2027-01-03 口径与源代码为准。