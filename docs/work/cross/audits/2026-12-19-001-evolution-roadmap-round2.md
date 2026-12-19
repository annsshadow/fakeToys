# fakeToys 演进路线图 · 第二轮（2026-12-19）

- 来源：用户「全面看看整个仓库下一步都做什么进化最好，综合线上线下各种信息」（m00001）的第二轮盘点。
- 上一轮：`docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md`（P0-1..P0-4、P1-1..P1-5、P2-1..P2-4 已全部落地，见 §1.4）。
- 方法：可复现命令盘点 → 门禁三分类 → 遗留/待拍板项 → 线上对标（本环境正文不可达，事实只从 `web_search` snippet 提取，可信度分「snippet 直证 / 仅方向」两档）→ P0/P1/P2。
- 只读任务：本文件未改任何代码，未 git add/commit/push。

---

## §1 仓库盘点

### 1.1 子项目规模（可复现命令）

命令：`git ls-files <dir>` 计数；测试类文件按命名约定正则统计；Rust 成员数解析 `oa4rust/backend/Cargo.toml` 的 `members`。

| 子项目 | tracked | 语言分布 | 测试类文件 | 备注 |
|---|---|---|---|---|
| oa4rust | 2407 | 765 `.rs`、597 `.ts/.tsx`、73 `.vue`、504 `.md` | 650 | Rust workspace **74 个 member**（+根包=75 crate） |
| laiyipao | 1293 | 653 `.go`、468 `.ts`、41 `.vue` | 927 | Go `_test.go` 534 个 |
| augmentor | 749 | 635 `.py`、73 `.ts` | 498 | pytest 收集 ~1.08 万（`pytest --collect-only`） |
| llm-lab | 51 | 45 `.py` | 21 | 95 用例（README 记录） |
| auto-checkin | 63 | 48 `.ts` | 26 | 9 项覆盖率棘轮 |
| docs | 2211 | 800 `.md`、52 `.py`（站点/脚本） | — | Hugo + OINK 文档站 |

> 与 README 宣称值独立核对：member 74 / crate 75 / workflow 11 与 `check-docs-integrity.mjs` 的规模断言一致（t277 落地）。

### 1.2 CI 与门禁

- **11 条 workflow**（`Get-ChildItem .github/workflows`）：oa4rust-ci、oa4rust-web、oa4rust-supply-chain、laiyipao-ci、ai-platform-ci、ai-platform-cd、auto-checkin-ci、llm-lab-ci、supplychain-security、warnings-gate、docs。
- **孤儿判据**（`scripts/ci-workflow-gate.py` 的 `orphan_check()`）：`check-warnings.mjs` 的每个 CHECKS id 必须被某个 workflow 的 `--only` 覆盖，或在 `UNWIRED_CHECKS` 登记表里带非空理由；登记表腐尸/空理由同样红。实测输出：`orphan gate OK: 20 CHECKS ids (12 由 --only 覆盖，8 登记为不在 check-warnings 接线)`。

**三分类（2026-12-19 实测）**

| 类别 | 条目 |
|---|---|
| 已接线（12） | rust-lints、llm-lab、llm-lab-tests、augmentor-web、license、docs-integrity、script-paths、admin-config-drift、generated-tests、openapi-paths、generated-artifacts、r7-readonly-cross-check |
| 登记不接线（8） | rust（oa4rust-ci clippy `-D warnings`）、desktop/mobile（oa4rust-web 构建）、go/admin/miniapp（laiyipao-ci）、auto-checkin（auto-checkin-ci）、augmentor（ai-platform-ci compileall） |
| 仍孤儿（CHECKS id） | **0** |

**登记表理由过期核对**：逐条对照当前 workflow，8 条等价命令全部仍存在（clippy `oa4rust-ci.yml:104`、desktop/web 构建 `oa4rust-web.yml:101`、miniapp `build:h5`、`go vet` `laiyipao-ci.yml:124`、admin 构建 `:228`、auto-checkin `npm test` `auto-checkin-ci.yml:75`、compileall `ai-platform-ci.yml:106`）→ **0 条过期**。

**脚本级孤儿（不在 CHECKS 里）**：`check-slo.mjs`、`multi-instance-check.mjs` 仍无 CI 入口（只在 SOP 文档里），`test_security_baseline_tools.py` 无调用点，`supplychain-contract.test.mjs` 无 CI 调用（round1 已定性不接线）。工具/生成器（`add-license-headers.sh`、`ci-gate-body.py`、`ci-yaml-check.py`、`rust-env.sh`、`seed_java.py`、`trace-pull.mjs`）不是门禁。

### 1.3 遗留与待拍板项（`docs/work/**/{notes,audits,ops}` 检索「待拍板/待议/已拍板关闭/不做」共 165 行 / 45 文件）

| 项 | 出处 | 现状 | 分类 |
|---|---|---|---|
| C3 字段吞噬全量（`Json<Value>` 收敛） | `docs/work/cross/ops/2026-12-15-001-later-feasibility.md:17,51` | 触发条件（C1 Top200 + IN-FLIGHT 收尾）**已达到**；全量仍有 550 处 `Json<Value>` / 52 文件 | **其实可以做了**（只能 Top-N 分批） |
| C10 mobile/SDK 运行时拆分 | 同上 `:20,81` | 版本结论已明确（不升 Vue，拆 core），拆分本身季度级 | 需拍板（大） |
| D2 burn_cloud 火区 | 同上 `:105` | 依赖内容版本化，推荐季度后 | 未到时候 |
| 移动端原生/小程序 token 鉴权 | `docs/work/cross/ops/2026-11-14-001-current-state.md:163` | 已定性不做（写在台账的解除条件） | 已关闭 |
| `spent` 精确耗时 | 同上 `:164` | 已定性不做（对齐 参考实现信封） | 已关闭 |
| KNOWN_LIMITS 第 15 条（波次轮换地形） | `docs/work/cross/ops/2026-11-13-001-ledger-decisions.md:346` | 已拍板不做 | 已关闭 |
| x_portal 共享读臂 | 同上 `:313` | 维持现状 | 已关闭 |
| DiskCache._metadata / A280 / augmentor rowKey / admin Wiki / D5 地形 | round1 roadmap §4 | 已拍板关闭/待议 | 不重开 |

### 1.4 round1 已落地项（逐条核对后排除，不再进入本轮路线图）

P0-1（`warnings-gate.yml` 的 `--only` 含 admin-config-drift）、P0-2（`check-warnings.mjs` 的 r7 cmd 前置 `--self-test`）、P0-3（`ci-workflow-gate.py` 孤儿判据）、P0-4（README 指标 + `checkRepoScaleMetrics`）、P1-1（shared-coverage 改为 PR backend/push/dispatch 跑且带 needs）、P1-2（`laiyipao/server/scripts/coverage-gate.mjs:36` `THRESHOLD = 86`）、P1-3（`docs/work/cross/ops/2026-12-18-001-multi-instance-and-slo-sop.md`）、P1-4（`oa4rust-web.yml` 的 `e2e-live`）、P1-5（`supplychain-security.yml:224` sbom job）、P2-1（`row_type_audit.py` 的 int2/int4/int8 分族）、P2-2（t292 SeaORM 实体扫描）、P2-3（Dependabot，commit 1d301b7b0）、P2-4（t290 augmentor 缓存命中指标）。

---

## §2 线上对标

> **取证方式**：本环境 `web_fetch` 对全部域名被 SSRF 拦截（`prometheus.io` 实测解析到 198.18.5.141 私有地址；`jagreehal.github.io`、`sre.google`、`docs.rs`、`github.com` 同样被拦），`research` 也只能返回搜索摘要，浏览器后端 `bcdp` 为 `backend=none`。因此下面全部来源**正文不可达，仅 snippet**；事实只从 `web_search` 返回的摘要里提取，可信度只用两档：**snippet 直证**（摘要里写明了具体事实）与**仅方向**（摘要只说明有这回事）。URL 全部来自本轮真实搜索返回，未编造。

### 2.A 契约测试 / OpenAPI 对撞

