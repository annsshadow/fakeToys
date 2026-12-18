# fakeToys 演进路线图 · 第二轮（2026-12-19）

- 来源：用户「全面看看整个仓库下一步都做什么进化最好，综合线上线下各种信息」（m00001）的第二轮盘点。
- 上一轮：`docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md`（P0-1..P0-4、P1-1..P1-5、P2-1..P2-4 已全部落地，见 §1.4）。
- 方法：可复现命令盘点 → 门禁三分类 → 遗留/待拍板项 → 线上对标（本轮尝试逐页取证，但本环境 web_fetch/research 均被 SSRF 拦截，来源一律标注为未核实）→ P0/P1/P2。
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

> **本轮限制**：本环境的 `web_fetch` 对所有域名被 SSRF 拦截（DNS 解析到 198.18.x.x 私有地址），`research` 也只能拿到搜索摘要（`fetch direct failed … SSRF blocked`），浏览器后端 `bcdp` 为 `backend=none`。因此下表**没有一条是逐页取证**：URL 与要点均来自搜索摘要，可信度标为「未核实」，不得当作已核实事实。每条只作为方向参照。

### 2.1 Rust+axum 大型后台：DTO/契约测试/覆盖率

| 来源 URL | 页面要点（摘要，未核实） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| https://jagreehal.github.io/openapi-axum/guides/ci/ | CI 三类契约检查：快照测试钉住 openapi.json、编译、契约 | oa4rust 已有 openapi-paths（生成物 diff），但没有「按 operation 校验请求/响应体」的层 | 未核实（摘要） | 中 |
| https://docs.rs/apitest/latest/apitest/contract/index.html | 测试套件绑定已入库 OpenAPI，按 operationId 校验请求体与响应（状态码必须已文档化、body 必须匹配 schema） | parity 有 200 条行为契约 + 字段清单，但未与 OpenAPI 文档对撞 | 未核实（摘要） | 中 |
| https://codeloopback.dev/articles/axum-service-testing | 契约是接口承诺：路径/方法/状态码/字段名/类型/错误形状，需要契约测试独立于服务自身单测 | 已有 parity、fi002、row_type 三道，但缺「错误形状」统一契约 | 未核实（摘要） | 中 |

### 2.2 Go 服务端可观测性与 SLO

| 来源 URL | 页面要点（摘要，未核实） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| https://sre.google/workbook/implementing-slos/ | SLI = 好事件/总事件，预算烧毁率告警 | `scripts/check-slo.mjs` 有基线守卫但无 CI 入口（§1.2） | 未核实（摘要） | 高（接 dispatch） |
| https://prometheus.io/docs/practices/instrumentation/ | 指标是代码的一部分，按 RED/USE 建模，标签基数有界 | laiyipai 有 metrics，但无「指标覆盖/基数」门禁 | 未核实（摘要） | 中 |
| https://gohacks.dev/library/go-api-slo | Go API 的 SLO/预算词汇与计算口径 | 仓库有 SLO SOP 文档，但没有产出指标的固定入口 | 未核实（摘要） | 中 |

### 2.3 Python 数据流水线缓存与幂等

| 来源 URL | 页面要点（摘要，未核实） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| https://arxiv.org/html/2402.10379v2 | DataDreamer：多级缓存 + 可复现工作流 | augmentor 的 DiskCache 边界已拍板关闭，不再动 | 未核实（摘要） | 低（已关闭） |
| https://github.com/moeakwak/varve | 内容寻址缓存键（代码+参数+输入哈希），命中/失效可解释 | augmentor 缓存键是否同口径未审计 | 未核实（摘要） | 中 |
| https://wt.readthedocs.io/en/latest/caching/ | step cache 以代码与输入内容为键，结果按摘要存储 | 同上 | 未核实（摘要） | 中 |

### 2.4 供应链与 SBOM 演进（SLSA / OpenSSF Scorecard）

