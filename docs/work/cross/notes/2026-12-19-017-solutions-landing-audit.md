# 共享方案文档落地状态盘点（63 份）

日期：2026-12-19
范围：`docs/shared/solutions/` 下全部 63 份 `.md`（8 个分类目录）
性质：只读盘点。不改产品代码、不改文档，未 `git add`/`commit`。

## 0. 结论速览

| 处置状态 | 份数 | 说明 |
|---|---:|---|
| 已落地 | 51 | 主树里能指到实现符号、守卫测试或机制文件（其中 11 份同时存在失效的正文/related_components 路径，见 §3） |
| 部分落地 | 2 | `machine-audit-extraction-methodology`、`mutation-testing-operational-pitfalls`：工具脚本已不在主树（仅 `.tools/` 副本或完全缺失） |
| 历史快照 | 9 | 一次性事件/里程碑记录；规则价值已沉淀到别处或不再适用 |
| 未落地（建议删除） | 1 | `oa-component-card-generation`：目标目录 `docs/oa4rust` 已整体移除 |

基线门禁通过（盘点开始时实测）：

```
$ node scripts/check-docs-integrity.mjs
docs-integrity: 63 份 solutions，63 份有 module 字段，校验 67 个 module 路径、51 个正文路径、18 条互链，失效 0；tracked 7024 个文件、.tmp-* 临时产物 0；规模指标校验 5 项
EXIT=0
```

> 注意：门禁只校验 frontmatter `module` 里「严格路径形态」的 token，以及正文里形如 `docs/shared/solutions/...` 的互链。正文与 `related_components` 里的普通代码路径它**不查**——本轮就在那里撞到 11 份文档 / 13 处失效引用（§3）。绿门禁不代表引用还活着。

## 1. 判据与证据分级

- 已落地：当前主树（`git ls-files` 面，非 `.tools/` 副本）里存在实现符号、守卫测试、机制文件或工作流。
- 部分落地：文档描述的机制存在，但它点名要读者去跑/改的工具或目录已不在主树。
- 历史快照：内容是某次一次性事件的记录（覆盖率快照、既有红修复、dependabot 分诊），不是可复用规则。
- 证据分级：**E1** = 代码符号/测试文件实测存在（含行号）；**E2** = 机制文件/工作流存在；**E3** = 记录型文档，规则本身无法从当前代码逐条复核（修复提交已在历史里），按「仍适用」处理。

## 2. 逐份盘点

### 2.1 architecture-patterns（8 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| actionresult-9-field-contract | `ActionResult<T>` 9 字段信封 | 已落地 E1 | `shared_http/src/response.rs` 的 `pub struct ActionResult<T>` 恰 9 个可选字段（data/type/message/date/spent/size/count/position/prompt） | 保留 |
| dynamic-sql-retains-sqlx | 动态 SQL 保留 SQLx | 已落地 E1，引用漂移 | `control/src/person.rs` 仍含 `person_flag_clause`（SeaORM 不接管动态多列 OR） | 修 related 路径（§3） |
| go-struct-to-typescript-codegen | Go struct → TS 代码生成 | 已落地 E1 | `laiyipao/server/internal/tygen/tygen.go`；`laiyipao/admin/src/api/types.gen.ts`；文档 L129 的 `../../admin/src/api/types.gen.ts` 与现状一致 | 保留 |
| greenfield-cutover-replaceability-criteria | 绿地切流的可替换判据 | 已落地 E2 | 行为对齐/契约闭环工具在仓：`crates/parity`、`scripts/generate_parity_tests.py`、`scripts/cluster_behavior_diffs.py` | 保留 |
| progressive-replacement-migration-pattern | 渐进式模块切流 | 已落地 E3 | 通用模式（网关分流）；当前无并行双后端在跑，规则仍适用于任何模块级接管 | 保留 |
| seaorm-dual-pool-coexistence | SeaORM/SQLx 双池共存 | 已落地 E1，引用漂移 | `crates/orm/src/lib.rs` 含 `create_sea_orm_pool`；`deps.py` 路径漂移见 §3 | 修 related 路径 |
| shared-test-account-for-isolated-test-envs | 测试环境共享账号 | 已落地 E1 | `laiyipao/server/cmd/api/main.go:124-129` `PLAYER_LOGIN_REQUIRED` 引导共享测试号，口令与超管一致、存在时只同步口令 | 保留 |
| static-fallback-api-namespace | SPA 静态兜底不吞 `/api` | 已落地 E1 | `augmentor/api/main.py:242` `_NonApiStaticMount`（匹配阶段让 API 命名空间落空）；守卫 `augmentor/tests/unit/test_static_mount_api_scope_l296.py` 存在 | 保留 |