| 来源（标题 / URL / 日期） | snippet 事实 | 本仓库现状（文件:行号） | 差距 | 可信度 |
|---|---|---|---|---|
| CI: contract checks · openapi-axum · https://jagreehal.github.io/openapi-axum/guides/ci/ · snippet 无日期 | 「Three checks cover the contract in CI: 1. A snapshot test keeps `openapi.json` in the repository in step with the code.」 | `scripts/check-warnings.mjs` 的 `openapi-paths` 项跑 `check_openapi_up_to_date.py`（生成物 diff） | 已有「文档与代码同步」，但只是生成物 diff | **snippet 直证** |
| Conformance · openapi-axum · https://jagreehal.github.io/openapi-axum/testing/conformance/ · snippet 无日期 | 「one call sends each documented operation a request built from nothing but the document, then checks each response against the document.」 | parity 有 200 条行为契约（`oa4rust/backend/crates/parity/src/behavior_specs.rs:1587` 断言 200 条），但按 handler 手写，不与 OpenAPI 文档对撞 | 缺「按 operation 校验请求/响应 schema」这一层 | **snippet 直证** |
| Schemathesis · https://schemathesis.io/ · snippet 无日期；CLI 文档 https://schemathesis.readthedocs.io/en/stable/tutorials/cli/ | 「Property-based testing: Schemathesis checks rules every response must follow and searches for inputs that break them」；CLI「tests in phases: examples, coverage, fuzzing, and stateful」 | e2e-live 轨已存在（`.github/workflows/oa4rust-web.yml` 的 `e2e-live`），有真后端 + PG | Schemathesis 需要活服务，最适合挂到 e2e-live 轨而不是 PR CI | **snippet 直证** |
| OpenAPI with utoipa · https://www.irurueta.com/backend/axum/openapi-with-utoipa.html · snippet 无日期 | 只说明 utoipa 6 / utoipa-axum 0.3 / axum 0.8 的组合，没有具体校验做法 | 仓库用 utoipa 生成 OpenAPI | 无新增信息 | 仅方向 |

**结论 A**：可落地的下一层是「operation 级 conformance」：在 e2e-live 轨上用 schemathesis（或 openapi-axum 的 conformance 思路）对已入库的 OpenAPI 跑一遍请求/响应 schema 校验；PR 只保留现有的生成物 diff。

### 2.B 指标基数门禁

| 来源（标题 / URL / 日期） | snippet 事实 | 本仓库现状（文件:行号） | 差距 | 可信度 |
|---|---|---|---|---|
| Metrics · OpenTelemetry 概念 · https://opentelemetry.io/docs/concepts/signals/metrics · 2026-07-02 | 「cardinality is the number of unique attribute combinations reported for it … cardinality drives the memory cost」 | laiyipao `/metrics` 是 Prometheus 文本（`laiyipao/server/internal/config/config.go:422`、`internal/httpapi/middleware.go:193`），不走 OTel SDK | 概念同源，但本仓库没有基数度量/上限 | **snippet 直证** |
| Metric cardinality limits in OpenTelemetry · https://opentelemetry.io/blog/2026/cardinality-limits-in-opentelemetry · 2026-08-06 | 「The default aggregation cardinality limit is 2000 combinations per metric stream.」 | 同上 | 本仓库无任何基数上限/守卫 | **snippet 直证** |
| Metrics SDK · OpenTelemetry 规范 · https://opentelemetry.io/docs/specs/otel/metrics/sdk · 2026-12-14 | `aggregation_cardinality_limit`：「maximum number of data points allowed to be emitted in a collection cycle by a single instrument」 | 同上 | 无对应配置面 | **snippet 直证** |
| cardinalitylint · Harbor v1.61.4 · https://pkg.go.dev/github.com/hurtener/Harbor@v1.61.4/internal/telemetry/cardinalitylint · snippet 无日期 | 「Is the Harbor metrics-cardinality enforcement checker … Metric labels only — span attributes are NOT in scope … the Prometheus-gatherer accessor seam」 | 无等价检查 | 可在 laiyipao 里做一个同构的 Go 检查（只扫 metric label） | **snippet 直证** |
| cardinalint · https://pkg.go.dev/github.com/getsadzeg/cardinalint · snippet 无日期 | 只有「Version: v0.1.0 · Go: 1.26.10」，没有行为描述 | 无 | 可作为 Go analyzer 候选，但事实不足 | 仅方向 |
| How to manage high cardinality metrics · Grafana · https://grafana.com/blog/how-to-manage-high-cardinality-metrics-in-prometheus-and-kubernetes/ · 2022-10-21 | 「labels that are randomly generated and have no upper limit … the number of time series could spike」 | 无守卫 | 需要 label 白名单/上界判据 | **snippet 直证** |

**结论 B**：本仓库是 Go + Prometheus 文本，OTel 的 2000 默认值不能直接搬；可落地的是「静态 label 判据」（禁止 user_id/session_id/trace_id 之类无上界 label）+「测试内抓一次 /metrics 断言序列数上限」。Harbor 的 cardinalitylint 只能借鉴思路（internal 包不能 import）。

### 2.C 供应链 / 构建溯源

| 来源（标题 / URL / 日期） | snippet 事实 | 本仓库现状（文件:行号） | 差距 | 可信度 |
|---|---|---|---|---|
| Using artifact attestations and reusable workflows to achieve SLSA v1 Build Level 3 · GitHub Docs · https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/increase-security-rating · snippet 无日期 | 「Building software with reusable workflows and artifact attestations … help you achieve SLSA v1.0 Build Level 3」 | 已接 Scorecard（`.github/workflows/scorecard.yml`）、SBOM（`supplychain-security.yml:224`）；无 attestation | 缺 provenance/attestation 产出 | **snippet 直证** |
| actions/attest · https://github.com/actions/attest · snippet 无日期 | 「Generate signed attestations for workflow artifacts.」 | 无 | 可直接用于 release 产物 | **snippet 直证** |
| Using artifact attestations to establish provenance for builds · GitHub Docs · https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations · snippet 无日期 | 「unfalsifiable provenance and integrity guarantees」 | 无 | 同上 | **snippet 直证** |
| Enhance build security and reach SLSA Level 3 with GitHub Artifact Attestations · GitHub Blog · https://blog.github.com/enterprise-software/devsecops/enhance-build-security-and-reach-slsa-level-3-with-github-artifact-attestations/ · 2024-12-19 | 分级描述：Level 1 provenance 可追溯但抗篡改弱…… | 无 attestation | 需要 release 轨 | **snippet 直证** |
| SLSA Level 3 on GitHub Actions · https://www.conceptualise.de/en/blog/slsa-level-3-github-actions · 2026-11-15 | 「Build L3: Provenance strongly resistant to forgery by tenants; signing secrets MUST NOT be……」 | 无 | L3 还要求 reusable workflow，不只是 attest | **snippet 直证** |

**结论 C**：`actions/attest` 是 GitHub 原生，不需要 slsa-github-generator 的可复用 workflow；但 GitHub 文档的口径是「reusable workflows + attestations」才到 SLSA v1 Build L3。本仓库的现实成本：需要有 release 产物轨（当前 `ai-platform-cd.yml` 只发布镜像/部署），并给 job 加 `id-token: write` 与 `attestations: write`。

### 2.D 迁移与零停机（含实查）

**仓库实查（不是搜索）**：

| 证据 | 结论 |
|---|---|
| `laiyipao/server/internal/store/store.go:264` `goose.NewProvider(goose.DialectPostgres, sqlDB, fsys, goose.WithSessionLocker(locker))` | 迁移走 goose Provider 的默认单事务，未用 `NoTx` |
| `grep CONCURRENTLY laiyipao/server/migrations/*.sql` | 只在注释里出现（00019/00020/00021/00022/00023/00034/00035/00036/00037/00038/00039 共 11 个文件），**没有任何一处真的使用 CONCURRENTLY** |
| `00034_verification_verifier_id_index.sql:24-27`、`00035_admin_audit_target_index.sql:24-27` | 有整节「# 为什么不用 CONCURRENTLY」：单事务 + `CREATE INDEX CONCURRENTLY` 不能进事务块 |
| `00040_admin_idempotency_created_index.sql:23` `CREATE INDEX IF NOT EXISTS idx_admin_idempotency_created` | 普通建索引（无 CONCURRENTLY）⇒ **没有踩事务坑**；但它是唯一建索引却没有写理由注释的迁移（文档一致性缺口，low） |

| 来源（标题 / URL / 日期） | snippet 事实 | 本仓库现状 | 差距 | 可信度 |
|---|---|---|---|---|
| Zero-downtime changes · goose · https://pressly.github.io/goose/guides/zero-downtime/ · 2026-12-13 | 「During a deploy, two versions of your application can use the same Postgres database. Keep each migration compatible with both versions and limit how long it locks busy tables. ## Expand, then contract」 | 迁移单事务（store.go:264）；无 expand/contract 规则文档 | 缺「何时 expand/contract」的判据 | **snippet 直证** |
| `CREATE INDEX CONCURRENTLY` cannot run inside a transaction block · goose issue #292 · https://github.com/pressly/goose/issues/292 · snippet 无日期 | 标题即错误信息；State: closed | 未使用 CONCURRENTLY，因此未踩 | 若将来要 CONCURRENTLY，必须退出事务 | **snippet 直证** |
| SQL file annotations · goose · https://pressly.github.io/goose/reference/annotations/ · 2026-12-13；NO TRANSACTION annotation is case sensitive · issue #765 · https://github.com/pressly/goose/issues/765 | 存在 `NO TRANSACTION` 注解（大小写敏感，issue #765 标题直证） | 迁移文件里未使用该注解 | 逃生通道存在但未成文 | **snippet 直证** |
| `CREATE INDEX CONCURRENTLY` with `GoMigrationNoTx` failing · goose issue #794 · https://github.com/pressly/goose/issues/794 · snippet 无日期 | State: open——即使 NoTx，CONCURRENTLY 仍有失败坑 | 不适用（未使用） | 用逃生通道前要读 | **snippet 直证** |
| Zero-downtime schema changes with expand and contract · https://fenixara.com/zero-downtime-schema-changes-with-expand-and-contract/ · 2026-11-27 | 「lock_timeout first, always」 | 迁移未统一设 `lock_timeout` | 建索引持锁会排队阻塞 | **snippet 直证** |

