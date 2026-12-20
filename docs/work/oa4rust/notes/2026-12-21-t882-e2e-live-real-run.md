# t882 — oa4rust e2e-live 本地起栈实跑

- 任务：t882（round4 排序 #1「只缺一次真实跑通」）
- 日期：2026-12-21
- 范围：`oa4rust/`（e2e 环境/文档），未改产品代码

## 结论

本地一次性 PG + 当前源码编译后端 + vite dev，实跑 `playwright test --project=live-chromium`：
**46 passed / 17 skipped / 0 failed（exit=0）**，与 CI run 50260983637 一致。
round3 调研所说「只缺一次真实跑通」在本地完成，无产品缺陷、无测试过时、无种子缺失。

## 关键发现：首轮 7 失败全部源于过期预编译 exe（环境问题）

首轮用仓库里现成的 `target/release/oa4rust.exe` 起后端，得 39 passed / 17 skipped / **7 failed**。
逐条取证后 7 条全为同一根因——**二进制过期**，不是产品缺陷：

| 失败 | 现象 | 根因 |
|---|---|---|
| 6 条（live-gui-expanded ×3、r11-five-flows ×3） | `assertNo404OrServerErrors` 抓到 `404 /oa4rust-api/message/assemble/communicate/message/inbox/unread/count` 与 `inbox/paging/1/size/5` | 旧 exe 不含 12/14 补挂的 `message_assemble_communicate::router`（`backend/src/lib.rs:136`） |
| 1 条（r11 审批提交） | `POST /task/e2e-task-pending/complete` → 500，日志 `panicked at processplatform_service_processing/src/lib.rs:3890: error retrieving column activity_token: error deserializing column 4` | 旧 exe 的反序列化 bug，12/14 后源码已修 |

判定证据链：
1. `Get-Item target/release/oa4rust.exe`.LastWriteTime = **12/10 04:19**；`backend/src/lib.rs`、`message_assemble_communicate/src/routes.rs` mtime = **12/14 22:23**（挂载修订 12/14）。exe 比源码旧 4 天。
2. 路由在 crate 内确实注册（`routes.rs:79-81`）、也确实 merge 进 `create_app`（`lib.rs:136`）；CI 上同套件 46 passed 证明当前源码行为正确。
3. 旧 exe 直连（正确 credential 登录 200 后）两条 inbox 路由仍 **404**；重新 `cargo build --release --bin oa4rust`（12/21 01:14，exit=0）后重启，同两条路由 **200**。
4. 用新 exe 重跑全套 → **46 passed / 17 skipped / 0 failed（exit=0）**，7 条失败全部消失，含 500 那条（新源码 activity_token 反序列化已修）。
5. 种子 SQL 与 CI workflow 逐字相同（workflow `:184-211`），排除种子问题。

## 起栈与复现步骤（Windows 本机）

```powershell
# 1) 一次性 PG16（回环 + 占位口令，回环+占位口令合规）
docker run -d --name t882-pg -e POSTGRES_USER=oa4rust -e POSTGRES_PASSWORD=password `
  -e POSTGRES_DB=oa4rust -p 55482:5432 postgres:16-alpine
# 等 pg_isready

# 2) 迁移（当前源码编译的 exe，--migrate-only）
$env:DATABASE_URL='postgres://oa4rust:password@127.0.0.1:55482/oa4rust'
$env:DATABASE_DIALECT='postgres'
& oa4rust\backend\target\release\oa4rust.exe --migrate-only   # 385 张表

# 3) 种子：运行时随机口令 + python bcrypt（口令不回显/不入库/不进 note）
#    auth_person/auth_role/auth_person_role（credential=e2e-admin，unique_id=e2e-admin）
#    x_org_unit(e2e-unit) + x_org_person×3
#    x_task(e2e-task-pending) + x_cms_data_document(e2e-document-pending)
#    逐字照抄 .github/workflows/oa4rust-web.yml:184-211

# 4) 后端（当前源码 exe）：--http + 回环绑定 + APP_PUBLIC_ORIGIN
$env:OA4RUST_BIND_ADDR='127.0.0.1:3000'
$env:APP_PUBLIC_ORIGIN='http://127.0.0.1:5173'
Start-Process $exe -ArgumentList '--http' -WindowStyle Hidden   # 注意：GET / 返回 404 即已就绪，不能把 404 当失败

# 5) 前端（在 oa4rust 目录）：pnpm dev → vite :5173
# 6) 跑套件
$env:BASE_URL='http://127.0.0.1:5173/oa4rust/'
$env:E2E_USERNAME='e2e-admin'; $env:E2E_PASSWORD='<运行时随机口令>'
cd oa4rust
pnpm exec playwright test --project=live-chromium --reporter=list
```

## 踩坑记录（供后续复用）

1. **必须用当前源码编译的 exe**。`target/release/oa4rust.exe` 可能是几天前的旧构建，路由挂载/反序列化修复不含其中。起栈前先对比 exe mtime 与 `backend/src/lib.rs` mtime，旧则先 `cargo build --release --bin oa4rust`（本机全量 release 编译约 11m39s）。Windows 上 printpdf mingw 链接上限只影响 `cargo test`，`cargo build --release --bin oa4rust` 正常。
2. **登录字段是 `credential` 不是 `username`**（`auth/src/lib.rs:156-158` LoginRequest）；直连探针用 `{credential, password}`。
3. **后端就绪判据**：`GET http://127.0.0.1:3000/` 返回 404 即为监听成功（根路径无 handler）；用 `Invoke-WebRequest` 会把 404 抛成异常，别据此判未就绪。
4. **前端 dev 要在 `oa4rust/` 目录跑**（`pnpm dev` 定义在 `oa4rust/package.json:7`）；从仓库根跑报 `Command "dev" not found`。
5. **pnpm dev 派生 node 子进程**：停主进程后 vite 仍占 5173，需按端口 `Get-NetTCPConnection -LocalPort 5173` 找到 OwningProcess 再 Stop-Process。
6. **CSRF**：写请求 Cookie 认证需 `Origin == APP_PUBLIC_ORIGIN`，故后端必须设 `APP_PUBLIC_ORIGIN=http://127.0.0.1:5173`（与 workflow 注释一致）。

## 门禁

- `cargo build --release --bin oa4rust`：exit=0（11m39s）
- `pnpm exec playwright test --project=live-chromium`（新 exe）：46 passed / 17 skipped / 0 failed，exit=0
- `node scripts/check-docs-integrity.mjs`：exit=0（58 solutions / 58 module / 失效 0 / .tmp-* 临时产物 0）
- 无需 `cargo test`（Windows printpdf mingw 链接上限，既有环境限制；本轮未改 Rust 代码）

## 清理

- `docker rm -f t882-pg`：完成
- 后端 pid 18484 / vite pid 34800 + 派生 node 20880：全部 Stop-Process，端口 3000/5173/55482 全 free
- `.tmp-t882-*`：全部删除，剩余 0

## skip 说明（17 条，与 CI 一致）

17 skipped 为 e2e 套件既有的 feature-gated/依赖更重数据的用例（designer-roundtrip ×4、oa-flows-live ×5、meeting-business、workflow-runtime、app-coverage 部分路由未启用等），非本轮引入，CI 同口径。