### 2.2 best-practices（22 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| append-only-history-retention-cap | 只追加账本要有保留上限 | 已落地 E1 | `augmentor/augmentor/version_control.py:15-21`（history.jsonl 操作日志）与 `versioning.py`；`tests/unit/test_history_cap_l306.py` 存在 | 保留 |
| auto-generate-rust-handler-tests | 脚本生成 Rust handler 单测 | 已落地 E1 | `oa4rust/backend/scripts/generate_handler_tests.py` + `check_generated_tests_up_to_date.py` 均在主树 | 保留 |
| auto-snapshot-retention-cap | 自动快照保留份数上限 | 已落地 E1 | `versioning.py:61` `max_versions: int = 10` + `require_count("max_versions", …, minimum=1)`；`test_snapshot_cap_l305.py` 存在 | 保留 |
| axum-handler-test-pool-pattern | Axum 测试池（Docker PG） | 已落地 E1，引用漂移 | `oa4rust/backend/crates/shared_testkit/src/testing.rs` 的 `pub fn test_pool()`；文档 L30/L72 仍写 `crates/shared/src/testing.rs`、`crates/shared/src/tests.rs` | 修正文路径（§3） |
| browser-e2e-reverification-and-environment-independent-deployment | 真机 E2E 复验与部署形态 | 已落地 E2 | `.github/workflows/laiyipao-e2e-live.yml` 存在 | 保留 |
| checkpoint-resume-actual-length-authority | 断点续传的全集=本轮 actual_length | 已落地 E1 | `augmentor/augmentor/checkpoint.py` 含 `actual_length`；`test_checkpoint_total_items_l295.py` 存在 | 保留 |
| close-a-family-by-writing-every-verdict | 逐处写判决才算收口 | 已落地 E1 | `augmentor/OPTIMIZATION_LOOP_2.md` 在仓；守卫 `tests/unit/test_error_routing_roster_l315.py` 存在 | 保留 |
| content-bound-review-gates-minimal-contract-diff | 内容绑定 review 门禁 + 最小契约 diff | 已落地 E3 | 过程约定，仍被当前任务契约直接使用（验收项以结构化 acceptanceResults/commandsRun 承载，而非宽泛断言） | 保留 |
| crud-save-patch-semantics | crud_save 只写载荷出现的列 | 已落地 E1，引用漂移 | `shared_http/src/crud.rs:21` 注释与 `:83 crud_save`、`:202 crud_save_owned`；正文 L104 仍写 `shared/src/crud.rs` | 修正文路径（§3） |
| crud-write-operations-pattern | core_entity 写操作模式 | 已落地 E1，路径前缀漂移 | `oa4rust/backend/crates/program_center_core_entity/src/{lib,routes}.rs` 存在；文档 module/related 写 `oa4rust/crates/*`（缺 `backend/`） | 修前缀（§3） |
| input-validation-pattern | 写 handler 输入校验 | 已落地 E1，引用漂移 | `program_center_core_entity/src/lib.rs` 含 `MAX_NAME_LEN: usize = 200`；校验助手的现址 `shared_http/src/input_validation.rs`；文档写 `oa4rust/crates/...`、`shared/src/error.rs`（现 `shared_db/src/error.rs` AppError） | 修路径（§3） |
| measure-then-route-per-endpoint | 逐端点实测再定状态码 | 已落地 E1 | `augmentor/api/deps.py` `raise_boundary_error`；`tests/unit/test_boundary_narrowing_l314.py` 存在 | 保留 |
| name-shape-and-contract-precision | 名字形状不许静默变形 | 已落地 E1 | `augmentor/augmentor/validation.py` `require_within_dir` 拒绝冒号形状；`test_colon_shape_l312.py` 存在 | 保留 |
| narrow-by-type-not-by-superclass | 按类型放行不按父类 | 已落地 E1 | `deps.py` `raise_boundary_error` + `api/routes/quality.py`；`test_quality_boundary_l313.py`、`test_nonfinite_float_knobs_l272.py` 存在 | 保留 |
| oa4rust-api-contract-closure-campaign-2026-08-25 | 大型缺口收口战役编排 | 历史（战役已收口） | 正文已无 `docs/oa4rust` 残留引用；方法论条目仍可查 | 保留为方法论，不改 |
| receipt-artifact-alignment-and-swallowed-items | 回执与产物对齐 | 已落地 E1 | `augmentor/augmentor/dataset_ops.py:149-165` 返回 `(merged, removed)` 去重计数；`test_scan_receipt_facts_l307.py` 存在 | 保留 |
| request-and-receipt-bounds | 请求/回执长度闸 | 已落地 E1 | `api/routes/dataset_tools.py:111 MergeRequest`、`:572 _require_any_field`；`test_request_and_receipt_bounds_l309.py` 存在 | 保留 |
| restamp-with-evidence-and-blind-roster-wiring | 补标有据 + 盲区名册 | 已落地 E1 | `OPTIMIZATION_LOOP_2.md` 含 `MEASURED_LETTERS`；`test_backlog_mark_vocab_l253.py`、`test_verdict_subject_and_cli_blind_spots_l310.py` 存在 | 保留 |
| single-source-of-truth-migration-status | 迁移状态单一真相源 | 已落地 E1，引用漂移 | `docs/work/oa4rust/ops/2026-11-08-002-oa4rust-migration-status-2026-08-08.md` 存在；related 的 `docs/plans/` 已不存在 | 修 related（§3） |
| task-scoped-read-only-progress | 读侧点名任务、只读无副作用 | 已落地 E1 | `checkpoint.py` 含 `get_progress`；`test_progress_task_binding_l308.py` 存在 | 保留 |
| test-hygiene-ast-triage-and-coverage-traps | 测试卫生：AST 分诊假测试 | 已落地 E1 | `augmentor/scripts/triage_tests.py` 在主树 | 保留 |
| verdict-narrowing-and-failure-honesty | 判决收窄与如实汇报 | 已落地 E1 | 相关代码 `augmentor/export.py`/`dependency.py` 在仓；两守卫 `test_verdict_and_dependency_cycles_l311.py`、`test_dataset_text_field_l274.py` 均存在 | 保留 |