**结论 D**：**没有踩 CONCURRENTLY 事务坑**（00040 与 00034 都是普通 `CREATE INDEX`；惯例在 00034/00035 等处已成文），因此**不升 P0**。真正可做的是把「何时该退出事务 + CONCURRENTLY + lock_timeout」写成判据，并补齐 00040 的注释（P2）。

---

## §3 路线图

> **§2 之后的排序调整**：方向 D 实查结论是「没有踩 CONCURRENTLY 事务坑」（00040/00034 都是普通 `CREATE INDEX`，`store.go:264` 单事务），所以**不升 P0**，只把「逃生通道判据」记为 P2-5；方向 A 的 operation 级 conformance 需要活服务，挂到已有 e2e-live 轨（P1-6）；方向 C 的事实更新进 P2-2。

### P0（下一批就做，≤5）

#### P0-1 行类型审计纳入 VIEW 列

1. **现状**：`row_type_audit.py` 的 `parse_migrations()` 只解析 `CREATE TABLE`/`ALTER TABLE`（`oa4rust/backend/scripts/row_type_audit.py:77-110`）。migrations 里有唯一视图 `PP_E_APPLICATION`（`grep -rn "CREATE VIEW" oa4rust/backend/migrations/*.sql` 只命中 `112_fix_fresh_db_500_endpoints.sql:73`），全 crate 有 54 处 `FROM PP_E_APPLICATION`（`grep -rc "FROM PP_E_APPLICATION" oa4rust/backend/crates/processplatform_assemble_surface/src/*.rs`），因视图不在列类型表而全部跳过。
2. **目标**：视图列进入列类型表（继承底层表列的可空性/类型），从视图读的行同样参与 [A]/[T] 判定。
3. **验收**：`cd oa4rust/backend && python scripts/row_type_audit.py --self-test` → 期望全 PASS（含新增注入臂：视图可空列非 Option 读必须红）；`python scripts/row_type_audit.py --check` → 期望 exit 0。
4. **工作量**：小（视图解析复用 SELECT 投影 + 底层表列查找；自检臂复用现有夹具框架）。
5. **依赖**：无。
6. **风险/不做**：视图背后是 JOIN/表达式时列可空性无法精确推出，只能保守按可空处理（会多一点候选）；不做则视图读永远是不可见的盲区。

#### P0-2 孤儿测试接线：test_security_baseline_tools.py

1. **现状**：`scripts/tests/test_security_baseline_tools.py` 无任何调用点（`Select-String -Path .github/workflows/*.yml,scripts/*.* -Pattern test_security_baseline_tools` 0 命中）；它守护的 `security-baseline-tools.py` 在 `supplychain-security.yml:131` 真跑。
2. **目标**：该测试进 CI（cheap-gates 或 supplychain-security 的对应 job），失败即红。
3. **验收**：`python -m pytest scripts/tests/test_security_baseline_tools.py -q` → 期望 exit 0；工作流里出现该命令；`python scripts/ci-workflow-gate.py --self-test` → 期望 exit 0。
4. **工作量**：小（一条 step + 依赖 pytest）。
5. **依赖**：无。
6. **风险/不做**：基线工具的语义回归无守卫，只能靠人工。

#### P0-3 SLO / 多实例检查的 dispatch 入口

1. **现状**：`scripts/check-slo.mjs`、`scripts/multi-instance-check.mjs` 无 CI 入口（§1.2）；SOP 已存在（`docs/work/cross/ops/2026-12-18-001-multi-instance-and-slo-sop.md`）。
2. **目标**：一个 `workflow_dispatch`（带输入：结果 JSON / 实例 URL）即可跑这两项，失败可见。
3. **验收**：`python scripts/ci-workflow-gate.py` → 期望 exit 0；`python scripts/ci-workflow-gate.py --self-test` → 期望 exit 0；`python scripts/ci-workflow-gate.py --stats --workflows .github/workflows/warnings-gate.yml` → 期望输出新增 job 的统计行。
4. **工作量**：中（要定义输入、PG/双实例准备、契约分类 always_on/optional）。
5. **依赖**：P0-1/P0-2 无关；需要 SOP 里的前置说明。
6. **风险/不做**：两项门禁继续停在「写了但没人跑」，SOP 也会腐烂。

#### P0-4 覆盖率地板与实测对齐

1. **现状**：`oa4rust-ci.yml` 的 shared-coverage 地板 92.5，而 2026-12-18 实测 91.86%（`docs/work/oa4rust/notes/2026-12-18-001-rust-coverage-traceability.md`）；地板只在 dispatch 判定，避免 PR 立刻红。
2. **目标**：地板改为「当前实测向下取整」并保持 dispatch 判定；下次回退小于地板即红。
3. **验收**：`cd oa4rust/backend && cargo llvm-cov -p shared --lib --fail-under-lines 91`（CI 环境可跑；本地需 llvm-cov + PG）→ 期望 exit 0；`python scripts/ci-workflow-gate.py` → 期望 exit 0。
4. **工作量**：小（一行地板 + 一条 note）。
5. **依赖**：无。
6. **风险/不做**：地板永久高于实测 = 永久不敢接进 push；不做则覆盖率数字只增不减地「被记录」，没有棘轮。

### P1（本季度）

#### P1-1 C3 字段吞噬 · Top-N 第一批（**前置已改：先修尺子**）
1. **现状**：550 处 `Json<Value>` / 52 文件；触发条件已达到（`2026-12-15-001-later-feasibility.md:17`）。
2. **⚠️ 2026-12-19 复核结论（captain 亲查）**：**Top-N 排序当前不可信，P1-1 必须先修工具**（已派 t325）。
   - 基线读数：`field-inventory: OK (handlers=557, selects=546, serialized_keys=81, unbacked_keys=103, unused_columns=280, unparsed=4)`。
   - **缺陷 A（静默丢弃 188/647）**：`crates/processplatform_assemble_surface/src/routes.rs` 注册 647 个路由处理器，快照只收 459 个。丢弃点是 `scripts/field_inventory_snapshot.py` 的 `if not (inv.select_columns or inv.select_tables or inv.serialized_keys or inv.row_columns): continue` —— 不留 `unparsed`、不进 `handlers`。188 个里 179 个在本 crate 有 fn 定义、131 个可达 SQL 或序列化。
   - **缺陷 B（from_row 跨函数不追踪）**：`u2_snap_list_offset`（18 列全记 unused）实际被 `snap_list_my_paging_page_size_size` 经 `u2_snap_page_json` → `SnapRow::from_row` 消费，而 `u2_snap_page_json` 本身就在被丢弃的 188 个里；`u2_att_get_with_check`（16 列）被 `attachment_u2_get_by_work` 等 9 个调用方经 `AttachmentRow::from_row` 消费。对照样本 `snap_u2_get`（`crates/processplatform_assemble_surface/src/snap.rs:8-24`）直接 `SELECT {U2_SNAP_COLS}` + `from_row`，追踪正确、unused=0。
   - **为什么必须先修**：280 个 unused 里已定位 34 列属误报（18+16），而 Top-N 榜首 11 个「浪费最多」的函数**全是 helper**（`u2_snap_manage_paging` 20、`u2_snap_manage_cursor` 20、`u2_att_list_work_with_files` 20、`u2_snap_page_all` 19、`snap_u2_download` 19 …）。按现排名派活 = 给 helper 减列 = 直接丢字段。
3. **目标**：先修 `field_inventory_snapshot.py`（t325），再按修好后的 Top-N 分批把高频端点的 `Json<Value>` 收敛为 typed DTO。
4. **验收**：`cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` → 期望 exit 0 且 `unused_columns` 下降；受影响 crate `cargo test --lib` exit 0。**修工具阶段另需注入自证**（人为破坏一处追踪后工具必须变红）。
5. **工作量**：大（分批）。
6. **依赖**：t325（工具修复）必须先完成；之后 captain 拍板每批 N。
7. **风险/不做**：一次性全量高风险（文档已写），不做则字段吞噬持续；**在工具修好前派活风险更高——会把误报当浪费改坏功能**。

