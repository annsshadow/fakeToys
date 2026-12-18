# fakeToys 演进路线图（2026-12-18）

- 诉求来源：用户 m00001「全面看看整个仓库下一步都做什么进化最好，综合线上线下各种信息」。
- 方法：仓库只读盘点（每条结论带 `文件:行号` 或可复现命令）→ 线上同类实践对标 → P0/P1/P2 排序。
- 边界：本文件只做规划，不改任何代码；已拍板关闭的事项只在 §4 复述，不重新打开。
- 前置普查：`docs/work/cross/audits/2026-12-18-001-gate-matrix-orphans.md`（门禁矩阵/孤儿门禁），本文件在其结论上往前推，不重复矩阵本身。

---

## §1 仓库只读盘点

### 1.1 顶层

| 事实 | 证据 |
|---|---|
| monorepo：oa4rust / laiyipao / augmentor / auto-checkin / llm-lab 五个子项目 + docs 站 | `README.md:43-51`、`README.md:307-321` |
| 文档站 Hugo + OINK，四个项目栏目由 `module.mounts` 挂载 | `docs/README.md:7-14`、`docs/STRUCTURE.md` |
| 过程产物不入站：`docs/shared/` 与 `docs/work/` 不发布 | `README.md:343` |
| 工作记录按项目分区：`docs/work/{oa4rust,laiyipao,augmentor,cross}/{archive,audits,notes,ops,plans,research}` | `Get-ChildItem docs/work -Directory` |
| 仓库规则：中文回复、密钥/环境信息不得入库、子项目独立构建 | `AGENTS.md`（Secrets & Environment Data 节） |

### 1.2 子项目现状（`git ls-files <dir>` 实测）

| 子项目 | 技术栈 | 受跟踪文件 | 代码 | 测试 | 覆盖率口径 | CI |
|---|---|---|---|---|---|---|
| oa4rust | Rust/Axum + Vue3 + uni-app | 2405 | 765 `.rs`、597 `.ts`、73 `.vue`、240 `.sql` | 契约/集成/生成测试合计约 650 个测试类文件 | shared crate 行覆盖 95.01%（`README.md:61,67`） | `oa4rust-ci.yml`、`oa4rust-web.yml`、`oa4rust-supply-chain.yml` |
| laiyipao | Go/Fiber + Vue admin + uni-app | 1290 | 650 `.go`（其中 534 个 `_test.go`）、468 `.ts`、41 `.vue` | 534 个 Go 测试文件 | 语句覆盖 85.1%（9974/11721），阈值 85（`laiyipao/server/scripts/coverage-gate.mjs:31`） | `laiyipao-ci.yml` |
| augmentor | Python/FastAPI + React | 748 | 634 `.py`、73 `.ts` | 488 个 `test_*.py`，10737 用例 | 行覆盖 99.51%，门槛 99%（`README.md:68,70`） | `ai-platform-ci.yml`、`ai-platform-cd.yml` |
| auto-checkin | Node + Playwright | 63 | 48 `.ts` | 26 个测试相关文件 | 9 个模块各钉一条行覆盖地板（`README.md:266`） | `auto-checkin-ci.yml` |
| llm-lab | Python/NumPy/PyTorch | 51 | 45 `.py` | 21 个 `test_*.py`，95 用例 | 无覆盖率门禁，有 skip 基线 gate | `llm-lab-ci.yml` |

### 1.3 工程资产

- CI 流水线 **11 条**：`ai-platform-cd`、`ai-platform-ci`、`auto-checkin-ci`、`docs`、`laiyipao-ci`、`llm-lab-ci`、`oa4rust-ci`、`oa4rust-supply-chain`、`oa4rust-web`、`supplychain-security`、`warnings-gate`（`Get-ChildItem .github/workflows`）。
  - 漂移（**已修**）：`README.md:320` 原写「10 条 CI 流水线」，现为 11，并由 `scripts/check-docs-integrity.mjs::checkRepoScaleMetrics` 钉住（`/(\d+)\s+条 CI 流水线/`）。