### 2.3 database-issues（1 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| postgresql-uppercase-identifier-trap | PG 大写标识符陷阱 | 已落地 E1 | `oa4rust/backend/migrations/011_normalize_schema.sql`（+ rollback）在仓 | 保留 |

### 2.4 development-workflow（6 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| dependabot-pr-triage-2026-10-18 | Dependabot PR 分诊记录 | 历史快照 | 一次性日期记录，无可复用规则沉淀 | 删除候选（§5） |
| git-history-scrub-mechanics-and-pitfalls | 批量改写 git 历史去真值 | 已落地 E3 | 机制文档（bundle 备份→filter-repo→对账）；无代码落点，规则仍有效 | 保留 |
| machine-audit-extraction-methodology | 审计提取器自身的陷阱 | 部分落地 | `scripts/compare.py`、`scripts/schema_audit.py` 均已不在主树（仅测试名残留）；「门禁只降不升 + 注入证明可红」的方法论仍有效 | 保留，标注工具已移除 |
| main-existing-reds-fix-2026-10-19 | main 既有红一次修复 | 历史快照 | 一次性事件；fmt/clippy/test target 的具体数字已过时 | 删除候选（§5） |
| plan-status-lifecycle | 计划 frontmatter status 生命周期 | 已落地 E1 | 约定仍适用；文档 L29 已自带刷新注（说明 `docs/plans/` → `docs/work/<project>/plans/` 的迁移），非失效引用 | 保留 |
| warning-gate-verification-pitfalls | 告警门禁的两处漏报 | 已落地 E1 | `scripts/assert-no-warnings.sh` 已 `sed` 剥 ANSI 颜色码并用 `grep -inE '^[(]!|\[lightningcss|warning:'`（修法已落） | 保留 |