#### P1-2 C10 mobile/SDK 运行时拆分（需拍板）
1. **现状**：结论已定「不升 Vue、拆 core」（`later-feasibility.md:81` 引用 `pnpm-workspace.yaml:53-70`）。
2. **目标**：mobile 运行时与桌面/SDK 解耦，可独立构建。
3. **验收**：`cd oa4rust && pnpm typecheck` → 期望 exit 0；`pnpm --filter @oa4rust/mobile build:h5` → 期望 exit 0。
4. **工作量**：大（季度级）。
5. **依赖**：P1-1 无关；需要产品确认。
6. **风险/不做**：mobile 与桌面耦合继续加深。

#### P1-3 SBOM base/head 差异门禁
1. **现状**：`supplychain-security.yml:224` 只生成并校验入库 SBOM 一致，没有「新增依赖风险」比对。
2. **目标**：PR 上对比 base/head SBOM，只对**新引入**的依赖开红（参照 sbomgate 思路）。
3. **验收**：`python scripts/security-baseline-tools.py --help` 能列新子命令；对一次人为新增依赖的 PR diff 非空即 exit 1（注入夹具）。
4. **工作量**：中。
5. **依赖**：P0 无。
6. **风险/不做**：SBOM 只是静态文件，新依赖风险靠人看。

#### P1-4 前端可访问性门禁（axe-core）
1. **现状**：desktop/mobile 无 axe 门禁；mobile 的 ARIA 负结果已记录（`2026-11-14-001-current-state.md:1403,1586`）。
2. **目标**：对关键页面跑 axe（serious/critical 为门禁），并把基线写入 exemptions。
3. **验收**：`cd oa4rust && pnpm test:a11y`（新增脚本）→ 期望 exit 0 或只报基线内违规；注入一个缺少可访问名的按钮必须红。
4. **工作量**：中（依赖 @axe-core/playwright 或 axe-core + vitest）。
5. **依赖**：需要决定用 Playwright 还是 vitest 环境。
6. **风险/不做**：可访问性回归无人守。

#### P1-5 e2e-live 实跑验证与种子补齐
1. **现状**：`oa4rust-web.yml` 的 e2e-live 已接线（t288），但从未实跑；live-gui 的通讯录用例需要组织 seed。
2. **目标**：dispatch 跑一次并记录 passed/failed/skipped；补齐最小种子。
3. **验收**：一次成功的 e2e-live artifact（playwright report）且 job exit 0；或明确记录 skip 原因清单。
4. **工作量**：中。
5. **依赖**：需要可用的 Linux CI。
6. **风险/不做**：接线了但永远没跑过 = 另一种孤儿。

#### P1-6 OpenAPI operation 级 conformance（挂 e2e-live 轨）
1. **现状**：`openapi-paths` 只比生成物 diff；parity 200 条行为契约是手写的（`behavior_specs.rs:1587`），没有按 OpenAPI operation 校验请求/响应 schema（§2.A：openapi-axum conformance、Schemathesis 均为此类）。
2. **目标**：在 e2e-live 轨（真后端 + PG）跑一遍 schemathesis（或等价 conformance），只报告不阻塞 PR，逐步把失败收进基线。
3. **验收**：`cd oa4rust && pnpm exec schemathesis run http://127.0.0.1:5173/oa4rust-api/openapi.json --checks all` → 期望产出可读报告（或 exit 0 且报告入库）；注入一个 schema 不符的响应字段必须出现在报告里。
4. **工作量**：中。
5. **依赖**：P1-5（e2e-live 能实跑）。
6. **风险/不做**：OpenAPI 文档与实现继续各说各话，契约层只有生成物 diff。

### P2（有余力再看）

#### P2-1 OpenSSF Scorecard 定时轨
1. **现状**：未跑 Scorecard。
2. **目标**：定时跑 scorecard action，产出 SARIF/报告（不阻塞 PR）。
3. **验收**：`python scripts/ci-workflow-gate.py` exit 0 且新 workflow 在契约中分类正确。
4. **工作量**：小。
5. **依赖**：无。
6. **风险/不做**：供应链姿态没有外部标准对照。

#### P2-2 SLSA provenance（镜像/发布物）
1. **现状**：`ai-platform-cd.yml` 构建镜像但无 provenance attestation；`.github/workflows/scorecard.yml` 已接 Scorecard，SBOM 由 `supplychain-security.yml:224` 产出，但没有签名 attestation。
2. **目标**：用 GitHub 原生 `actions/attest`（见 §2.C）给 release 产物/镜像出签名 provenance；SLSA v1 Build L3 还要求 reusable workflow（GitHub Docs 口径），分两步走。
3. **验收**：`gh attestation verify <artifact> --repo <owner>/<repo>` → 期望 `Verification succeeded`（CI 上跑；本机无网络/无 release 产物）。
4. **工作量**：中（需要 release 轨 + `id-token: write` + `attestations: write`）。
5. **依赖**：需要先有「release 产物」的固定轨（当前 CD 只部署）。
6. **风险/不做**：发布物来源不可证，SBOM/Scorecard 也只是旁证。

#### P2-3 嵌套泛型内层类型
1. **现状**：`row_type_audit.py` 只取外层类型（如 `Option<Vec<String>>` 的 Vec），生产 6 处。
2. **目标**：解析到内层，外层 Option 仍不 panic，但内层类型可做 [T] 比对。
3. **验收**：`cd oa4rust/backend && python scripts/row_type_audit.py --self-test` exit 0（新增夹具）。
4. **工作量**：小。
5. **依赖**：无。
6. **风险/不做**：内层类型错配（如 `Option<Vec<String>>` 读 BYTEA）不可见。

#### P2-4 指标基数门禁（laiyipao）——✅ 已落地
1. **现状**：`/metrics` 为 Prometheus 文本（`laiyipao/server/internal/config/config.go:422`、`internal/httpapi/middleware.go:193`），无基数守卫；OTel 默认每 metric stream 上限 2000（§2.B）。
2. **目标**：静态禁止无上界 label（user_id/session_id/trace_id 等），并在测试内抓一次 `/metrics` 断言序列数上限。
3. **落地（commit `06d3140cd`，`laiyipao/server/internal/httpapi/metrics_cardinality_test.go`，525 行）**：
   - 静态臂用 go/ast 扫三种 label 构造形（格式化串、`prometheus.Labels` 字面量、`WithLabelValues` 实参），拒绝 `Params`/`Path`/`Header`/`Get` 选择器与 `uid`/`user_id`/`session_id`/`trace_id`/`request_id` 一族；白名单仅 `metrics.go` 的 `e.UserID`（snapshot 只留前 10 + `accessErrTopCap=256` ⇒ 序列上限 10）。
   - 动态臂 `metricsSeriesLimit = 2000`（出处：OTel 每 metric stream 默认上限，t322 取证）。实测「序列数 62（上限 2000）」；注入 2001 条 user 序列后「序列数 2053（上限 2000）」击穿。
   - 反空扫自证：断言扫到 label 构造数 > 0，实测「扫到 3 处 label 构造」。
   - 注入反证原文：静态 `metrics.go:85 label "user_id" 来源 "strconv.Itoa(uid)"：无界身份字段 uid`；动态 `序列数 2063 超过上限 2000`。
4. **验收**：`cd laiyipao/server && go test ./internal/httpapi/ -run 'Metrics' -count=1 -v` → 5 个用例全 PASS（ok 0.084s）；`go build ./...` exit 0。
5. **工作量**：中（已完成）。
6. **风险/不做**：一次热点请求可能把时序基数打爆，拖垮监控与进程内存。

#### P2-5 迁移逃生通道判据 + lock_timeout ——✅ 已落地
1. **现状**：迁移单事务（`laiyipao/server/internal/store/store.go:264`），全部建索引迁移都用普通 `CREATE INDEX`；`00040_admin_idempotency_created_index.sql:23` 没写理由注释（§2.D）。
2. **落地（commit `55bc38bad`）**：
   - `00040_admin_idempotency_created_index.sql` 在 `-- +goose Up` 前补「# 为什么不用 CONCURRENTLY」一节（+12 行，SQL 未动），指向判据文档。
   - 新增 `docs/work/laiyipao/notes/2026-12-19-002-migration-concurrently-criteria.md`。
   - **判据（可判定）**：表 ≥ **1,000,000 行** 且处写主路径才退出事务。依据：btree 线性构建每行 1–3µs ⇒ 100 万行 1–3s，已逼近 `DB_ACQUIRE_TIMEOUT` 默认 5s（`laiyipao/server/internal/config/config.go:570`）。
   - **关键事实**：迁移池显式 `statement_timeout=0`、`lock_timeout=0`（`store.go:315-316`）⇒ 等锁**无上限**，逃生通道必须自己 `SET lock_timeout`。
   - **诚实标注（文档 :54）**：00040 注释里的「5 万行」实测是**扫描**耗时（Seq Scan 3.66ms → Index Scan 0.29ms），不是建索引耗时，不能当门槛依据。
   - **反例**：全仓加 `NO TRANSACTION` 会失去整篇迁移原子回滚、goose 版本表与实际状态可能不一致、CONCURRENTLY 失败留 INVALID 索引需人工 DROP 重试（goose #292 / #765 / #794、PG 文档）。
   - 本轮普查**没有**发现任何表接近门槛，因此未给任何迁移加 `NO TRANSACTION`。
