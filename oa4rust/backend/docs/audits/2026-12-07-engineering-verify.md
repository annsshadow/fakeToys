# 2026-12-07 三端重构 · 工程验证与回滚演练报告

> 本文补齐验收清单第 8 条「typecheck/build/契约/E2E/生成物/写门禁全绿、回滚演练」中尚未留存本轮完整执行记录的部分。
> 本轮为只读审计/验证：不修改业务代码、不实际执行回滚、不提交 git；所有命令均为只读或仅重写由脚本自身管理的 artifacts。

## 0. 结论速览

| 验证项 | 命令 | 退出码 | 判定 |
|---|---|---|---|
| 前端构建（desktop） | `pnpm build` | 0 | PASS |
| 写门禁脚本 | `node scripts/audit_write_gating.mjs` | 1 | RED（脚本自证守卫失败，非本轮改动引入） |
| 生成物一致性 | 静态核验 GENERATED_TOOL_COUNT + ann/list 漂移 | — | PASS（tool_name→path 零漂移；ann/list 为既存 known-issue） |
| 回滚预案 | 文档化演练（不执行） | — | 已就绪（3 类回滚步骤） |

第 8 条最终判定：**部分达成**。build 与回滚预案本轮已补齐；写门禁因脚本末尾「刀口自证（缺陷 28）」以 exit 1 结束，不能宣称「全绿」，维持部分达成并挂 known-issue 跟踪。

## 1. 验证环境与方法

- 工作根：`oa4rust/`（前端 pnpm workspace + Rust backend workspace）。
- 文件读写一律走 OPS 文件 API；构建/脚本/静态核查走进程执行；不使用 node:fs 或 shell 直接读写仓库文件。
- 所有路径证据均为仓库相对路径 + 行号；不记录任何真实服务器地址、域名、IP、凭据或个人信息。
- HEAD 基线：`bdb9e964f`（2026-12-06 `fix(dashboard): show real pending count instead of preview length`）。工作树改动均为其他任务历史累积，本报告不改动任何业务文件。

## 2. 逐项验证记录

### 2.1 前端构建 `pnpm build`

- 命令：`pnpm build`（等价于 `pnpm --filter @oa4rust/desktop build`，见 `oa4rust/package.json` scripts.build）。
- 工作目录：`oa4rust/`。
- 退出码：**0**（status=completed）。
- 关键输出：`vite build` 完成，`✓ built in 2.62s`，产物写入 `dist/web/assets/*`；stderr 仅含命令回显，无警告/报错。
- 判定：**PASS**。desktop 前端可在当前工作树状态下完整构建。

### 2.2 写门禁脚本 `node scripts/audit_write_gating.mjs`

- 命令：`node scripts/audit_write_gating.mjs`。
- 工作目录：`oa4rust/backend/`。
- 退出码：**1**（脚本末尾主动 `throw new Error`）。
- 脚本来源：`git diff --quiet HEAD -- backend/scripts/audit_write_gating.mjs` → `GATING_SCRIPT_UNCHANGED`，即脚本为 HEAD 原版，**非本轮改动引入**。
- 主分析结果（脚本在抛错前已完成并输出）：
  - 路由级统计：写路由 **2223** 条 / 全路由 **4742** 条。
  - 7 桶分桶：R1 中间件 admin 181；R2 匿名可达+体内门禁 3；R4 匿名可达+体内无门禁 13；R5 已认证+体内门禁 1428；R6 已认证+读会话无门禁 17；R7 已认证+体内无会话无门禁 574；R9 死档（Path 段数不足）7。
  - R4 匿名写面 13 条：登录/注销/验证码/密码重置/公告 range/secret set 等（多为认证入口，属预期白名单范畴，待策略层确认）。
  - R7 无门禁写面 crate 集中度 Top10：`processplatform_assemble_surface` 227、`cms_assemble_control` 63、`program_center` 38、`organization_assemble_control` 34、`query_assemble_surface` 32、`attendance_assemble_control` 28、`organization_assemble_express` 25、`bbs_assemble_control` 20、`processplatform_assemble_designer` 14、`processplatform_assemble_bam` 13。
  - 写 SQL 判据自证（缺陷 22 / 动态表名）两行均 0 漏量。
- 失败根因（刀口自证 · 缺陷 28 守卫，见 `backend/scripts/audit_write_gating.mjs:1274-1288`）：
  - 报错原文：`Error: sea_orm 写判据自证失败（缺陷 28）：样本 12 写 / 9 读（期望 12/9）；SQL 字面量臂命中 4 条（期望 0）；漏判 0 条；误判 0 条`。
  - 守卫逻辑：以 `general_core_entity` 作正反校准样本，要求 12 把 CRUD 全判写、9 条 GET 全判读、且 12 把写路由 SQL 字面量臂 0 命中。本次 12/9 样本数正确、漏判/误判均为 0，仅 SQL 字面量臂命中 4 条（期望 0）触发 RED。
  - 抛错位置：`backend/scripts/audit_write_gating.mjs:1288`。
- 副作用说明：脚本重写了自身管理的 3 份 artifacts（相对 HEAD）：
  - `backend/docs/audits/artifacts/write_gating_residual.tsv` −1 行；
  - `backend/docs/audits/artifacts/write_routes_matrix.tsv` 176 行变动（合计 +61/−172，md5 `e8079491c0fb95b8c8914b22dfe2489e`）；
  - `backend/docs/audits/artifacts/write_routes_ungated.tsv` −56 行。
  - 这 3 份为脚本产物，非本报告手写改动；如需恢复 HEAD 基线可 `git checkout HEAD -- <files>`（本轮不执行）。
