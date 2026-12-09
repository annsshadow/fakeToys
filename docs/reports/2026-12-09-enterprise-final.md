# oa4rust 企业级交付终验报告

> 本文档由 t10（最终全量门禁 + 部署 + 复验）起草前置与复验章节；其余章节由 t7 汇总补齐。

## 前置章节：环境与门禁

- 日期：2026-12-09
- 代码基线：main 6bdd4e3d2（t1 800df8898、t3 5b129b877、t4 ed0819d5d、t5 dbbdcfd86、t8 8683922b6、t9 3acc4fc64、t6 884f9634c/6bdd4e3d2）
- 测试服：SSH 别名 oa4rust-test；systemd 服务 oa4rust.service；后端端口 3010；nginx 反代子路径。
- 工具链：node v24.20.0 / pnpm 11.25.0 / rustc 1.99.0（本地）；Linux 二进制在 rust:1.98.1-bookworm 容器内构建。
- PostgreSQL：docker 容器 backend-postgres-1（postgres:14）状态 healthy，用于后端真库/一致性测试。

### 串行全量门禁（全部通过）

| 命令 | 结果 |
| --- | --- |
| pnpm test | 233 文件 / 2004 用例通过 |
| pnpm typecheck | 通过（6 个工程） |
| pnpm build | 通过 |
| pnpm test:mobile | 104 文件 / 678 用例通过 |
| cargo test --workspace --lib | 71 个测试二进制，6351 通过，0 失败 |

日志：oa4rust/t10-gate-{test,typecheck,build,mobile,cargo}.log，汇总 oa4rust/test-results/t10-gates-summary.txt。

## 部署（测试服）

- 方式：部署前备份 → tar 流投递 → 双侧 md5 → 原子切换 → systemd 重启 → /health 重试 → 失败回滚。
- 结果：TS=20261209-203912；web 67 个文件、h5 40 个文件、后端二进制 md5 双侧一致；服务 active；`/health` 200。
- 后端 ELF 的最高依赖符号版本为 GLIBC_2.34，与测试服操作系统 glibc 版本兼容（此前基于 trixie 镜像、依赖 GLIBC_2.38 的产物不可部署，已废弃）。

## 复验章节

### 浏览器逐页复验（真实登录会话）

工具：Playwright Chromium。流程：导航 → 快照 → 单个安全动作 → 等待 → 快照复核；记录 4xx/5xx、控制台错误、页面异常与请求失败。

- 桌面 Web：19 个侧边导航页全部走查；0 个 4xx/5xx、0 控制台错误、0 页面异常、0 请求失败。
- 移动 H5：登录成功；14 页走查；2 页出现 404（见下），其余 12 页无错误。
- 证据：oa4rust/test-results/t10-browser/（截图与 report-both.json，按 .gitignore 不入库）。

### 真实会话接口复验（t8/t9 改动面）

| 接口 | 方法 | 结果 |
| --- | --- | --- |
| /program/collect/list | GET | 200 success，空列表（count=0） |
| /program/collect/delete/{id} | DELETE | 404 JSON 信封（路由存在，行不存在；未删除任何数据） |
| /organization/assemble/control/person/list/like | PUT | 200 success（无 405） |
| /organization/assemble/control/group/list/{flag}/sub/nested | GET | 200 success（无 404） |
| /organization/assemble/control/group/list/{flag}/sup/nested | GET | 200 success（无 404） |
| /correlation/core/express/sync | GET / POST | 均 200 success（别名生效；只读 COUNT） |
| /correlation/service/processing/save/{id} | POST / PUT | 均 200 JSON 信封 error（假 id 无行，无写入） |
| /correlation/service/processing/delete/{id} | POST / DELETE | 均 200 JSON 信封 error（假 id，无删除） |
| /correlation/service/processing/unlink/... | POST / DELETE | 均 200 JSON 信封 error（假 id，无删除） |

证据：oa4rust/test-results/t10-session-check.json。所有探测使用不存在的 id，未修改测试服数据。

### 发现（如实记录）

1. **桌面端登录后不离开登录页**：登录 200、who 200（type=success），但跳转目标 /dashboard 在当前路由表中不存在，最终停留在 /login；直接访问 /workbench/today 正常。属既有缺陷，非 t8/t9 引入。
2. **H5 两处 404**（后端缺失接口）：
   - pages/process/start → `/processplatform/assemble/designer/list/all`
   - pages/browse/browse → `/portal/assemble/surface/page/list/portal/default`
3. t2 的审计报告 docs/reports/2026-12-09-lifecycle-audit.md 仍未入库（非本任务产出，未代为提交）。

未发现 t8/t9 引入的回归。

### 视觉评分（自动指标口径）

- 桌面：19/19 页无错误 → 10/10。
- H5：12/14 页无错误 → 约 8.6/10。
- 截图留存本地供人工目检；自动评分仅覆盖可检测的错误与截图存在性。

## 收尾复验（t13：t11/t12 修复之后）

- 代码基线：6e8e09ae8（t11 37d6889a7 登录落地页修复、t12 6e8e09ae8 H5 两处 404 后端端点补齐）。
- 门禁（重新串行执行，全部通过）：pnpm test 234 文件 / 2011 用例；pnpm typecheck；pnpm build；pnpm test:mobile 104 文件 / 678 用例；H5 生产构建；cargo test --workspace --lib 72 个测试二进制 6360 通过 0 失败。
- Linux 二进制：rust:1.98.1-bookworm 容器重建，md5 5193b9305c7146b293a31546ca98224d，最高依赖 GLIBC_2.34。
- 部署：TS=20261209-213907；备份、tar 流、双侧 md5（web 67 / h5 40 / 二进制）、原子切换、systemd 重启、/health 200。
- 浏览器实测（Playwright Chromium，真实账号）：
  - 桌面登录后直接落到 /oa4rust/workbench/today（此前停留登录页的问题已修复）；19 个导航页 0 个 4xx/5xx、0 控制台错误。
  - H5 登录成功；14 页走查 0 个 4xx/5xx、0 控制台错误（此前 pages/process/start 与 pages/browse/browse 的两处 404 已消除）。
- 视觉评分（自动指标口径）：桌面 10/10，H5 10/10。
- 结论：t10 复验章节记录的两项遗留（桌面登录跳转、H5 两处 404）均已修复并在部署环境实测通过；未发现新回归。
- 证据：oa4rust/t13-gate-*.log、oa4rust/test-results/t13-gates-summary.txt、oa4rust/test-results/t13-browser/（不入库）。
