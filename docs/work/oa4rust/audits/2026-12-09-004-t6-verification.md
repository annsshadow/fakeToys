# t6 全量门禁、部署与浏览器复验报告

- 日期：2026-12-09
- 验证对象：oa4rust 三端（桌面 Web、移动 H5、Rust 后端）
- 代码基线：main 分支 884f9634c（含 t1 800df8898、t3 5b129b877、t4 ed0819d5d、t5 dbbdcfd86、t8 8683922b6、t9 3acc4fc64）
- 部署环境：测试服（SSH 别名 oa4rust-test，服务 oa4rust.service，后端端口 3010，nginx 反代）

## 1. 全量门禁（串行执行，全绿）

| 命令 | 结果 | 证据 |
| --- | --- | --- |
| pnpm test | 233 文件 / 2004 用例 通过 | oa4rust/t6-regate-test.log |
| pnpm typecheck | 通过（6 个工程） | oa4rust/t6-regate-typecheck.log |
| pnpm build | 通过 | oa4rust/t6-regate-build.log |
| pnpm test:mobile | 104 文件 / 678 用例 通过 | oa4rust/t6-regate-mobile.log |
| cargo test --workspace --lib | 71 个测试二进制，6351 通过，0 失败 | oa4rust/t6-regate-cargo.log |

门禁期间发现并修复一处测试自身缺陷：t5 新增的审核退回 `PUT /document/publish/{id}/cancel/review` 调用未登记进契约测试白名单（后端路由已在 cms_assemble_control/src/routes.rs:558 注册），已在 oa4rust/tests/contracts/mobile-endpoints.test.ts 登记，提交 884f9634c。

## 2. 后端 Linux 二进制构建

- 使用 rust:1.98.1-bookworm 容器（glibc 2.36）在 oa4rust/backend/target-linux-bookworm 全新构建，避免跨镜像混用目标目录。
- 产物最大依赖符号版本为 GLIBC_2.34，与测试服操作系统（glibc 2.34, x86_64）兼容；此前 trixie 镜像产物依赖 GLIBC_2.38，已废弃（oa4rust/backend/docs/gray-release-playbook.md 记录过同类事故）。
- 二进制 md5：c78ed883d87fc3c71b1dbb18cdeca8b0（两侧校验一致）。

## 3. 部署（测试服）

- 方式：部署前备份 → tar 流投递 → 双侧 md5 校验 → 原子切换 → systemd 重启 → /health 重试 → 失败自动回滚。脚本：oa4rust/test-results/t6-deploy.sh（test-results 目录按 .gitignore 不入库）。
- 结果：TS=20261209-200156，web 67 个文件、h5 40 个文件、二进制两侧 md5 全部一致；服务 active；`/health` 返回 200。
- 此前一次尝试因健康检查误用 `/api/health`（404，真实路径为 `/health`）触发回滚，已修正后重新部署成功；回滚备份保留在服务器部署目录。
- 备注：nginx 的 `/oa4rust-api/health` 可用，后端自身只提供 `/health`。

## 4. 浏览器逐页复验

工具：Playwright Chromium（本子代理会话未暴露 bcdp 浏览器工具）。真实登录会话（账号口令仅以环境变量注入，不落盘）。每页流程：导航 → 快照截图 → 一个安全动作 → 等待 → 快照复核，并记录 4xx/5xx、控制台错误、页面异常与请求失败。

- 桌面 Web：19 个侧边导航页全部走查，0 个 4xx/5xx，0 个控制台错误，0 个页面异常，0 个请求失败。
- 移动 H5：登录成功；14 个页面走查，2 页出现 404（见下），其余 12 页无错误。

### 发现（如实记录，未修复）

1. **桌面登录后不会离开登录页**：登录接口 200、who 接口 200（type=success），但 LoginScreen 跳转目标 `/dashboard` 在当前路由表中不存在，最终停留在 /oa4rust/login；直接访问 /oa4rust/workbench/today 可正常进入应用。复验时用直接导航绕过以便继续逐页检查，该问题仍需修复。
2. **H5 页面 404**：
   - pages/process/start → `404 /oa4rust-api/processplatform/assemble/designer/list/all`
   - pages/browse/browse → `404 /oa4rust-api/portal/assemble/surface/page/list/portal/default`
3. t2 的审计报告 docs/reports/2026-12-09-003-lifecycle-audit.md 仍未入库（非本任务产出，未代为提交）。

### 视觉评分（自动指标口径）

- 桌面：19/19 页无错误 → 10/10。
- H5：12/14 页无错误 → 约 8.6/10（两页 404 扣分）。
- 截图留存于 oa4rust/test-results/t6-browser/final/（不入库），供人工目检；自评仅覆盖可自动检测的错误与截图存在性。

## 5. 结论

五项门禁全绿；Linux 二进制与前端产物已部署到测试服并通过 md5 与健康检查；桌面端逐页无错误，移动端两处 404 与桌面登录跳转问题需后续任务处理。