### 2.5 integration-issues（2 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| nested-tokio-runtime-panic | 嵌套 tokio runtime panic | 已落地 E3，路径前缀漂移 | 坑记录（修复覆盖 17 个 core_entity crates，历史提交）；module/related 写 `oa4rust/crates/*`（缺 `backend/`） | 修前缀（§3） |
| vue-spa-shell-routing-pitfalls | Vue SPA 壳路由三坑 | 已落地 E3 | 坑记录，规则仍适用（oa4rust 前端 Vue SPA 仍在） | 保留 |

### 2.6 security-issues（7 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| api-path-whitelist-and-write-authz | 路径白名单与写鉴权 | 已落地 E1 | `augmentor/api/deps.py` 含 `resolve_data_path`、`path_lock`；元测试固化 | 保留 |
| assemble-control-write-gates-round2 | 写端点门禁三选一 | 已落地 E1，引用漂移 | `require_owner`/`require_admin` 在 crates 内数百处命中（如 `attendance_assemble_control/src/lib.rs:312/1832`）；文档 L18 写 `shared/src/middleware/rbac.rs`，现为 `shared_http/src/middleware/rbac.rs` | 修路径（§3） |
| browser-session-cookie-httponly-migration | 会话 Cookie 迁移 | 已落地 E1，引用漂移 | `auth/src/lib.rs:28-42`：`SESSION_COOKIE_NAME`、`http_only(true)`、`same_site(SameSite::Lax)`；L24-26 的 `shared/src/middleware/{token,csrf,security}.rs` 现为 `shared_http/src/middleware/{token,security}.rs`（无独立 csrf.rs，CSRF 在 security.rs） | 修路径（§3） |
| csv-tsv-header-formula-injection | CSV/TSV 表头公式注入 | 已落地 E1 | `augmentor/augmentor/validation.py:2018 require_sheet_safe_fieldnames`；`export.py:278`、`converter.py`、`csv_excel_import.py`、`export_enhanced.py` 共 11 处调用 | 保留 |
| idor-vulnerability-write-handlers | 写 handler 的 IDOR | 已落地 E1，引用漂移 | `crud_save_owned`（crud.rs:202）+ `attendance_assemble_control/src/security_gate_tests_idor_b6.rs`；文档 L18 `shared/src/middleware/rbac.rs` → shared_http | 修路径（§3） |
| rustsec-pinned-audit-double-track-gate | RustSec pinned 审计双轨 | 已落地 E1 | `.github/workflows/oa4rust-supply-chain.yml:55-69`：`cargo-audit 0.22.2`；`tr -d '\r\n' < security/rustsec-db.rev` 校验 40 位 hex 后 `git fetch --depth=1 origin "$REV"` + `checkout --detach` + `rev-parse` 比对 | 保留 |
| secret-and-environment-info-governance | 密钥与环境信息治理 | 已落地 E1 | `AGENTS.md` 有 Secrets & Environment Data 章；守卫 `laiyipao/server/internal/domain/secrets_leak_test.go` 在主树 | 保留 |