- oa4rust 的 CI 扇出最细：`oa4rust-ci.yml` 有 quality / unit-tests / integration-tests / security-regression / seeded-route-scan / startup-smoke / openapi-guard / fi002-column-scan / column-nullability-scan / limit-scan / shared-coverage / gate 共 12 个 job。
- 根 `scripts/` 18 个文件（门禁、生成器、排障工具混放），oa4rust 后端另有 30+ 个门禁脚本（`Get-ChildItem oa4rust/backend/scripts`）。
- 契约数据：`scripts/workflow-gate-contract.yml`、`scripts/security-supplychain-contract.yml` 由 `scripts/ci-workflow-gate.py` 消费（见前置普查 §5）。

### 1.4 近 30 天工作记录（`docs/work/**/{notes,audits,plans}` 按 mtime）

- 已完成/进行中：oa4rust 行类型审计线（t194→t271：DEFAULT、续行、raw string、注入自检、上下文推断、RETURNING、限定类型、DTO 跨函数）；oa4rust DTO 收敛 backlog；laiyipao 性能审计三轮与 admin 三态矩阵；augmentor 缓存/质量门禁审计；门禁矩阵普查（2026-12-18-001）。
- 反复出现但未根治（**2026-12-18 状态更新**）：
  1. 「门禁有脚本、CI 不跑」的孤儿/半孤儿 —— 普查 11 项中 4 项已接线（script-paths、`ci-workflow-gate.py --self-test`、`scripts/tests/`、oa4rust 生成物四项），剩余 8 项已进 `ci-workflow-gate.py` 的 `UNWIRED_CHECKS` 登记表（每条带理由 + 等价 CI 命令），登记表腐尸/空理由均红。**仍孤儿但已有登记**：`multi-instance-check.mjs`、`check-slo.mjs`、`oa4rust test:e2e`（对应 P1-3/P1-4）。
  2. 文档里的指标数字与仓库现状脱节 —— 已修两处：CI 流水线数（10→11）、laiyipao 覆盖率（85.8% 历史锚点 → 85.1% 现量）；两处都由 `checkRepoScaleMetrics` / 新基线文档钉住。**仍有一处未钉**：oa4rust 行覆盖 95.01% 与 augmentor 99.51% 仍靠人工引用，没有自动判据。
  3. 覆盖率门禁的「口径与覆盖面」不统一：Rust 的 shared-coverage 只在 `workflow_dispatch` 跑（`oa4rust-ci.yml:582` `if: github.event_name == 'workflow_dispatch'`，文件头 `:12` 有说明）；laiyipao 的余量只剩 11 条语句（见 P1-2）。
  4. 并发工作区里门禁被其他成员未提交改动误红（本会话多次出现，属流程问题而非代码问题）。

### 1.5 已拍板关闭（不重新打开）

DiskCache._metadata 维持现状；A280 剩余 7 处 raise_internal_error 保留 500；augmentor 纯展示表 index rowKey 不改；admin Wiki 主配置吞错待议；D5 波次轮换地形待拍板。

---

## §2 线上对标

> 线上信息只作参照，不直接当需求。
>
> **取证口径（2026-12-18 第二轮）**：逐页打开链接、摘录页面要点，不只看搜索摘要。
> 「可信度」三档：官方规范 / 官方文档（含官方项目网站）/ 工程博客；打不开的页面
> 标 **二手摘要** 或 **无直接证据**，并在 §6 记清。本环境出网受限（部分域名解析到
> 内网地址、TLS 握手被重置），因此同一主题下的条目可能是混合档位。
> 「适用性」三档：直接可做 / 需改造才可做 / 不适用（判不出来时写「证据不足」）。

### 2.1 Rust 后端工程化与契约测试