3. **验收**：`cd laiyipao/server && go build ./...` 0；`go test ./internal/store/... -count=1` 0（ok 122.638s）；`node scripts/check-docs-integrity.mjs` 0（63 份 solutions、失效 0）。
4. **工作量**：小（已完成）。
5. **风险/不做**：大表建索引时长时间持锁阻塞写入，部署窗口变长；逃生通道没有判据时会临场发明。

---

## §4 不建议做

| 项 | 理由 |
|---|---|
| DiskCache._metadata 改结构 | 已拍板关闭（round1 §4）。 |
| A280 剩余 7 处 raise_internal_error | 已拍板关闭，保留 500。 |
| augmentor 纯展示表 index rowKey | 已拍板关闭。 |
| admin Wiki 主配置吞错 | 待议，无新证据。 |
| D5 波次轮换地形 | 待拍板，属产品决策。 |
| 移动端原生/小程序 token 鉴权 | 已定性不做，解除条件写在台账（`current-state.md:163`）。 |
| `spent` 精确耗时 | 已定性不做（对齐参考实现信封）。 |
| KNOWN_LIMITS 第 15 条 | 已拍板不做（`ledger-decisions.md:346`）。 |
| 一次性全量 C3 字段吞噬 | 文档明确高风险，只能 Top-N 分批。 |
| oa4rust lint/format 重新设为 CI 门禁 | `oa4rust-web.yml:92-95` 已说明与契约测试的 sha256 钉死冲突。 |

---

## §5 是否可直接派单

| P0 | inScope 文件 | verify 命令 | 可派单 |
|---|---|---|---|
| P0-1 | `oa4rust/backend/scripts/row_type_audit.py`、`oa4rust/backend/scripts/row_type_audit.snapshot.json` | `cd oa4rust/backend && python scripts/row_type_audit.py --self-test && python scripts/row_type_audit.py --check` | 是 |
| P0-2 | `.github/workflows/warnings-gate.yml`、`scripts/tests/test_security_baseline_tools.py` | `python -m pytest scripts/tests/test_security_baseline_tools.py -q` + `python scripts/ci-workflow-gate.py --self-test` | 是 |
| P0-3 | `.github/workflows/warnings-gate.yml`（或新 workflow）、`scripts/workflow-gate-contract.yml`、`docs/work/cross/ops/2026-12-18-001-multi-instance-and-slo-sop.md` | `python scripts/ci-workflow-gate.py && python scripts/ci-workflow-gate.py --self-test` | 是 |
| P0-4 | `.github/workflows/oa4rust-ci.yml`、`docs/work/oa4rust/notes/2026-12-18-001-rust-coverage-traceability.md` | `cd oa4rust/backend && cargo llvm-cov -p shared --lib --fail-under-lines 91` | 是（本地需 llvm-cov+PG，CI 可跑） |

### 如果只能做三件事

1. **P0-1（VIEW 列）**：它是审计面里最后一块「结构性看不见」的盲区，且可注入证伪、工作量小。
2. **P0-3（SLO/多实例 dispatch）**：把两份「写了但没人跑」的门禁变成可触发入口，直接消灭孤儿。
3. **P0-4（覆盖率地板）**：一行改动把「记录覆盖率」变成「覆盖率棘轮」，防止长期回退。

理由：三者都满足「可证伪、可回归验证、有明确 inScope 与 verify 命令」，且互不依赖；C3/C10 属产品决策，需 captain 先拍板。

---

## §6 来源与限制

### 6.1 本次线上来源（全部来自本轮 `web_search` 真实返回；正文不可达，仅 snippet）

| # | 来源 | URL | snippet 日期 |
|---|---|---|---|
| A1 | CI: contract checks · openapi-axum | https://jagreehal.github.io/openapi-axum/guides/ci/ | 无 |
| A2 | Conformance · openapi-axum | https://jagreehal.github.io/openapi-axum/testing/conformance/ | 无 |
| A3 | Schemathesis | https://schemathesis.io/ | 无 |
| A4 | Schemathesis CLI 文档 | https://schemathesis.readthedocs.io/en/stable/tutorials/cli/ | 无 |
| A5 | OpenAPI with utoipa · Irurueta Docs | https://www.irurueta.com/backend/axum/openapi-with-utoipa.html | 无 |
| B1 | Metrics · OpenTelemetry | https://opentelemetry.io/docs/concepts/signals/metrics | 2026-07-02 |
| B2 | Metric cardinality limits in OpenTelemetry | https://opentelemetry.io/blog/2026/cardinality-limits-in-opentelemetry | 2026-08-06 |
| B3 | Metrics SDK · OpenTelemetry 规范 | https://opentelemetry.io/docs/specs/otel/metrics/sdk | 2026-12-14 |
| B4 | cardinalitylint · Harbor v1.61.4 | https://pkg.go.dev/github.com/hurtener/Harbor@v1.61.4/internal/telemetry/cardinalitylint | 无 |
| B5 | cardinalint | https://pkg.go.dev/github.com/getsadzeg/cardinalint | 无 |
| B6 | How to manage high cardinality metrics · Grafana | https://grafana.com/blog/how-to-manage-high-cardinality-metrics-in-prometheus-and-kubernetes/ | 2022-10-21 |
| C1 | GitHub Docs · attestations + reusable workflows → SLSA v1 Build L3 | https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/increase-security-rating | 无 |
| C2 | actions/attest | https://github.com/actions/attest | 无 |
| C3 | GitHub Docs · attestations for provenance | https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations | 无 |
| C4 | GitHub Blog · SLSA Level 3 with Artifact Attestations | https://blog.github.com/enterprise-software/devsecops/enhance-build-security-and-reach-slsa-level-3-with-github-artifact-attestations/ | 2024-12-19 |
| C5 | SLSA Level 3 on GitHub Actions · Conceptualise | https://www.conceptualise.de/en/blog/slsa-level-3-github-actions | 2026-11-15 |
| D1 | Zero-downtime changes · goose | https://pressly.github.io/goose/guides/zero-downtime/ | 2026-12-13 |
| D2 | goose issue #292 · CONCURRENTLY in transaction | https://github.com/pressly/goose/issues/292 | 无 |
| D3 | SQL file annotations · goose | https://pressly.github.io/goose/reference/annotations/ | 2026-12-13 |
| D4 | goose issue #765 · NO TRANSACTION case sensitive | https://github.com/pressly/goose/issues/765 | 无 |
| D5 | goose issue #794 · CONCURRENTLY with GoMigrationNoTx | https://github.com/pressly/goose/issues/794 | 无 |
| D6 | Zero-downtime schema changes with expand and contract | https://fenixara.com/zero-downtime-schema-changes-with-expand-and-contract/ | 2026-11-27 |

### 6.2 限制

- **正文不可达**：本环境 `web_fetch` 对全部域名被 SSRF 拦截（`prometheus.io` 实测解析到 198.18.5.141 私有地址，`jagreehal.github.io`、`sre.google`、`docs.rs`、`github.com` 同样被拦），`research` 也只能拿到摘要，浏览器后端 `bcdp` 为 `backend=none`。§2 的事实只来自上表的 snippet，可信度已两档标注（snippet 直证 / 仅方向）。
- 盘点数字是 2026-12-19 工作树的快照；并发成员仍在提交，行号/计数可能随后漂移。
- 「待拍板」项来自台账文档，不代表 captain 的最新口径；实际是否解冻以 captain 为准。
- 覆盖率、SLO、多实例、Actions 实跑相关命令需要真实环境，本轮只做结构、文档与本地可跑的验证。

---

## §7 执行追踪（本机时钟 2026-12-18，分支 `opt1000/laiyipao-r660`）

只记录「已落地 / 在途」两类可核对的事实；未列出的条目视为未开始。行号以本工作树为准。