### 2.7 testing（16 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| api-coverage-strategy | apis 覆盖上限决策 | 已落地 E1 | `oa4rust/frontend/packages/apis/src/index.ts` 存在（声明式 REST 映射层）；覆盖策略为决策记录，无需代码落点 | 保留 |
| behavior-compare-tolerance-and-evidence-discipline | 行为对比的容忍与取证 | 已落地 E2 | `scripts/cluster_behavior_diffs.py`、`generate_parity_tests.py`、`crates/parity` 在仓 | 保留 |
| coverage-achievement-analysis-2026-09-18 | 覆盖率达成分析（42.97%） | 历史快照 | 数字为 2026-09-18 快照（606/1410 语句、905 单测） | 合并/删除候选（§5） |
| final-achieve-95-coverage-report | 95% 收尾报告 | 历史快照 | 同上数字，重复 | 合并保留为唯一快照（§5） |
| final-coverage-report-2026-09-17 | 覆盖率报告 09-17 | 历史快照 | 同 42.97%，API 包 16.26%，SDK 19.95% | 删除候选（§5） |
| final-coverage-report | 早期版覆盖率报告 | 历史快照且口径冲突 | SDK 写 75.6%，与 09-17/09-18 两版的 19.95% 矛盾，同仓同日不可并存 | 删除候选（§5） |
| gfm-table-pipe-escaping | GFM 表格竖线转义 | 已落地 E1 | `augmentor/tests/unit/test_api_doc_endpoint_coverage_l210.py` 含 `split_cells`/`column_count` | 保留 |
| ledger-backlog-id-claim-roster | 账本编号认领名册 | 已落地 E1 | 账本 `augmentor/OPTIMIZATION_LOOP_2.md` + `test_backlog_mark_vocab_l253.py` | 保留 |
| ledger-dangling-citation-repin-policy | 账本游离短哈希重钉 | 已落地 E1 | 同上（账本守卫体系） | 保留 |
| ledger-not-commit-batch-hash-roster | 非提交型哈希点名 | 已落地 E1 | 同上 | 保留 |
| mutation-testing-operational-pitfalls | 变异测试运维坑 | 部分落地 | `augmentor/scripts/mutation/run.py` 主树不存在；仅 `.tools/augmentor/scripts/mutation/run.py` 副本存在（旧 checkout 镜像），`sample.py` 同样只在 `.tools` | 保留，标注脚本已撤出主树（§3、§4-B） |
| optional-dependency-latent-reds | 可选依赖潜伏红 | 已落地 E1 | `augmentor/tests/integration/test_vector_semantic_consumption_l216.py` 等引用 `faiss` 的测试在仓；修复路径（faiss 缺失时显式红而非静默） | 保留 |
| read-endpoint-artifact-boundary-and-receipt-redaction | 只读端点产物边界与脱敏 | 已落地 E1 | `augmentor/api/routes/{data,system_ops,config,dataset_tools,export}.py` 走 `deps.py` 统一落闸（`resolve_data_*` + `path_lock`）；`visualizer.py:41` 等 `output_dir` 解析在闸内 | 保留 |
| test-coverage-95-target-plan | 95% 覆盖率目标计划 | 历史快照（计划） | 同一批 42.97% 数字；计划未达成且已被后续决策取代 | 合并/删除候选（§5） |
| test-coverage-summary | 覆盖率状态摘要 | 历史快照 | 同上数字，重复 | 删除候选（§5） |
| windows-read-replace-permission-window | Windows 读侧撞 os.replace 的 EACCES 窗口 | 已落地 E1 | `augmentor/api/deps.py` 含 `path_lock`（写侧已锁）；读侧窗口为已知平台坑记录 | 保留 |

### 2.8 tooling-decisions（1 份）

| 文档 | 主题 | 状态 | 当前证据 | 处置 |
|---|---|---|---|---|
| oa-component-card-generation | 为 docs/oa4rust 生成模块卡/组件卡 | 未落地（目标已删） | `docs/oa4rust/` 整目录已从仓库移除（`Test-Path docs/oa4rust` = False）；文档 L17 自标「已删除」，L18-19 的 `docs/oa4rust/scripts/fill_responsibility.py`、`templates/module-card.md` 亦不存在 | 删除候选（§5） |

## 3. 失效的正文/related_components 引用（门禁不查这些）

共 11 份文档、13 处。`check-docs-integrity.mjs` 对它们全部放行，因为 `module` 字段已是真实路径。