- 判定：**RED（非全绿）**。脚本完成了写面扫描与主分析，但因自证守卫命中 4 条期望为 0 的样本而 exit 1。不得据此宣称「写门禁全绿」；应作为既存 known-issue 单独跟踪（复核校准样本与 SQL 字面量臂判据），本轮不改脚本、不调校准值。

### 2.3 生成物一致性核验

- 常量核验：`backend/crates/mcp_server/src/generated_routes.rs:37987` → `pub const GENERATED_TOOL_COUNT: usize = 4747;`。
- 门面零漂移：`backend/src/facade.rs` 位于根 crate `src/`，而 `gen_mcp_tools.py` / `gen_openapi_paths.py` 仅扫描 `crates/`，故新增 5 条 canonical 门面路由不进入生成物，`tool_name` → path 映射零漂移；`backend/tests/facade_contract.rs` 3 项断言锁定「5 条路由注册 / 门面零写端点 / 旧日志 console 端点零删除」。
- ann/list 漂移（known-issue）：源码 `backend/crates/search/src/lib.rs:341`（注释「H5 首页公告列表：x_ai_ann（096）」）与 `:454`（`.route("/api/ai/assemble/control/ann/list", get(ann_list))`）注册了该真实业务端点，但 `generated_routes.rs` grep `assemble/control/ann/list` 无命中。该漂移由 12-06 提交 `e9aaffef7` 引入，属既存问题，本轮保持 HEAD 基线不处理；相应 `R169.aiCrateRemoval.contract.test.ts` 已按精确豁免策略处理，避免误报。
- 判定：**PASS**（一致性范围内无本轮新增漂移；ann/list 单独挂 known-issue）。

## 3. 回滚预案演练（仅文档化，未执行）

> 以下为可执行回滚步骤说明，供需要时按序操作；本轮**未实际执行任何回滚**。三类改动均为纯加法或单层重定向，回滚粒度清晰。

| # | 回滚对象 | 现状证据 | 回滚步骤（不执行） | 回滚后验证 |
|---|---|---|---|---|
| 1 | R4 只读领域门面 | `backend/src/facade.rs`（49 行，新增文件）；`backend/src/lib.rs:10` `pub mod facade;`；`backend/src/lib.rs:199-200` 注释 + `.merge(facade::router(pool.clone()))` | ① 删除 `lib.rs` 中 `.merge(facade::router(pool.clone()))` 及其上一行注释；② 删除 `lib.rs:10` `pub mod facade;`；③ 删除 `backend/src/facade.rs`、删除 `backend/tests/facade_contract.rs`。旧端点零删除，因此移除门面不影响既有业务路由。 | `cargo check --workspace`；`mount_coverage_guard` 仍绿；旧 `/api/log/list`、`/api/console/logs/{type}` 可访问。 |
| 2 | 前端三层跳转重定向 | `frontend/apps/desktop/src/main.ts:58` directory→`/app/org/directory`、`:84` file→`/app/content/files`、`:126` `/app/workbench/started`→`/app/approval/started`、`:229` 与 `:653` log-viewer→`/app/admin/log-viewer` | 从 `main.ts` 中逐条移除上述 redirect 条目即可回到改动前路由表；权威真组件路由（`/app/org/directory` `:164`、`/app/content/files` `:206`、`/app/approval/started` `:146`、`LogViewerApp` 真组件路由）本身未改，不受影响。 | `pnpm typecheck`；`main.test` 与 12 份 IA 契约回归；旧路径跳转行为按预期回退。 |
| 3 | 全部未提交改动（兜底） | HEAD=`bdb9e964f`；工作树改动均为多任务累积，尚未 commit | ① `git stash push -u`（含未跟踪文件）保存当前工作树；② 需要时 `git stash pop` 恢复。若只需放弃本报告相关的 artifacts 重写：`git checkout HEAD -- backend/docs/audits/artifacts/*.tsv`。 | `git rev-parse --short HEAD` 仍为 `bdb9e964f`；`git status` 与 stash 列表核对。 |

风险提示：第 1 类回滚会使 5 条 canonical 门面路由消失，若其他前端代码已改为调用门面路径需同步评估；第 2 类回滚会使旧路径条目消失，需确认无外部深链依赖；第 3 类为兜底，执行前须确认 stash 不含他人未保存工作。

## 4. 第 8 条验收判定

- 验收原文（ `backend/docs/audits/2026-12-07-three-end-refactor-acceptance.md` 第 8 条）：「typecheck/build/契约/E2E/生成物/写门禁全绿、回滚演练」，原状态「部分达成」，缺口为「build 全量、写门禁、回滚预案演练未见本轮完整执行记录」。
- 本轮补齐情况：
  - build：`pnpm build` exit 0（§2.1）→ 缺口已补。
  - 回滚预案：§3 三类步骤表已文档化 → 缺口已补。
  - 生成物一致性：§2.3 PASS → 有据。
  - 写门禁：§2.2 exit 1（自证守卫 RED），**未能达成「全绿」**。
- 判定：**部分达成**（维持）。typecheck / 契约 / E2E nav 断言同步由相关任务另有据；build 与回滚预案本轮补齐；写门禁因脚本自证失败不能称全绿，须作为 known-issue 跟踪后再复核。

## 5. 约束声明

- 本轮只读审计/验证，未修改任何业务代码；仅新增本报告文件，并由写门禁脚本自身重写其 3 份 artifacts（非手写）。
- 未实际执行任何回滚操作；回滚步骤仅为预案文档。
- 未提交 git；仅精确暂存本报告文件。
- 全文未记录任何真实域名 / IP / 主机名 / SSH 端口 / 凭据 / 个人信息。

---

_生成时间：2026-12-07 · 审计角色：backend-auditor · 任务：t48（验收第 8 条补齐）_