| 条目 | 状态 | 证据 |
|---|---|---|
| P0-1 行类型审计纳入 VIEW 列 | 已落地 | `e07f8fc35` |
| P0-2 孤儿测试接线：test_security_baseline_tools.py | 已落地 | `.github/workflows/warnings-gate.yml:157-159`（`pytest scripts/tests/test_security_baseline_tools.py -q`） |
| P0-3 SLO / 多实例检查的 dispatch 入口 | 已落地 | `.github/workflows/warnings-gate.yml:235-281`（`ops-checks`，`workflow_dispatch`） |
| P0-4 覆盖率地板与实测对齐 | 已落地 | `b59a9e881`（理由）、`107f06d97`（依据） |
| P1-1 C3 字段吞噬 | 在途（分批） | 第一批 `89077e614`（t338）；第二批 `c3ba554f0`（t346：`preview_surface`/`data_work_id`/`form_v2` 回退分支）；第三批 `de641c0a4`（t350：`filter_attr_options` 元素 + `attachment_u2_id_available`，unbacked 101→97）；surface crate 已收敛完，下一批需换 crate 并为该 crate 建独立字段清单快照 |
| P1-2 C10 mobile/SDK 运行时拆分 | 已拍板 B = 启动拆分 | 2026-12-18 18:50 用户拍板 B（季度级投入立即开工）；底线固定：不升 mobile Vue。详见 §7.4 |
| P1-3 SBOM base/head 差异门禁 | 已落地 | `cd1c10f79`（t341：base 侧用 head 生成器重放）、`8d635d8dc`（t343：name 级判据 + `scripts/sbom-accepted-additions.json` 5 条已复核精确清单）；PR 跑 `50253269679` success |
| P1-4 前端可访问性门禁（axe-core） | 已落地 | `2de61b0d1` |
| P1-5 e2e-live 实跑验证与种子补齐 | 已落地（首次全绿） | 前置 `14578cfd4`、`fd83c8d18`；`24d874c80`（t347 定案 403=CSRF Origin 不匹配，`APP_PUBLIC_ORIGIN`；t348 待办/待审文档幂等种子）；`e94644797`（修 postgres 镜像 digest 拼写 f1f3→f1c3）。首跑 50258064958 = 44 passed / 2 failed / 17 skipped → 修两处过时断言：`250d09984`（t354 app-coverage：`NConfigProvider` 已在 283bc16d4 有意移除，改断言设计系统挂载）、`6d3c6cb80`（t355 密码不一致用例改 `#newPwd`/`#confirmPwd`）。**复跑 run 50260983637（head 250d09984）= 46 passed / 17 skipped / 0 failed，gate success** |
| P1-6 OpenAPI operation 级 conformance | 已落地 | `5c5643f66`；`docs/work/oa4rust/audits/2026-12-18-001-openapi-operation-conformance.md` |
| P2-1 OpenSSF Scorecard 定时轨 | 已落地 | `3cf8c7d96`（t315：`.github/workflows/scorecard.yml`，weekly + dispatch，无 PR 触发） |
| P2-2 SLSA provenance（镜像/发布物） | 已落地（最小一步，L2 量级） | `2772288c8`（t359：`ai-platform-cd.yml` tag 轨为镜像 digest 出 GitHub 原生 build provenance；非 L3）；note `2026-12-19-009-slsa-provenance.md` |
| P2-3 嵌套泛型内层类型 | 已落地 | `2e8aa95e9` |
| P2-4 指标基数门禁 | 已落地 | `06d3140cd`（roadmap 标注 ✅） |
| P2-5 迁移逃生通道判据 + lock_timeout | 已落地 | `55bc38bad`（roadmap 标注 ✅） |

在途单（截至本表写入时）：t344 augmentor 清空响应缓存端点、t345 e2e-live 种子、t346 C3 第二批。

### §7.1 追加（2026-12-18 16:50 本机时钟）

- 线上对标补两份（t349 `8595a8e91` laiyipao；t353 `f622ee354` augmentor）：`docs/work/cross/research/2026-12-18-laiyipao-online-benchmark.md`、`.../2026-12-18-augmentor-online-benchmark.md`。均只用搜索摘要（web_fetch 被 SSRF 拦），逐条标可信度。
- laiyipao 留存 cohort：`event_cohorts` 是占位表（00032_telemetry_events.sql:41，无写入/读取/接口）→ 设计 note `195b39f36`（`docs/work/laiyipao/notes/2026-12-19-003-retention-cohort-design.md`），实现 t352 在途。
- augmentor 响应缓存运维闭环：`e6a88afc0`（t344，`POST /api/cache/response/clear` + System 页按钮）。
- t344/t346/t347/t348/t349/t350/t353 均已提交并推送；工作树中另有 t352 的在途改动（laiyipao retention）与 t354/t355 的在途改动。
- 模型说明：按用户要求下一轮成员尽量用不同 provider 的低价模型（从低到高）。本机已公布可用：`workbuddy/hy4flash-free`（x0.00）、`workbuddy-global/hy4flash-free`（x0.00）；`dsh-opencode-go` 无已公布模型。16:30 尝试新成员 srv-oc2（workbuddy）/aug-oc2（workbuddy-global）均 429 配额耗尽（重置 17:06 UTC+8），已回退到 dsh-opencode-go 路由。

### §7.2 追加（2026-12-18 17:12 本机时钟）

- t352 `bf879b571`：laiyipao `GET /api/v1/admin/retention` 落地（`internal/domain/retention.go`、`internal/service/retention.go` cohort SQL、`internal/httpapi/handlers_retention.go` + `routes.go`，`route_consumption_test.go` 把该路由从 KNOWN_UNSERVED 豁免，待前端 t360 接上后删）；带库测试 3 PASS，EXPLAIN 10.8ms 命中 `idx_client_events_day`。note `docs/work/laiyipao/notes/2026-12-19-004-retention-cohort-impl.md`。`event_cohorts` 仍占位。
- t359 `2772288c8`：P2-2 SLSA provenance 最小一步 —— `ai-platform-cd.yml` publish-image job 对 tag 轨（`refs/tags/ai-platform-v*`）用 `actions/attest-build-provenance@v4.2.2` 为镜像 digest 出 attestation；只到 L2 量级，非 L3（note `2026-12-19-009-slsa-provenance.md`）。actionlint / `gh attestation verify` 未跑。
- 在途（自动调度）：t356 oa4rust C3 第四批（`cms_assemble_control` + 建该 crate 字段清单快照；srv-oc 预算不足失败无改动 → oa4rust-oc3 接）、t357 augmentor `/metrics` Prometheus 出口（oa4rust-oc）、t358 laiyipao 体力数值对照表（aug-oc）、t360 laiyipao admin retention 页（oa4rust-dto-oc）、t361 laiyipao 第五轮只读审计（srv-oc2）。
- 免费配额 17:06 恢复：srv-oc2（workbuddy/hy4flash-free）已 running。
- e2e-live 轨在 t355 修复后转绿（workflow_dispatch 跑通，不再红）。

### §7.3 追加（2026-12-18 17:32 本机时钟）

- t356 `97775b3ba`：C3 第四批换 crate `cms_assemble_control`（`queryview_search` 4 处手写行映射 → `QueryviewSearchRow`；cms 快照 unbacked 238 不变，键集/顺序/NULL 不变）。
- t357 + t362 `174f53b48`：augmentor `GET /metrics`（Prometheus 文本，7 个无 label 指标族，`METRICS_ENABLED` 关闭时 404，`MAX_SERIES=64`）；导出数据集卡 `README.md` + `manifest.json`（`dataset_card.py` 的 `export_dataset_bundle` 新入口，旧 Exporter 三入口不变）。两者新增 4 个文件使语料普查守卫 41 条红，t364 在重钉。
- t360 `85a1462b6`：laiyipao admin `/admin/retention` 留存 cohort 页（默认 14 业务日、D1/D7 未就绪态、空态、可重试错误；删 `KNOWN_UNSERVED` 豁免）；httpapi 全包带库 465s 绿。
- 在途：t363 C3 第五批（`attendance_assemble_control` + 建该 crate 快照）、t364 augmentor 普查守卫重钉、t365 laiyipao 赛季框架设计 note、t366 augmentor 候选4 版本内容寻址、t367 oa4rust 后端只读缺陷审计 round3。
- 成员：srv-oc 已移除（执行预算耗尽）；6 名成员全部在跑（oa4rust-oc、oa4rust-oc3、oa4rust-dto-oc、srv-oc2、aug-oc、aug-oc2）。

### §7.4 追加（2026-12-18 18:50 本机时钟）— C10 拍板