| # | 文档 | 失效引用（行） | 当前真实位置 |
|---|---|---|---|
| 1 | architecture-patterns/dynamic-sql-retains-sqlx.md | `oa4rust/backend/crates/shared/src/middleware.rs`（L18） | `oa4rust/backend/crates/shared_http/src/middleware/`（mod/rbac/security/token/…） |
| 2 | architecture-patterns/seaorm-dual-pool-coexistence.md | `oa4rust/backend/crates/shared/src/db/mod.rs`（L18、L38 正文） | 双池构造 `oa4rust/backend/crates/orm/src/lib.rs`（`create_sea_orm_pool`） |
| 3 | best-practices/axum-handler-test-pool-pattern.md | `crates/shared/src/testing.rs`（L30）、`crates/shared/src/tests.rs`（L72） | `oa4rust/backend/crates/shared_testkit/src/testing.rs`（`pub fn test_pool()`） |
| 4 | best-practices/crud-save-patch-semantics.md | `oa4rust/backend/crates/shared/src/crud.rs`（L104） | `oa4rust/backend/crates/shared_http/src/crud.rs` |
| 5 | best-practices/input-validation-pattern.md | module/L17-18 写 `oa4rust/crates/*`（缺 `backend/`）；`oa4rust/crates/shared/src/error.rs`（L18） | `oa4rust/backend/crates/program_center_core_entity/src/lib.rs`；AppError 在 `oa4rust/backend/crates/shared_db/src/error.rs`；校验助手 `shared_http/src/input_validation.rs` |
| 6 | best-practices/crud-write-operations-pattern.md | module 与 related 写 `oa4rust/crates/*_core_entity`（L5、L17-18） | `oa4rust/backend/crates/*_core_entity` |
| 7 | best-practices/single-source-of-truth-migration-status.md | `docs/plans/`（L19） | 现行布局：`docs/work/<project>/plans/`（计划）+ `docs/work/cross/archive/`（归档） |
| 8 | integration-issues/nested-tokio-runtime-panic.md | module `oa4rust/crates/*/core_entity`（L5）、related `oa4rust/crates/shared`（L17） | 均补 `backend/` 前缀；shared 在 `oa4rust/backend/crates/shared` |
| 9 | security-issues/assemble-control-write-gates-round2.md | module `oa4rust/crates/*_assemble_control`（L6）；`oa4rust/backend/crates/shared/src/middleware/rbac.rs`（L18） | `oa4rust/backend/crates/*_assemble_control`；`oa4rust/backend/crates/shared_http/src/middleware/rbac.rs` |
| 10 | security-issues/browser-session-cookie-httponly-migration.md | `shared/src/middleware/{token,csrf,security}.rs`（L24-26） | `oa4rust/backend/crates/shared_http/src/middleware/{token,security}.rs`；无独立 csrf.rs（CSRF 逻辑在 security.rs） |
| 11 | security-issues/idor-vulnerability-write-handlers.md | `shared/src/middleware/rbac.rs`（L18） | `oa4rust/backend/crates/shared_http/src/middleware/rbac.rs` |
| 12 | testing/mutation-testing-operational-pitfalls.md | `augmentor/scripts/mutation/run.py`、`sample.py`（L23-24、L39） | 主树不存在；仅 `.tools/augmentor/scripts/mutation/run.py` 副本 |

（表内 12 行，其中 #5 含 module 与 related 两处、#6/#8/#9 含 module 前缀，合计 13+ 处。）

根因：`shared` 大 crate 被拆成 `shared_http` / `shared_db` / `shared_testkit` / `auth`，且 `crates/` 整体迁到 `backend/crates/`。`module` 字段随拆分同步更新过（门禁绿），正文与 `related_components` 没跟上。

## 4. 3 条新增建议（建议新写的 solution 条目）

1. **「文档门禁只守 frontmatter：related_components 与正文路径需要第二道闸」**
   落点：`best-practices/`（或扩 `scripts/check-docs-integrity.mjs`）。本轮实测 11 份文档 13 处失效引用在门禁绿的情况下共存。可做的最小机制：解析 `related_components` 列表项里形如 `(oa4rust|laiyipao|augmentor|docs|scripts)/...` 的 token，按子项目根消歧后判存在（门禁注释里已记录子项目相对路径的假阳性数据 5029/6407，需要按「首段 = 子项目名」白名单收窄）；反证注入：把一条 `related_components` 改成不存在的文件名，门禁必须精确报红。

2. **「`.tools/` 镜像目录会制造假存在：证据链必须落在主树」**
   落点：`testing/` 或 `development-workflow/`。本轮 `mutation-testing-operational-pitfalls` 点名的 `augmentor/scripts/mutation/run.py` 只在 `.tools/augmentor/scripts/mutation/run.py` 存在（旧 checkout 镜像），主树无。教训：用 `Get-ChildItem -Recurse` 全仓搜文件会把 `.tools/` 副本算成存在；判「工具还在不在」要以 `git ls-files` 面为准，或先按目录白名单排除 `.tools/`。附带可复现判据：`git ls-files augmentor/scripts/mutation` 为空。

