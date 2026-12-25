# oa4rust

从零构建的 Rust 企业级 OA 后端（axum workspace），为桌面 Web、移动端提供统一 API。

## 开发环境

- Rust 1.85+（`Cargo.toml` `[workspace.package] rust-version`）
- PostgreSQL 14+
- 推荐使用 `rust-analyzer` 插件

## 快速开始

1. 克隆仓库
2. 复制 `.env.example` 到 `.env` 并配置数据库连接
3. 运行 `cargo run`

## 安全与质量门禁

- 浏览器会话 Cookie、CSRF 与代理部署：[`docs/security/browser-session-cookie.md`](docs/security/browser-session-cookie.md)
- RustSec 依赖审计与例外流程：[`docs/security/rustsec-audit.md`](docs/security/rustsec-audit.md)
- 后端验证：`cargo check --workspace --locked`、`cargo test --workspace --lib --locked`
- 前端验证：在仓库 `oa4rust/`（workspace 根）运行 `pnpm test && pnpm typecheck && pnpm lint:check && pnpm build`

### 本地复现 CI 核心测试（Linux 容器）

Windows 宿主因 printpdf 依赖的 mingw 链接上限无法运行 `cargo test`，判据以 CI
Ubuntu 为准。若本机有 Docker，可用一个装着 Rust 1.100.1 的容器复现 CI 的
`unit-tests`、`integration-tests` 两个 job 与 `quality` job 的三把字段清单门禁，
避免「改完只能等 CI 判」：

```bash
# 在容器内；DATABASE_URL 指向一个与容器网络互通的 PostgreSQL
export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>'
bash /workspace/oa4rust/backend/run-ci-tests-locally.sh
```

脚本按 CI 同构执行 `--migrate-only`、`cargo test --workspace --lib --no-fail-fast`
以及 integration 的三条命令；随后对 surface / cms_assemble_control / mcp_server
三份快照各跑一遍 `--check`（漂移即红）与 `--self-test`（注入改动必须红），
与 CI quality job 同构。日志落在 `$LOG_DIR`（默认 `/tmp/oa4rust-ci-local`）。
可用 `SKIP_MIGRATE=1` / `SKIP_INTEGRATION=1` / `SKIP_FIELDS=1` 跳过对应阶段。
脚本不内嵌任何主机、端口或凭据，工具链版本以 [`rust-toolchain.toml`](rust-toolchain.toml) 为准。

供应链扫描器由 CI 使用 Rust 1.88.0 运行；这与应用在 `[workspace.package]` 中声明的最低 Rust 版本是两个独立约束。

## 数据库可见跳过与强制真库（t276）

全仓约 408 处测试用例以 `if !is_db_available().await { return; }` 守卫真库依赖。
此前无库时守卫直接 `return`，`cargo test` 摘要不区分「跑过」与「跳过」——
**静默全绿（假绿）**。t276 起改为可见治理：

- **无库（默认）**：`is_db_available` 返回 `false` 前打印一次 `[DB SKIP]` 日志
  （含原因 + 检查方式，不含凭据），用例仍走「跳过不失败」语义。日志只给
  原因与检查方式，不逐条列「哪些用例被跳过」；默认被 libtest 捕获，需
  `cargo test -- --nocapture` 才可见。日志用进程级 `OnceLock` 去重，
  每个测试二进制只打印一次，不刷屏。
- **`DB_REQUIRED=1`**：库不可用时 `is_db_available` **panic**（报错说明
  `DATABASE_URL` 与检查方式，不含口令）→ 用例失败。CI 的 PG job（unit-tests /
  integration-tests）已设 `DB_REQUIRED=1`，库真不可用时不再假绿。
- **慢 CI 调探活窗口**：`DB_PROBE_TIMEOUT_SECS`（默认 2s）。CI service 冷启动
  较慢时可设 `DB_PROBE_TIMEOUT_SECS=5` 之类。
- **本地起库**：`export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>'`
  （如 Docker 起 `postgres:16` 映到 5432，或本地装 PG）。起库后
  跑 `cargo run -- --migrate-only`（同 CI）再 `cargo test`。

## 项目结构

```
oa4rust/backend/
├── Cargo.toml              # workspace 根
├── crates/
│   ├── shared/             # 共享基础设施（响应格式、错误处理、数据库）
│   ├── auth/               # 认证模块业务逻辑
│   └── personal/           # 个人设置模块
├── src/
│   └── main.rs             # 入口
├── migrations/             # 数据库迁移文件
├── scripts/                # 数据迁移脚本
├── deploy/                 # 部署配置
└── .env.example
```

## 端口

- Rust 服务：3000