- 用户问「P1-2 C10 mobile/SDK 运行时拆分需要我怎么拍板？」，captain 取证后给三选项（A 只读核实 / B 直接启动 / C 关闭），用户明确选 **B：直接批准启动拆分**（季度级投入立即开工）。
- 拍板边界（不可动）：**不升 mobile Vue**。依据 `oa4rust/pnpm-workspace.yaml:64-74`：Vue 3.5 把 slots 的 `_` 稳定标记改只读，uni-app `updateSlots` 阶段 `Object.assign` 覆盖抛 `TypeError: Cannot assign to read only property '_' of object`，致 H5 首屏白屏、登录后进不了工作台；2026-11-20 实测恢复 Vue 3.4.21 家族后端到端登录通过。
- 验收（`docs/work/cross/audits/2026-12-19-001-evolution-roadmap-round2.md:186`）：`cd oa4rust && pnpm typecheck` exit 0；`pnpm --filter @oa4rust/mobile build:h5` exit 0。
- 工程取证（captain 本轮实查，用于收缩旧「季度级」定性）：
  - `oa4rust/frontend/packages/sdk/src/core.ts:4-28` 已是框架无关入口（只 re-export api/safeRedirect/types/websocket，不 import vue/pinia/vue-router/vue-i18n）。
  - mobile 对 SDK 的真实依赖仅 3 处 import，全部来自 `@oa4rust/sdk/core`：`mobile/src/store/session.ts:10`（`import type { OAUser }`）、`mobile/src/services/http.ts:13`（`extractErrorMessage` + `type ApiResponse`）、`mobile/src/services/index.ts:14`（`type ApiResponse, OAUser`）。运行时代码只用到 `extractErrorMessage` 一个函数，其余是编译期擦除的类型。
  - `sdk/package.json:12-19` 的 `./core` 子路径映射到 `dist/core.js`，`.` 与 `./vue` 才牵框架；mobile `package.json:30` 钉 `vue 3.4.21` + `pinia ^2.3.1`，sdk/desktop 用 vue 3.5 / pinia 4.1——双版本矩阵是拆分的真实动机。
  - 结论：拆分的「运行时依赖面」比旧审计估计的小得多，但跨 workspace 包边界与构建链解耦仍属结构性工作；按用户选择直接启动，不做前置只读核实。

### §7.5 追加（2026-12-19 00:35 本机时钟）— 下一波方向拍板

- **口径修正（t406/t407 实证）**：oa4rust 候选 1「审批动作面」此前被判为「后端就绪、只缺前端闭环」。逐行读实现后推翻：surface 的 `retract/rollback/terminate/assignment` 是未鉴权只读重复端点（`crates/processplatform_assemble_surface/src/work.rs:1096/1156/1216/1400`，只 SELECT 即返回成功），真实实现在 `processplatform_service_processing`（`lib.rs:881 terminate / :925 retract / :968 goback_core`）。所以它是**后端实现项**，前端缺入口只是后果。
- **本轮已收**：`bd4abe799` 审批动作显式状态机判据（`work_actions.rs`，终态拒绝重复 retract/terminate，接入两 handler + 接线守卫）；`df94454cc` DTO 第 10 批（班次行族 ShiftRow，unused_columns 113→109）。
- **在途（本轮派单）**：
  - t411 oa4rust-oc：分享卡两哨兵（`domain.ErrInvalidShareCode` / `ErrShareSignKeyMissing`）登记 + HTTP 归类（400/503，绝不落 500）——干净重跑抓到的真实回归。
  - t413 oa4rust-dto-oc：surface 重复端点收口（优先委托真实实现；不可行则归属门 + 明确未实现错误，绝不假成功；删除选项只评估不执行）。
  - t414 oa4rust-oc3：`goback_core` 补归属门 + urge 三处（权限/幂等/事务）核对。
  - t415（共享池）：桌面端「终止」动作接线（apis 封装 + StartedWorkView 按钮 + 确认/loading/错误回显 + 注入反证）。
  - t404 aug-oc2：augmentor 任务状态机与数据血缘审计 + S 级修复；t409 aug-oc：augmentor 服务端下一项可证伪缺陷（含无上限清单）；t410 srv-oc2：laiyipao 服务端下一项（先证后改）。
- **下一批优先序**：① oa4rust 审批动作面全部真实化（terminate 前端 → rollback/转办 → automation 规则管理 UI，候选 2 的后端切片 t388 已有：规则表 + 恰好一次 + 超时提醒）；② laiyipao 留存/赛季已闭环，转「玩家每日循环」的可验证缺口；③ augmentor 继续「可证伪缺陷 → 修复」循环，导出上限族收口后回状态机/血缘。
- **未决**：surface 重复路由最终删留（待 t413 的成本评估）。旧 tree 的 remaining-decisions 三项经查证已可关闭：D5 波次轮换地形 = 已拍板不做（`2026-12-19-001:53`）；override 后台交互（含细粒度字段）= 正常 0，PRD 明确 Deferred（`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md:92/:100`）；上游无修复版依赖 = intlify 9.14.5 三条 GHSA 已 dismiss 为 tolerable_risk（`docs/work/cross/ops/2026-11-08-002-cross-subproject-optimization-backlog.md:477`）。

### §7.6 追加（2026-12-19 02:19 本机时钟）— 蜂群并行一轮收口

- **oa4rust**：`261e15927` 审批详情接转办（后端真实 `POST /task/{id}/transfer/{person}`，会话门 + FOR UPDATE + 归属门 + 状态守卫 + x_record）；退回无当前路由、rollback(v2)/assignment(v2) 为空壳 → 不造假交互，契约与 6 条待拍板项见 `docs/work/oa4rust/notes/2026-12-19-026-approval-actions-return-transfer.md`。桌面端 32 路由逐页排查（`9a374481a` note 027）：死按钮/死链/缺端点 0，S 级 0，M-1..M-4 已派 t423。
- **laiyipao**：`714feec90` 战斗页接 battle_start/battle_end/battle_abandon（白名单早已存在但 0 调用）；`7f910af5b` 留存 cohort 规模化取证（100 万行热缓存 152–170ms < 200ms → 不物化、不分页、event_cohorts 维持占位）；管理端逐页可用性排查已派 t424。
- **augmentor**：translate 同路径 RMW 并发丢数据修复在途（t419；原 workbuddy 路由 429 限额，已切 magpie 接续）。
- **拍板记录**：D5 波次轮换地形不做；override 后台交互 PRD 明确 Deferred；intlify 9.14.5 三条 GHSA 已按 tolerable_risk dismiss。

### §7.7 追加（2026-12-19 03:39 本机时钟）— 夜间可用性/并发修复批次

- **oa4rust（桌面端实修）**：`ca224d221` 待办计数缺 count 且满页显示 `20+`、消息中心已读 in-flight 去重、账号管理改服务端 keyset 分页（>100 账号不再静默丢人）；顺修 R569/R613 过期守卫。`fb80f29c8` 撤回补终态守卫（已完成 work 不再被撤回并取消任务）+ 转办审计 creator 改会话人。`4b25653ae` 审批动作面决策备忘：撤回/终止/转办/催办前端均已闭环，无新增；rollback(v2) 不恢复状态、assignment 无实现 → 不接，需产品拍板。
- **augmentor（并发写盘）**：`28deee434` translate 就地写改锁内重读合并；`d1a6133a3` 六个 dataset transform（convert/merge/sample/split/aggregate/rag）就地写改 `run_in_thread_locked` 持锁覆盖读改写，7 支新集成测试 RED→GREEN，全量 10961 passed / 2 skipped。
- **laiyipao**：`b8fa20772` miniapp 22 页 + 2 组件逐页审计 S=0；`2ab98ba79` 三端端点并集对账真空转 0，`73be8a75a` 清 4 条过期白名单（R18/19/20 前端已接入）；`6a1258a68` e2e Step10 改判「谎报被 clamped」、Step13 用已解锁技能并校验返回值，本机全 17 步 exit 0；`d1a6133a3` 新增 gated workflow `laiyipao-e2e-live.yml`（workflow_dispatch + 每日 cron，不进 PR 必跑）+ e2e.ps1 跨平台路径；`1250ce445` 命令面板断言跟随侧栏真源、bash 依赖测试显式跳过。
- **llm-lab**：`2e209b461` README 测试数 95→167、torch 口径对齐实测（2.14.1+cpu）。
- **在途**：t434 PRD 遗留 R5/R10/R11 复核收口（版本化 / 100 关基线 / 决策记录）。
- **下一步候选**：oa4rust 审批「退回/指派」语义拍板（后端 2–4 天 + 前端 1 天）；e2e-live CI 首次 workflow_dispatch 需推送后验证；交叉项目共享方案（docs/shared/solutions）消费面盘点。

### §7.8 执行回填（2026-12-19 12:08 本机时钟）— 本轮提交 / 前提判定 / 重审 / 阻断同步

> **依据**：仅 `git log`（2026-12-19 提交）与已提交 note；不推断、不把未验证项写成完成。§7.7 记录止于 `667965ce1`（roadmap §7.6 回填），本节回填其后的全部提交与判定；§7 主表（P0–P2）状态本轮无变化，故不改写历史判定段。
> **编号顺延**：任务书要求标题「§7.2」，但 §7.2–§7.7 已占用（§7.2 为 2026-12-18 17:12 追加），故用 §7.8，不覆盖任何历史段落。
> **状态列取值**：**已做** = 代码/note 已提交且本地门禁绿；**部分** = 本轮完成一段，余项待拍板或下轮；**待拍板** = 纯产品决策，未动代码。
> **note 路径前缀**：下表 `note …-0XX-slug.md` 均指 `docs/work/{oa4rust|laiyipao|cross}/notes/`。