3. **「里程碑快照文档要带 supersede 链与统一口径」**
   落点：`best-practices/`。同一批覆盖率数字在 6 份文档里出现三套互相矛盾的读数：`final-coverage-report` 写 SDK 75.6%，`final-coverage-report-2026-09-17` / `-09-18` 两版写 SDK 19.95%、API 包 16.26%；`coverage-achievement-analysis-2026-09-18`、`final-achieve-95-coverage-report`、`test-coverage-summary` 又重复同一 42.97%。同仓同日不该有多个「最终报告」。建议约定：快照类文档 frontmatter 加 `supersedes:`，同一指标只保留最新一份为正文、旧版在「历史读数」小节各留一行并标日期；口径变更（如 SDK 覆盖口径从源码行改语句）必须写在同一份文档里。

## 5. 3 条删除/修改建议

1. **合并 6 份覆盖率文档 → 1 份**（`testing/`：`coverage-achievement-analysis-2026-09-18`、`final-achieve-95-coverage-report`、`final-coverage-report-2026-09-17`、`final-coverage-report`、`test-coverage-95-target-plan`、`test-coverage-summary`）。
   保留 `final-achieve-95-coverage-report` 为唯一快照（并在文首加一句「口径：语句覆盖；SDK 75.6% 为旧口径读数，已作废」），其余 5 份删除；`test-coverage-95-target-plan` 的目标/障碍分析并入该快照的「计划与障碍」一节。理由：三套矛盾读数并存，读者无法判断哪份是现行；且 6 份里 5 份不含可复用规则。

2. **删除 3 份一次性事件记录 / 目标已消失的文档**：
   - `development-workflow/main-existing-reds-fix-2026-10-19.md`（一次性修红记录，具体数字已过时）
   - `development-workflow/dependabot-pr-triage-2026-10-18.md`（一次性分诊记录，无可复用规则）
   - `tooling-decisions/oa-component-card-generation.md`（目标目录 `docs/oa4rust` 已整体移除，生成脚本与模板均不存在；若想留方法论，压缩为一节并入文档工具规范即可）
   若 Captain 更保守，可改为移到 `docs/work/cross/archive/` 而不是删除；无论如何不应继续留在「共享方案」索引里被当作现行规则。

3. **修正 §3 的失效路径引用（改 11 份文档的正文/related_components）**，优先：
   - `oa4rust/backend/crates/shared/src/middleware/*` → `shared_http/src/middleware/*`（#1、#9、#10、#11）
   - `shared/src/db/mod.rs` → `crates/orm/src/lib.rs`（#2）
   - `shared/src/crud.rs` → `shared_http/src/crud.rs`（#4）
   - `shared/src/testing.rs` → `shared_testkit/src/testing.rs`（#3）
   - `shared/src/error.rs` → `shared_db/src/error.rs`（#5）
   - `oa4rust/crates/...` → `oa4rust/backend/crates/...`（#5、#6、#8、#9）
   - `docs/plans/` → `docs/work/<project>/plans/`（#7）
   - `augmentor/scripts/mutation/*` → 标注「脚本已撤出主树」（#12，见 §4-B）
   这一条与 §4-1 互为配套：改路径时把门禁扩到 `related_components`，否则下一个 crate 拆分还会再漂一次。

## 6. 验证方式与未完成项

- 门禁：`node scripts/check-docs-integrity.mjs`（基线绿，输出见 §0）。
- 存在性核对（节选，均在主树、排除 `.tools/` 副本）：`ActionResult` 字段枚举、`create_sea_orm_pool`、`test_pool`、`require_sheet_safe_fieldnames`、`max_versions`、`get_progress`、`actual_length`、`resolve_data_path`、`path_lock`、`raise_boundary_error`、`require_within_dir`、`SESSION_COOKIE_NAME`（`auth/src/lib.rs`）、`MEASURED_LETTERS`、`PLAYER_LOGIN_REQUIRED`、`_NonApiStaticMount`、`require_owner`/`require_admin`。
- 守卫测试存在性：`test_*_l210/253/272/274/295/296/305/306/307/308/309/310/311/312/313/314/315` 全部在主树命中。
- `.tools/` 判定：`augmentor/scripts/` 主树仅 `triage_tests.py`、`inject_defect_check.py`；`augmentor/scripts/mutation/` 不存在。
- 未做（按任务要求）：未修改任何产品代码；未 `git add`/`commit`。§4/§5 仅为建议，未执行删除或重写。