| 来源 | 别人做到什么（页面要点，中文转述） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| [openapi-axum · CI: contract checks](https://jagreehal.github.io/openapi-axum/guides/ci/) | CI 三层：① 快照测试把 `openapi.json` 钉在仓库，`UPDATE_OPENAPI=1 cargo test` 重生成，PR 里以 diff 呈现 API 变化；② conformance 测试用 `verify_responses(VerifyMode::Panic)` + `Conformance::new(&router, &openapi).fixture(...).run()` 真跑 app 对文档校验收到的响应；③ `oasdiff` 与 main 的文档比对，破坏性变更即失败。workflow 即 `cargo test --all-features` + `oasdiff-action/breaking`（`fail-on: ERR`）。 | 已有 `openapi-guard` / `check_openapi_up_to_date.py`（只比生成物）；**没有**「请求/响应体对文档」的 conformance 层，也没有与 base 分支的 breaking-change diff。 | 官方项目文档（高质量工程指南） | 需改造才可做：oasdiff 一步可直接加；conformance 需先有可运行 app 的测试夹具。 |
| [Axum with utoipa（工程博客）](https://uncomfyhalomacro.pl/blog/202601195548) | 用 `#[utoipa::path]` 注解生成 OpenAPI；作者实测的坑：`u64` id 超过 JS 安全整数（9007199254740991）后 Swagger UI 显示 `null`，结论是大整数**以字符串返回**。 | 仓库已规定 int64（seed / battle id）以字符串下发（服务端注释同一理由），但需要一份跨端字段清单保证没有漏网。 | 工程博客 | 直接可做：审计所有 int64 JSON 字段。 |
| [Insta 官方文档](https://insta.rs/docs/) | Rust 快照测试工具：快照文件入库、redactions / filters、配套 cargo-insta。 | 生成物已有逐字节比对门禁（generated-tests / generated-artifacts / openapi-paths），口径同源。 | 官方文档 | 直接可做（已具备同类能力）。 |
| utoipa 官方文档（docs.rs） | 编译期 derive 生成 OpenAPI 3.1，与 axum 集成。 | — | 二手摘要（本轮页面不可达） | 证据不足 |

### 2.2 游戏化/签到类产品的服务端架构

| 来源 | 别人做到什么（页面要点，中文转述） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| [Unity Economy 官方文档](https://docs.unity.com/en-us/economy) | Economy 服务提供 currency / inventory item / purchase / configuration / publication 五件事；官方对新项目建议改用 Cloud Code + Cloud Save + Remote Config 搭**服务端权威**的经济系统；页面声明 Economy 自 2026-09-08 起不再接受新项目。 | laiyipao 已是服务端权威（结算在服务端重算），这页只支持「服务端权威 + 配置发布分离」这一层，不提供奖励幂等的设计细节。 | 官方产品文档 | 需改造才可做（权威层已成立；幂等层证据不足） |
| [Nimblique: Roblox daily rewards](https://nimblique.studio/notes/roblox-daily-rewards-without-duplicate-grants/)、[AccelByte idempotency](https://docs.accelbyte.io/gaming-services/modules/foundations/extend/event-handler/extend-event-handler-idempotency/)、[Bugnet: idempotent reward granting](https://bugnet.io/blog/how-to-build-an-idempotent-reward-granting-system)、[pillar/gostack ops.go](https://github.com/pillar/gostack/blob/v0.2.0/kits/game/ops/ops.go) | 上一轮从摘要得到的说法是：领奖用「事务 + 唯一键」而非按钮、可重投递下副作用幂等、每次发放带唯一 logical key、奖励统一走 ledger。 | 本轮**未能打开任何一页**（域名不可达），不能作为证据使用。 | 二手摘要 | 证据不足：本轮未取到直接证据 |

### 2.3 Python 数据增强工具的工程实践

| 来源 | 别人做到什么（页面要点，中文转述） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| [Python 官方文档 · functools](https://docs.python.org/3/library/functools.html#functools.lru_cache) | `lru_cache(maxsize=128)` 默认只留最近 128 次调用；`maxsize=None` 时关闭 LRU、缓存**无界增长**；`cache_info()` 返回 hits / misses 供调参。 | augmentor 的 DiskCache 边界已拍板关闭（§4）。可对照的不是「改缓存结构」，而是「无界缓存必须是有意的 + 要有命中/未命中指标出口」（对应 P2-4 指标可观测化）。 | 官方文档 | 直接可做（指标出口）／需改造（缓存上限已关闭） |
| [DataDreamer（arXiv:2402.10379）](https://arxiv.org/abs/2402.10379) | 开源 Python 库，用于合成数据生成与可复现的 LLM 工作流；作者主张用工具内置的约定帮研究者做到开放科学与可复现的最佳实践，论文发表于 ACL 2024。 | augmentor 有自己的流水线与优化循环；可对照的是「可复现」的显式设计，而不是照搬实现。 | 官方论文摘要页 | 需改造才可做 |
| [dagcache](https://github.com/sariyarizwan/dagcache)、[varve](https://github.com/moeakwak/varve)、[Augmentoolkit abstractions primer](https://github.com/e-p-armstrong/augmentoolkit/blob/master/docs/abstractions_primer.md)、[Arun Baby: Data Augmentation Pipelines](https://www.arunbaby.com/ml-system-design/0018-data-augmentation-pipeline/) | 上一轮摘要是：内容寻址缓存键、`PipelineStep` 无状态积木、声明式策略与吞吐度量。 | 本轮原页全部不可达（GitHub 域名解析到内网地址），未逐页取证。 | 二手摘要 | 证据不足：本轮未取到直接证据 |

### 2.4 供应链安全与门禁体系

| 来源 | 别人做到什么（页面要点，中文转述） | 本仓库差距 | 可信度 | 适用性 |
|---|---|---|---|---|
| [SLSA v1.0 · Security levels](https://slsa.dev/spec/v1.0/levels) | Build L0 无要求；**L1** 要求存在 provenance（描述构建平台、过程与顶层输入），并有一致的构建流程；**L2** 要求 hosted build platform 生成并**签名** provenance，平台跑在专用基础设施上，下游验证签名；**L3** 要求硬化平台：各次运行互相隔离，且签名用的密钥材料对用户自定义构建步骤**不可见**。 | 仓库目前没有产出并签名 provenance 的步骤；GitHub Actions 属 hosted 平台，L2 形态可达，L3 依赖隔离的签名密钥（OIDC / 可复用 workflow）。 | 官方规范 | 需改造才可做 |
| [OpenSSF Scorecard](https://scorecard.dev/) | 用一组自动检查评估开源项目安全姿态；页面列 **18 项检查**分三类（整体实践 / 源码风险 / 构建风险），每项 0–10 分再加权汇总。点名的高风险项包括：Vulnerabilities（基于 OSV）、Dependency Update Tool、SAST、CI Tests、Binary Artifacts、Branch Protection、**Dangerous Workflow（Critical）**、Code Review、Pinned Dependencies、Token Permissions、Signed Releases。 | 仓库已有 dependabot 与 CodeQL；Branch Protection / Signed Releases / Token Permissions / Pinned Dependencies 的现状未评估。 | 官方项目网站 | 直接可做：先跑一次拿基线，再按高风险项收敛。 |
| [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/) | 本轮页面不可达，未取到条款编号。 | — | 无直接证据 | 证据不足 |
| [CycloneDX 规范](https://cyclonedx.org/specification/overview/) | 本轮页面不可达，未取到条款编号。 | — | 无直接证据 | 证据不足 |
| [OWASP DevSecOps Guideline: Security Gates](https://owasp.github.io/DevSecOpsGuideline/2-Process/2-3-Build/2-3-5-Security-Gates/)、[NIST SP 800-204D](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-204D.pdf) | 上一轮摘要是：gate 是流水线检查点、必须能阻断；SSC 要覆盖发现与追踪缺陷。 | 本轮未逐页取证；「gate 必须能阻断」这条与 §3 P0-1/P0-3 的孤儿门禁问题相互印证，但证据档位仍是摘要。 | 二手摘要 | 证据不足：本轮未取到直接证据 |

---

## §3 路线图

> 每条都写全六要素。P0 项额外保证「可直接派成 implementation 任务」。

### P0（下一批就做）

#### P0-1 把已转绿的 `admin-config-drift` 接进 warnings-gate

1. **现状**：`scripts/check-warnings.mjs:201` 定义了该检查；`.github/workflows/warnings-gate.yml:119` 的 `--only` 白名单不含它。实测 `node scripts/check-warnings.mjs --only admin-config-drift` → PASS（此前普查 §7#1 记录为红且未接线，现已转绿）。
2. **目标**：CI 每次跑 warnings-gate 都执行该检查；admin 枚举再次漂移时 CI 红。
3. **验收**：`node scripts/check-warnings.mjs --only admin-config-drift` exit 0；并在 `warnings-gate.yml:119` 的 `--only` 列表里可见该 id（`python scripts/ci-workflow-gate.py` 结构门禁仍 0）。
4. **工作量**：小（1 行 YAML）。
5. **依赖**：无。
6. **风险/不做**：admin 枚举与后端白名单继续无声漂移；接上后若将来漂移，warnings-gate 会红（这正是目的）。

#### P0-2 r7 交叉验证的注入自检接进 CI

1. **现状**：`scripts/check-warnings.mjs:306` 的 `r7-readonly-cross-check` 只跑 `python scripts/cross_check_r7_readonly.py`；脚本已有 `--self-test`（t235 加入，注入 UPDATE 必须点名）。`.github/workflows/warnings-gate.yml:132` 是唯一调用点。
2. **目标**：CI 同时跑 `--self-test`，证明该门禁有牙。
3. **验收**：`cd oa4rust/backend && python scripts/cross_check_r7_readonly.py --self-test` exit 0（4 项 PASS）；CI 步骤里出现该参数。
4. **工作量**：小。
5. **依赖**：无。
6. **风险/不做**：门禁可能因脚本退化而静默变绿，没人发现。

#### P0-3 门禁孤儿自动化：把普查矩阵变成可执行断言

1. **现状**：`docs/work/cross/audits/2026-12-18-001-gate-matrix-orphans.md` 是人工普查；`scripts/ci-workflow-gate.py` 已能解析全部 workflow 并带 `--self-test`，但**不检查「CHECKS 的 id 是否被某个 workflow 覆盖」**。
2. **目标**：`ci-workflow-gate.py` 新增孤儿判据（CHECKS 的每个 id 必须出现在某 workflow 的 `--only`/独立步骤，或显式登记为「不接线」并带理由），注入一个未接线的 id 必须红。
3. **验收**：`python scripts/ci-workflow-gate.py --self-test` exit 0；手工删掉 `admin-config-drift` 的接线再跑必须 exit 1 并点名。
4. **工作量**：中（要读 `check-warnings.mjs` 的 CHECKS 与 workflow YAML，并补注入自测）。
5. **依赖**：P0-1/P0-2 先接线，否则新判据当场红。
6. **风险/不做**：普查成果会随时间腐烂，孤儿门禁再次靠人肉发现。

#### P0-4 README 指标与仓库现状对齐并加防漂移断言

1. **现状**：`README.md:47`「97 crate · 652 `.rs`」、`:126`「96 个 workspace member」、`:175`「97 个 crate」、`:320`「10 条 CI 流水线」；实测 workspace members 74（`oa4rust/backend/Cargo.toml`）、`git ls-files oa4rust | grep -c '\.rs$'` = 765、`.github/workflows` 11 个。
2. **目标**：README 的数字与可复现命令一致；`check-docs-integrity.mjs` 能断言这些数字。
3. **验收**：`node scripts/check-docs-integrity.mjs` exit 0；故意把 README 的 member 数改错后该命令 exit 1。
4. **工作量**：中（要对齐口径并扩展文档完整性检查与其测试）。
5. **依赖**：无。
6. **风险/不做**：对外文档持续失真（本项目自称「实测值，非宣称值」，`README.md:61`）。

### P1（本季度）

#### P1-1 Rust 覆盖率门禁改为常态可跑

1. **现状**：`oa4rust-ci.yml` 的 `shared-coverage` job `if: github.event_name == 'workflow_dispatch'`，即只在手动触发时跑。
2. **目标**：至少 push 到 main 或 nightly 跑一次，并把结果作为指标（覆盖率不许回退）。
3. **验收**：`python scripts/ci-workflow-gate.py` 结构契约通过；workflow 里 `if` 条件可见；一次真实运行产出覆盖率数字。
4. **工作量**：小改 YAML、中验证（job 40 分钟上限）。
5. **依赖**：P0 的门禁结构先稳。
6. **风险/不做**：覆盖率长期无人看，回退不可见。

#### P1-2 laiyipao 覆盖率阈值棘轮 85 → 86（**已复核：当前不能直接提**）

1. **现状**：阈值 85（`laiyipao/server/scripts/coverage-gate.mjs:31` `export const THRESHOLD = 85;`）。现量见 `docs/work/laiyipao/notes/2026-12-18-002-coverage-current-reading.md`：**85.10%（9974/11721）**，PASS。
   - 注意：README 原先写的 85.8% 引自 `2026-11-08-002-coverage-2026-10-28.md`，而那份文件开头自己声明「数字保留不改……不代表当前读数」，属**历史锚点**。README 已按现量改为 85.1%。
2. **结论（算术，按语句数不按百分点）**：11721 条语句下 85% 需 9963 条、86% 需 10081 条；现状 9974 条 ⇒ **离 85% 只剩 11 条语句，离 86% 还差 107 条**。直接把 `THRESHOLD` 改成 86 会当场红。
3. **修订目标**：本项改成两段——①先补覆盖到 ≥86%（107 条语句，优先 `cmd/api` 13.0%（17/131）、`cmd/seed` 40.7%（11/27）、`internal/service` 82.8%（5301/6399）三处）；②补齐后把阈值提到 86 并保持绿，且**补完应把余量留到 ≥1 个百分点（约 117 条语句）**，否则下次重构又会踩到只剩 11 条的余量。
4. **验收**：①`cd laiyipao/server && node scripts/coverage-gate.mjs coverage-go.out` 打印的合计 ≥86.00%；②`node scripts/coverage-gate.test.mjs` exit 0；③提阈值后同一 profile 仍 PASS；④**不许**为了到线放宽 `scripts/coverage-scope.list` 的排除口径（每行理由必须仍成立）。
5. **工作量**：中（107 条语句要写真实用例，不是调参）。
6. **风险/不做**：先提阈值再补覆盖 = 立刻红并阻塞全仓；只补到 85.9% 就提也是同一个坑。

#### P1-3 多实例/HA 矩阵与 SLO 检查转成可触发的运维 SOP

1. **现状**：`scripts/multi-instance-check.mjs`、`scripts/check-slo.mjs` 均无 CI 调用（普查 §7#7/#8），只因需要真实 PG + 双实例 / 压测结果。
2. **目标**：保持不进 PR CI，但提供 `workflow_dispatch` 入口或 `docs/work/cross/ops/` 可执行 SOP，输入/输出固定。
3. **验收**：SOP 里的命令可复制执行；或新增 workflow_dispatch job 且 `ci-workflow-gate.py` 契约通过。
4. **工作量**：中。
5. **依赖**：需要一个可用的 PG 环境。
6. **风险/不做**：这两个门禁继续停留在「写了但没人跑」。

#### P1-4 oa4rust 前端 E2E（Playwright）夜间轨

1. **现状**：`test:e2e` 无 CI 调用（普查 §4）。
2. **目标**：夜间或 workflow_dispatch 跑，失败不影响 PR 但有人看。
3. **验收**：`cd oa4rust && pnpm test:e2e` 在 CI 环境可跑通（或明确记录需要的前置服务）。
4. **工作量**：中（需要浏览器与后端环境）。
5. **依赖**：后端启动脚本。
6. **风险/不做**：三端交互回归只能靠人工。

#### P1-5 SBOM 与锁定依赖的同步评测（**已落地，剩口径补强**）

1. **现状（2026-12-18 更新）**：`sbom.cdx.json` 已从「5 个 npm 空骨架」变成真实依赖清单——1701 组件（application=5、cargo=611、go=45、npm=1013、pypi=27），由 `scripts/security-baseline-tools.py::build_sbom()` 纯解析 `oa4rust/backend/Cargo.lock`、`laiyipao/server/go.sum`、三份 `pnpm-lock.yaml`、`augmentor/requirements.lock.json` 生成，1.68s、无 serialNumber/timestamp、按 bom-ref 排序去重（两次生成 sha256 相同）。`supplychain-security.yml` 的 sbom job 已加 `git diff --quiet -- sbom.cdx.json`，不一致即 `::error::` + diff 摘要 + exit 1。
2. **目标（剩余部分）**：①「新增依赖风险用 base/head diff 判断」这一半还没做——现在只能判「入库件是否过期」，判不了「这次 PR 新增了哪些依赖」；②pypi 27 个组件只有包名没有版本（`requirements.lock.json` 只记名字与 sha256），要在文件里写明这是口径限制而不是解析失败。
3. **验收**：①`python scripts/security-baseline-tools.py sbom` 后 `git diff --quiet -- sbom.cdx.json` exit 0；②改任一 lock 文件一个版本 → 该命令 exit 1 且 diff 里能看到具体组件；③PR 场景下输出「新增/删除组件清单」（可直接用两次 SBOM 的 bom-ref 集合差，不需要 CycloneDX 规范条款）；④pypi 无版本在 `_note`/`metadata` 里有说明。
4. **工作量**：小（②③是纯集合差，脚本里加一个子命令即可）。
5. **依赖**：无。
6. **风险/不做**：CycloneDX 规范页在本环境不可达（`web_fetch` 被 SSRF 防护阻断），所以验收**不引规范条款编号**，只用「重生成后 diff 非空即红」这种可执行判据；等规范页可达再补条款对照。

### P2（有余力再看）

#### P2-1 Rust 精确 FromSql 类型检查（整数宽度）
1. 现状：`row_type_audit.py` 的 `RUST_FAMILY` 把 `i32/i64` 同归 `int`；但 `postgres-types` 是 `i64←INT8` 严格对应（t247 探针实测 2 条命中均为 `to_char` 投影，故当前 0 真缺陷）。
2. 目标：审计能区分 INT4/INT8。
3. 验收：`python scripts/row_type_audit.py --self-check`；注入 `let x: i64 = row.get("int4_col")` 必须红。
4. 工作量：小（改家族映射 + 自检夹具）。
5. 依赖：无。
6. 风险/不做：未来出现 `INTEGER` 读成 `i64` 时会 panic 而门禁不报。

#### P2-2 SeaORM 实体字段与 DDL 可空性对齐
1. 现状：36 个 `derive(EntityModel|FromQueryResult)` 实体；失败模式是 `DbErr` 而非 panic（t259 结论）。
2. 目标：实体字段 `Option<T>` 与 DDL 可空性一致，给出扫描报告。
3. 验收：一条脚本命令输出不一致清单（可为 0）。
4. 工作量：中。
5. 依赖：无。
6. 风险/不做：NULL 列被声明为非 Option 时运行期才报错。

#### P2-3 依赖升级自动化策略复核
1. 现状：`.github/dependabot.yml` 已存在；工作流对 pinned/floating RustSec 分开跑（`oa4rust-supply-chain.yml`）。
2. 目标：确认升级 PR 会被全部相关门禁覆盖，并记录合并策略。
3. 验收：文档 + 一次演练 PR 的门禁列表。
4. 工作量：小。
5. 依赖：无。
6. 风险/不做：升级靠人肉，供应链漂移不可见。

#### P2-4 augmentor 流水线指标可观测化
1. 现状：`augmentor/OPTIMIZATION_LOOP.md` 有逐轮性能记录，但没有统一指标出口。
2. 目标：吞吐/内存/缓存命中有固定 JSON 报告。
3. 验收：`cd augmentor && python -m pytest tests -q` 之外能产出一份可 diff 的指标文件。
4. 工作量：中。
5. 依赖：无。
6. 风险/不做：优化不可回归验证。

---

## §4 不建议做

| 项 | 理由 |
|---|---|
| DiskCache._metadata 改结构 | 已拍板关闭。 |
| A280 剩余 7 处 raise_internal_error 改返回码 | 已拍板关闭，保留 500。 |
| augmentor 纯展示表 index rowKey 调整 | 已拍板关闭。 |
| admin Wiki 主配置吞错 | 已拍板「待议」，没有新证据前不动。 |
| D5 波次轮换地形 | 已拍板「待拍板」，需要产品决策，不是工程任务。 |
| 把 oa4rust 前端 lint/format 重新设为 CI 门禁 | `oa4rust-web.yml:95` 已明确不作为门禁（普查 §4）。 |
| 把 supplychain-contract.test.mjs 接进 CI | 结构契约已被 `ci-workflow-gate.py --self-test` 全量覆盖，接线要额外依赖与基线文件（普查 §9）。 |
| 在没有环境的情况下把 E2E / 多实例检查塞进 PR CI | 需要浏览器 / 双实例 + PG，会长时间 flaky。 |

---

## §5 自查：是否可直接派单

### 5.1 P0（**四项已全部落地并经独立复核，2026-12-18**）

| P0 | inScope 文件 | 可执行 verify | 状态 |
|---|---|---|---|
| P0-1 | `.github/workflows/warnings-gate.yml` | `node scripts/check-warnings.mjs --only admin-config-drift` + `python scripts/ci-workflow-gate.py` | 已落地（t275） |
| P0-2 | `scripts/check-warnings.mjs` | `cd oa4rust/backend && python scripts/cross_check_r7_readonly.py --self-test` | 已落地（t275，r7 cmd 前置 `--self-test &&`） |
| P0-3 | `scripts/ci-workflow-gate.py`、`scripts/workflow-gate-contract.yml`、`scripts/tests/` | `python scripts/ci-workflow-gate.py --self-test` | 已落地（t276，20 个 CHECKS id + 8 条 UNWIRED 登记 + 4 种注入各自红） |
| P0-4 | `README.md`、`scripts/check-docs-integrity.mjs`、`scripts/tests/docs-integrity.test.mjs` | `node scripts/check-docs-integrity.mjs` | 已落地（t277，5 项规模指标断言 + 17 条注入自测） |

### 5.2 P1 是否可直接派单

| P1 | inScope 文件 | 可执行 verify | 可派单 |
|---|---|---|---|
| P1-1 | `.github/workflows/oa4rust-ci.yml`（`shared-coverage` job 的 `if:`） | `python scripts/ci-workflow-gate.py` + 一次真实 dispatch 产出覆盖率数字 | 是（结构可改，**真实数字需手动 dispatch 才有**，验收要接受这一点） |
| P1-2 | `laiyipao/server/**` 测试文件 + `laiyipao/server/scripts/coverage-gate.mjs:31` | `node scripts/coverage-gate.mjs coverage-go.out`（≥86.00%）+ `node scripts/coverage-gate.test.mjs` | 是，但**必须先补 107 条语句**，不能只改阈值 |
| P1-3 | `docs/work/cross/ops/`（新 SOP）或 `.github/workflows/*.yml` 的 dispatch job | SOP 命令可复制执行；若加 job 则 `python scripts/ci-workflow-gate.py` | 是（需真实 PG + 双实例，CI 侧只能 dispatch） |
| P1-4 | `.github/workflows/oa4rust-web.yml`（夜间 job）+ `oa4rust/playwright.config.ts` | `cd oa4rust && pnpm test:e2e:list`（7 个 spec 可枚举）+ 一次夜间运行 | 是（7 个 spec 已存在，`globalSetup` 与 `BASE_URL` 需真后端） |
| P1-5 | `scripts/security-baseline-tools.py`、`sbom.cdx.json` | `python scripts/security-baseline-tools.py sbom` + `git diff --quiet -- sbom.cdx.json` | 是（入库件一致性已落地 t279，剩 base/head 组件差 + pypi 口径说明） |

## §6 限制

- 子项目规模用 `git ls-files` 统计受跟踪文件，不包含未跟踪的生成物；测试「规模」按测试类文件数，不等于用例数（augmentor 10737 用例、llm-lab 95 用例来自 README 实测记录）。
- 线上对标（2026-12-18 第二轮）：已**逐页打开取证**的有 openapi-axum 的 CI 指南、Insta 官方文档、uncomfyhalomacro 的 axum+utoipa 工程博客、Unity Economy 官方文档、Python `functools` 官方文档、DataDreamer 的 arXiv 摘要页、SLSA v1.0 levels、OpenSSF Scorecard 官网。仍**只有搜索摘要**（本环境不可达：域名解析到内网地址 / TLS 握手被重置）的有：utoipa 的 docs.rs 页、GitHub 上的 dagcache / varve / augmentoolkit / gostack、Nimblique / AccelByte / Bugnet 三篇、OWASP ASVS、CycloneDX、OWASP DevSecOps Guideline、NIST SP 800-204D。标「二手摘要」「无直接证据」的条目不得当作已核实的事实使用。
- 对标只到**文档层**：没有逐条本地复现别人的做法（例如没有真的接 oasdiff、没有真的跑 Scorecard）。
- 并发工作区：盘点期间其他成员仍有未提交改动，`文件:行号` 以本文件写作时的工作树为准。