#### ① 本轮已提交（commit + 一句话 + 状态）

| 条目 | 状态 | commit | 一句话 / 证据 |
|---|---|---|---|
| t434 PRD R5/R10/R11 复核收口 | 已做 | `55b9af5ef` | 版本化 / 100 关基线 / 决策记录；note `…-032-prd-remaining-r5-r10-r11-recon.md`（§7.7 记为在途，此处收口） |
| 共享方案落地盘点（63 份） | 已做 | `d7ddf42d2` | 已落地 51、13 处失效引用 |
| 共享方案失效引用修复 | 已做 | `3d9d0c279` | 修 13 处失效引用；6 份覆盖率文档合并 history-to-current、3 份标 superseded |
| 写方法路由分类审计（1592 条） | 已做 | `0c0c9b75e` | 356 条只读假成功、30 条 S 级候选；note `…-030-write-method-routes-audit.md` |
| laiyipao 服务端写端点审计 | 已做 | `74acdb962` | 零缺口；同提交含审批退回/指派拍板选项（note `…-031-approval-return-assign-options.md`） |
| 7 个只读假成功端点收口 | 已做 | `4fce26256` | 委托真实实现 / 501，配带库 401-403-效果测试 |
| t441 转办扩成指派 | 部分 | `856308dec` | 发起人/上游可指派、人员目录选人、结构化审计；真「退回」语义仍待拍 |
| dependabot 裁定 / 美术盘点 / v2 核对 | 已做 | `746d2d061` | 两告警 tolerable_risk；miniapp 程序化 canvas 盘点；v2 分页族写方法核对 |
| t446 v2/list/create 会话门（10 条） | 部分 | `c34e15b68`、`afcc48d1d` | 10 条补 `u4_require_session`（401）；归属收窄 / 路由形状待拍；note `…-032-v2-list-create-family-precheck.md`、`…-033-v2-list-create-session-gate.md` |
| t443 战斗表现层第一批 | 已做 | `5240c163a` | 伤害数字对象池 / 顿帧 / 反应闪屏 / 死亡淡出 |
| t445 augmentor 就地迁移 / 流式 | 已做 | `0a1efc913` | system/migrate 持锁、system/stream 拒绝 |
| t448 UI 视觉 polish 第一期 | 已做 | `7211c7783` | 首页/关卡选择/结算三页，动效尊重 reducedMotion |
| t447 战斗表现第二批 | 已做 | `84a0f5f55` | 页面级集成测试、反应三档、受击爆点、连击可视化 |
| t454 桌面端状态组件统一 | 已做 | `240c9bb17` | WorkbenchToday/MessageCenter 迁 AsyncState/EmptyState；note `…-035-desktop-state-components-unified.md`；注入反证绿 |
| t449 openapi 写 operation 断言 | 已做 | `ad5ae2c80` | 四族写 operation 级（匿名 401 / 授权 schema / 403）+ 离线自测 |
| t450 workcompleted delete 修复 | 已做 | `8e09eeeca` | 别名重复 DELETE 致「已删却报错」；账本投影计数重钉 |
| t455 admin 硬编码色收敛 | 已做 | `7923c5957` | 13 处未锁定色收敛到语义令牌 + 守卫；note `laiyipao/…-039-hardcoded-colors-tokens.md` |
| t456 UI polish 第二期 | 已做 | `1ce79db8e` | 个人中心/背包/商店/排行榜四页，契约测试 8→17 |
| t460 e2e-live 聚合 gate | 部分 | `c48965fbc` | 补 `if:always()` gate + 分类契约；本地 gate/yaml/注入自证绿，**GitHub 首次 dispatch 实跑未验证**（note `cross/…-038-laiyipao-e2e-live-gate.md`） |

#### ② 前提过时 / 无可执行缺口判定（附理由）

| 条目 | 状态 | commit | 判定与理由 |
|---|---|---|---|
| t451 桌面端视觉一致性前置核查 | 已做（判定） | `529ca6fa6` | **前提过时**：桌面端用 naive-ui + 自研 o2-design.css，无 antd/arco/ConfigProvider；token 已集中、三页无十六进制魔法值 ⇒ 无可验证改动（note `…-034-desktop-visual-consistency-precheck.md`） |
| t451 → t454 | 已做 | `240c9bb17` | t451 §2 指出的真实缺口（两页手写状态块）由 t454 落地，非绕过 |
| t452 admin 视觉一致性核查 | 已做（判定） | `4c3752ea5` | **无可执行缺口**：token 唯一真源、Element Plus 映射、三页收口、微交互均已落地；任务前提「管理端仍无 token」过时（note `laiyipao/…-038-admin-visual-consistency-audit.md`） |
| t452 → t455 | 已做 | `7923c5957` | t452 §5 指出的范围外真实缺口（BattlesView/WikiView 硬编码色）由 t455 落地 |

#### ③ 陈旧 review 重审（无真缺陷）

| 条目 | 状态 | commit | 结果 |
|---|---|---|---|
| t457 parity 簇三笔（t274/t283/t295） | 已做 | `fd15610ee` | 无真缺陷：t274 唯一 low finding 已修；generated_tests 差异经生成器幂等证明合法；容器 + 一次性 PG 2877 passed（note `…-035-parity-stale-reviews-recheck.md`） |
| t458 CI 工作流门禁五笔（t233/t282/t294/t297/t309） | 已做 | `981c47235` | 五笔主题在当前字节仍成立；发现新增 workflow 缺 gate 导致 gate 红（非旧 finding 回归）→ 由 t460 修复（note `cross/…-037-ci-workflow-gate-rereview.md`） |
| t459 字段快照 + SBOM 两笔（t336/t281/t284） | 已做 | `8263a7d90` | 无真缺陷：判据仍成立，**制品身份已重绑**（snapshot `a94ef689…`；SBOM 旧 `4D43A5D2…` → 现 `fcb6c35e…`）（note `…-036-field-inventory-snapshot-recheck.md`） |
| t460 CI gate 阻断修复 | 部分 | `c48965fbc` | 见 ①：本地门禁绿，GitHub 实跑未验证 |

#### ④ 仍未解决的阻断（待拍板，显式列出）

| 阻断 | 状态 | 证据 | 待拍内容 |
|---|---|---|---|
| v2/list/create 路由形状 | 待拍板 | `oa4rust/notes/…-032-v2-list-create-family-precheck.md`、`…-033-v2-list-create-session-gate.md` | 10 个 handler 已加会话门（匿名 401），但「归属收窄（只看自己）/ 改 501 / 保持 POST 分页兼容」三选一未定；属行为变更，硬改会打断 SDK 直连兼容面 |
| 审批退回 / 指派语义 | 待拍板 | `oa4rust/notes/…-031-approval-return-assign-options.md`、`…-028-approval-actions-decision-memo.md` | `goback` 是整单打回、`rollback` 只写记录不回滚、`assignment` 仅只读 stub；选项 A（补前端入口）/ B（真退回状态机，M/L）/ C（转办扩指派）互斥，需产品拍板 |

### §7.9 追加（2026-12-20 07:05 本机时钟）— 蜂群收口批次（均已独立复核并推送）

- **augmentor**：
  - `73f0a49b2`（t631）导出/预览流式化：17.85MB 数据集写边额外峰值 47.71MB→33KB，JSON 数组读边 71.40MB→1.26MB；产物逐字节一致。captain 重跑全量：11019 passed / 2 skipped / 3 failed，覆盖率 99.33%（达标）；3 条失败在 HEAD 干净 worktree 同样红，属既有基线。
  - `cb299f69c`（t635）CLI/API 一致性审计：`search` 不传 `--field` 时 CLI 只搜 instruction/output，而 API/SDK 默认含 input → CLI 默认改 `None` 共用 SDK 权威。captain 注入反证精确红、还原 SHA 一致。
  - `864b46ae5`（t638）`preview` 默认格式：CLI 改读 `config.export.default_format`，与 API 同一权威序（参数 > 配置 > 内置）。captain 注入反证 2 failed、还原 SHA 一致。
  - t637（上传大小上限/临时文件）判定无缺陷、零改动：路由外全局请求体上限默认 2 MiB 可配，生产路径无临时文件。
- **oa4rust**：
  - `0c3551242`（t639）`idx_x_task_person` 不删：`COUNT(*) WHERE person` 删后 1.665→2.841ms（+70.6%），部分索引 121 不服务无 `deleted_at` 谓词的查询（`processplatform_core_express/src/lib.rs:222/:249`）。
  - `ddb1fee9b` t612 死锁面审计证据 note（ABBA `work_delete`↔`task_complete` 已修）。
- **在途（本轮派单）**：t640 augmentor 3 条既有红测试清理、t641 5 条冗余索引建议逐条实测、t642 laiyipao R10 100 关基线重跑、t643 SLSA provenance 扩展（§7.1 记 t359 已落地最小一步）。