| 来源 URL | 页面要点（摘要，未核实） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| https://slsa.dev/spec/v1.1/levels | SLSA 分级：构建来源、不可伪造、可复现 | 仓库有 SBOM 同步与锁定依赖，但没有 SLSA provenance/attestation 产出 | 未核实（摘要） | 中 |
| https://github.com/ossf/scorecard/blob/main/docs/checks.md | 20 项自动检查（分支保护、二进制产物、依赖更新、token 权限…） | 未跑 Scorecard，也无可执行判据 | 未核实（摘要） | 中 |
| https://blog.thestateofme.com/2024/07/22/supply-chain-security-trifecta-sbom-slsa-scorecard/ | SBOM+SLSA+Scorecard 是三件互补的事，不是同一件 | 目前只做了 SBOM | 未核实（摘要） | 中 |

### 2.5 前端可用性与可访问性门禁

| 来源 URL | 页面要点（摘要，未核实） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| https://playwright.dev/docs/accessibility-testing | Playwright + @axe-core/playwright 可跑 axe 扫描；自动测试只覆盖部分 WCAG | 前端无 axe 门禁；e2e-live 只做功能 | 未核实（摘要） | 高 |
| https://accessscan.app/guides/accessibility-testing-in-ci | 扫稳定 DOM、交互后再扫；中途扫描是误报主因 | 同上 | 未核实（摘要） | 中 |
| https://mgifford.github.io/ACCESSIBILITY.md/examples/CI_CD_ACCESSIBILITY_BEST_PRACTICES.html | CI 只能防回归，不能证明 WCAG 合规 | 仓库对 mobile 无障碍已有「负结果」记录，desktop 未建立基线 | 未核实（摘要） | 中 |

---

## §3 路线图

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

#### P1-1 C3 字段吞噬 · Top-N 第一批（需拍板）
1. **现状**：550 处 `Json<Value>` / 52 文件；触发条件已达到（`2026-12-15-001-later-feasibility.md:17`）。
2. **目标**：按 Top-N 分批把高频端点的 `Json<Value>` 收敛为 typed DTO，并有字段清单收益。
3. **验收**：`cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` → 期望 exit 0 且 unused_columns 下降；受影响 crate `cargo test --lib` exit 0。
4. **工作量**：大（分批）。
5. **依赖**：captain 拍板每批 N。
6. **风险/不做**：一次性全量高风险（文档已写），不做则字段吞噬持续。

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

### P2（有余力再看）

#### P2-1 OpenSSF Scorecard 定时轨
1. **现状**：未跑 Scorecard。
2. **目标**：定时跑 scorecard action，产出 SARIF/报告（不阻塞 PR）。
3. **验收**：`python scripts/ci-workflow-gate.py` exit 0 且新 workflow 在契约中分类正确。
4. **工作量**：小。
5. **依赖**：无。
6. **风险/不做**：供应链姿态没有外部标准对照。

#### P2-2 SLSA provenance（镜像/发布物）
1. **现状**：`ai-platform-cd.yml` 构建镜像但无 provenance attestation。
2. **目标**：buildx 输出 provenance，发布物可验证来源。
3. **验收**：`docker buildx imagetools inspect <image>` 显示 attestation（CI 上跑）。
4. **工作量**：中。
5. **依赖**：P2-1 无关。
6. **风险/不做**：发布物来源不可证。

#### P2-3 嵌套泛型内层类型
1. **现状**：`row_type_audit.py` 只取外层类型（如 `Option<Vec<String>>` 的 Vec），生产 6 处。
2. **目标**：解析到内层，外层 Option 仍不 panic，但内层类型可做 [T] 比对。
3. **验收**：`cd oa4rust/backend && python scripts/row_type_audit.py --self-test` exit 0（新增夹具）。
4. **工作量**：小。
5. **依赖**：无。
6. **风险/不做**：内层类型错配（如 `Option<Vec<String>>` 读 BYTEA）不可见。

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

## §6 限制

- 线上对标**未逐页取证**：本环境 `web_fetch` 被 SSRF 拦截（所有域名解析到 198.18.x.x），`research` 只返回搜索摘要，浏览器后端为 `backend=none`。§2 的 URL/要点均来自摘要，可信度一律标「未核实」，不能当已核实事实。
- 盘点数字是 2026-12-19 工作树的快照；并发成员仍在提交，行号/计数可能随后漂移。
- 「待拍板」项来自台账文档，不代表 captain 的最新口径；实际是否解冻以 captain 为准。
- 覆盖率、SLO、多实例相关命令需要真实 PG/压测输入，本轮只做结构与文档层验证。
