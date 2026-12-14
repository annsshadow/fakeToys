# 06 · 平台层机会（CI/CD · 门禁 · 文档 · 仓库卫生 · 供应链 · DX）

> 审计日期：2026-12-14 · 范围：monorepo 工程平台（不含业务代码）· 仓库根：`D:\WORKSPACE\fakeToys`
>
> 方法与口径：
> - 只读命令（`git ls-files` / `git tag` / `git log` / 文件尺寸统计 / `Select-String`），未改代码、未清理仓库。
> - 唯一写入：本文件。
> - 不记录任何密钥或环境真值；出现的目录体积与文件名均来自仓库内可见内容。
> - Hindsight 在本工作区不可用（`hindsight_search_pages` 返回 “Hindsight memory is disabled for this workspace”），未查记忆页。
> - 与 `01-repo-inventory.md` 的分工：它做现状盘点，本文只给**可执行的进化机会**；体积数字若已在其 §五 出现，这里只引用结论、不重复清单。

---

## A. CI/CD

### A1. `docs.yml` 是唯一不按 SHA 钉住 Actions 的 workflow

- **证据**：`.github/workflows/docs.yml:33,38,44,77,78,91`（`actions/checkout@v4`、`actions/setup-go@v6`、`peaceiris/actions-hugo@v3`、`actions/configure-pages@v5`、`actions/upload-pages-artifact@v3`、`actions/deploy-pages@v4`）；全仓 `uses:` 统计为 pinned=True 69 / pinned=False 6，6 条全部在 `docs.yml`。对比 `.github/workflows/warnings-gate.yml:41-43`、`.github/workflows/oa4rust-ci.yml:38-40` 均为 40 位 SHA。
- **现状与问题**：`docs.yml` 是唯一带 `pages: write` + `id-token: write` 的发布路径（`.github/workflows/docs.yml:19-22`），却是供应链约束最弱的一条；浮动 tag 可被上游静默改指。同时 `.github/dependabot.yml:52-161` 没有 `package-ecosystem: github-actions`，所以 69 处 SHA 也永远不会被更新——两种策略都没有自动更新。
- **建议动作**：把 6 处钉成 SHA（可用 pin-github-action / ratchet），并在 dependabot 增加 `github-actions` 生态（directory `/`），让它同时维护其余 workflow 的 SHA 与版本注释。
- **预期收益**：高权限路径不再有浮动依赖；版本升级变成可审 PR。
- **成本与风险**：6 行改动 + 一条 dependabot 配置；SHA 更新会产生 PR 噪音，可用 dependabot group 收敛。
- **与现有计划重叠**：与仓库既有的“动作一律 pin”约定、`01-repo-inventory.md` 的 CI 盘点。
- **优先级初判**：**高**（安全 × 一致性，成本最低）。

### A2. 每个 PR 无条件跑约 18 个 job，与改动面无关

- **证据**：`oa4rust-ci.yml:10`（`pull_request:` 无 paths，文件内 11 个 job：quality:25 / unit-tests:72 / integration-tests:158 / security-regression:239 / seeded-route-scan:288 / startup-smoke:347 / openapi-guard:448 / fi002-column-scan:473 / column-nullability-scan:493 / limit-scan:525 / shared-coverage:544）；`laiyipao-ci.yml:26-27`（PR 无 paths，server/admin/miniapp/dependency-audit 4 job）；`auto-checkin-ci.yml:18-19`；`warnings-gate.yml:25`；`oa4rust-supply-chain.yml:4`（PR 无 paths）。合计一个文档 PR 也会拉起 oa4rust Rust 全量测试（各 job timeout 30/60/90/45/45/30 分钟）。
- **现状与问题**：放弃 paths 过滤是为了让 required check 始终存在（仓库已记录该教训，`oa4rust-ci.yml:8-9`、`laiyipao-ci.yml:8-20`），代价是所有 PR 都付全量成本；`oa4rust-supply-chain` 还在每个 PR 上从源码编译扫描器（见 A5）。
- **建议动作**：保留“workflow 触发器无 paths”，在 workflow 内部加一个 `changes` job（dorny/paths-filter），重型 job 用 `needs: changes` + `if: needs.changes.outputs.oa4rust == 'true'`；把 required check 指向一个**总是存在**的聚合 job（如 `gate`，`if: always()` 汇总）。
- **预期收益**：文档/单子项目 PR 从 ~18 job 降到 2–3 个；单项目 PR 只跑自己的门禁；required 语义不变。
- **成本与风险**：要重设 branch protection 的 required 列表；`if` 漏配会让真变更跳过门禁，故必须用聚合 job 兜底，并给“paths 变更必跑”写一条自测。
- **与现有计划重叠**：`oa4rust-ci.yml:8-15` 的门禁纪律注释、`docs/plans/f2e-endpoint-tracker.md` 的教训。
- **优先级初判**：**高**。

### A3. `oa4rust-ci.yml` 的 11 个 job 大量逐字重复

- **证据**：postgres service 6 份（`oa4rust-ci.yml:86-98, 169-181, 251-263, 300-312, 359-371, 552-564`）；`Apply migrations` 4 份（`:121, :204, :329, :386`）；`Cache cargo registry` 7 份（`:54, :113, :196, :272, :321, :381, :573`）；sccache 安装 6 份；Rust 版本 `1.98.1` 在 7 处硬编码（`:45, :107, :190, :269, :318, :378, :570`），而 `oa4rust/backend/rust-toolchain.toml:4` 已经钉了同一版本。
- **现状与问题**：升级 Postgres digest、改迁移命令、抬 Rust 版本都要改 4–7 处，漏一处就是某个 job 用旧值；`rust-toolchain.toml` 只对本地生效，CI 走 dtolnay action 的显式版本，两者没有自动对拍。
- **建议动作**：抽 `.github/actions/rust-job/action.yml`（composite：按 `rust-toolchain.toml` 装工具链、sccache、registry cache）与一个 postgres+migrate composite；或改用 reusable workflow。
- **预期收益**：599 行可降到约一半；单点升级；CI 与本地工具链一致。
- **成本与风险**：composite action 的输入/默认值需要设计；改完必须跑一轮全量确认。
- **与现有计划重叠**：与 A2 同一批编辑，建议一起做。
- **优先级初判**：**高**（与 A2 合并收益最大）。

### A4. runner 与解释器版本漂移（同一仓库两套标准）

- **证据**：`auto-checkin-ci.yml:31 runs-on: ubuntu-latest`（全仓唯一，其余 28 处均 `ubuntu-24.04`）；`oa4rust-ci.yml:459, 484, 504, 537 python-version: "3.x"`；而 `warnings-gate.yml:51-55` 明确写“钉 3.12 … 3.x 会漂到 3.15，新解释器的 DeprecationWarning 会误触本门禁”。
- **现状与问题**：`ubuntu-latest` 随 GitHub 镜像切换整体漂移；`3.x` 每次装当天最新 Python，与仓库自己的教训直接矛盾。
- **建议动作**：`ubuntu-latest` → `ubuntu-24.04`；`3.x` → `3.12`（或引入 `.python-version` 统一）。
- **预期收益**：可复现，消除“同一份代码莫名红/绿”。
- **成本与风险**：需确认 4 个扫描脚本在 3.12 上可跑；成本低。
- **与现有计划重叠**：A1 的钉版本主题。
- **优先级初判**：**中**。

### A5. 供应链扫描器每次从源码安装，无二进制缓存

- **证据**：`oa4rust-supply-chain.yml:31-37`（`rustup toolchain install 1.88.0` + `cargo install --locked cargo-audit --version 0.22.2` + `cargo install --locked cargo-deny --version 0.20.2`）；`laiyipao-ci.yml:360`（`go install golang.org/x/vuln/cmd/govulncheck@v1.9.0`）。
- **现状与问题**：每个 PR / 每日 schedule 都重新编译两个 Rust 二进制和 govulncheck；20 分钟 timeout 里大半是安装时间，且没有 `~/.cargo/bin` / `~/go/bin` 缓存。
- **建议动作**：用 `taiki-e/install-action`（预编译二进制 + 内置缓存，需 pin SHA）或 `actions/cache` 缓存二进制目录，key 带版本号。
- **预期收益**：每 PR 省 5–15 分钟，timeout 余量变大。
- **成本与风险**：引入一个第三方 action；需确认目标架构有预编译产物。
- **与现有计划重叠**：A3 的缓存策略。
- **优先级初判**：**中高**。

### A6. `auto-checkin-ci.yml` 缺最小权限与超时

- **证据**：`auto-checkin-ci.yml` 全文 61 行，无 `permissions:`、无 `timeout-minutes`；其余 8 个 workflow 均有 permissions 块。
- **现状与问题**：依赖仓库默认 token 权限（可能是读写）；挂死的 job 默认能跑 6 小时。
- **建议动作**：加 `permissions: contents: read` 与 `timeout-minutes: 15`。
- **预期收益**：与全仓一致；限制失控成本。
- **成本与风险**：极低。
- **与现有计划重叠**：无。
- **优先级初判**：**中**（低成本的卫生项）。

### A7. “形式主义门禁”的现成证据与通用处方

- **证据**：`oa4rust-ci.yml:65-66`（designer route reconciliation 已退休）；`oa4rust-ci.yml:222-229`（integration-scenarios 因 21 条 `#[ignore]` 场景从未执行、长期全红而退休）；`oa4rust-ci.yml:337-346`（behavior-compare 因比较器从未入仓而删除）；`oa4rust-web.yml:78-81`（Biome 门禁“自加入起从未绿过”而退休）。现存半截门禁：`oa4rust-ci.yml:448-461` 的 openapi-guard 只断言 securitySchemes 存在，不校验生成物是否落后（后者只在本地 warnings-gate 的 `openapi-paths` 项）。
- **现状与问题**：“有 job”不等于“能拦住问题”。这些门禁都曾长期以绿/红但无效的形态存在；`warnings-gate` 的 pattern 断言也有同类风险（见 B4）。
- **建议动作**：每个门禁登记“它能拦住什么失败”，并配一个可失败的注入用例；没有反例的门禁要么补反例，要么标为 advisory 并降级。仓库已有成熟范式：`laiyipao-ci.yml:176-185`（类型检查注入错误必须失败）、`:256-267`（miniapp 同款）、`:397-402`（audit gate 变异测试）。
- **预期收益**：把“门禁数量”变成“门禁有效性”。
- **成本与风险**：每个门禁加一支“守卫的守卫”有成本；可先覆盖 openapi-guard、warnings-gate、docs 断言。
- **与现有计划重叠**：与 B4 同源。
- **优先级初判**：**高**（这是门禁文化的核心问题）。

### A8. 文档站只在 main push 构建，PR 无任何验证；paths 有冗余

- **证据**：`.github/workflows/docs.yml:8-17`（只有 `push: branches: [main]` + `workflow_dispatch`，无 `pull_request`）；`:11-15` 的 `docs/**` 已覆盖 `docs/projects/**` 四行。
- **现状与问题**：文档改动要合并后才知道构建失败；而 `docs.yml` 的 HTML 断言最容易在主题升级时红（见 C3）。
- **建议动作**：增加 `pull_request` 触发（build-only；deploy job 加 `if: github.event_name != 'pull_request'`）；paths 收敛为 `docs/**` + workflow 自身。
- **预期收益**：文档 PR 在合并前发现构建/断言失败；少 4 行冗余。
- **成本与风险**：每个文档 PR 多一个约 2 分钟的 job；可继续用 paths 过滤（docs 构建不是 required check）。
- **与现有计划重叠**：C3。
- **优先级初判**：**中**。

---

## B. warnings gate（`scripts/check-warnings.mjs`，19 项）

### B1. 19 项里 CI 只跑 5 项，最易腐烂的 6 项没有任何 CI

- **证据**：`warnings-gate.yml:67` → `node scripts/check-warnings.mjs --only rust-lints,llm-lab,llm-lab-tests,augmentor-web,license`；`scripts/check-warnings.mjs:194-359` 定义 19 项（`node scripts/check-warnings.mjs --list` 可复现）。未在 CI 出现的 14 项中，rust/desktop/mobile/go/admin/miniapp/auto-checkin/augmentor 由各自 workflow 以另一种实现覆盖，但 `admin-config-drift`、`script-paths`、`r7-readonly-cross-check`、`openapi-paths`、`generated-tests`、`generated-artifacts` 这 6 项**完全没有 CI**。
- **现状与问题**：最需要机械执行、最容易腐烂的生成物一致性检查只在开发者本地“自觉”跑；它们正是仓库历史上“空转门禁”的事故类型（`.gitignore:62-103` 的注释记录了 O13 的根因：脚本不入库，CI 永远 exit=2）。
- **建议动作**：把这 6 项并入 `warnings-gate`（都是秒级到分钟级；openapi-paths / generated-tests 需要 `oa4rust/backend` 的 Python 与源码，不需要编译 Rust）。
- **预期收益**：生成物漂移在 PR 上被拦，而不是等下一次有人记得。
- **成本与风险**：warnings-gate 运行时间 +几分钟；需确认这些脚本在干净克隆上没有隐藏依赖（`script-paths` 项存在正是为此）。
- **与现有计划重叠**：A3 的 workflow 编辑。
- **优先级初判**：**高**。

### B2. README 的门禁读数与脚本自相矛盾

- **证据**：`README.md:71` 写“编译告警门禁 **13 通过 / 0 失败 / 0 跳过**”，而 `README.md:135` 的清单是“19 项检查”，脚本也定义 19 项。
- **现状与问题**：仪表盘读数是宣称值而非实测值；同一页两处数字不一致。
- **建议动作**：改成“19 项；其中 CI 覆盖 5 项”（与 B1 同步），或删掉具体数字、改为“以脚本输出为准”（`README.md:72` 对提交数已经用这个模式）。
- **预期收益**：恢复“实测值”的可信度。
- **成本与风险**：极低。
- **与现有计划重叠**：无。
- **优先级初判**：**中**。

### B3. `requires` 守门把“跳过”混进“通过”的读法

- **证据**：`scripts/check-warnings.mjs:294-304`（`llm-lab-tests` 的 `requires: () => hasPythonModule('pytest') ? true : '当前 python 无 pytest 模块'`）；`:486-491`（requires 不满足直接 resolve 为 SKIP）；`:594-597`（汇总单独计 skipped，退出码只看 failed）。
- **现状与问题**：没有 pytest 的开发机（脚本注释自己说 managed python 无 pytest）看到的是“0 失败”，很容易读成全绿；CI 里 pytest 由 `llm-lab/requirements.txt:5`（`pytest>=9.2.0`）提供，所以 CI 会真跑，但本地与 CI 的读数口径不同。
- **建议动作**：汇总行显式打印“SKIP ≠ PASS”；或对 CI 必需的检查加 `--require-all`，让 SKIP 也失败。
- **预期收益**：消除“静默跳过”的歧义。
- **成本与风险**：低。
- **与现有计划重叠**：无。
- **优先级初判**：**低**。

### B4. 19 项检查没有“守卫的守卫”

- **证据**：唯一测试是 `scripts/tests/check-warnings-only.test.mjs`（只测 `--only` / `--list` 参数层，不发构建命令）；`scripts/check-warnings.mjs:151-177` 的 `script-paths` 只扫描 `CHECKS[].cmd` 里的 `scripts/...` 字符串，**不扫描 workflow YAML** 引用的脚本（例如 `.github/workflows/oa4rust-web.yml:88` 的 `scripts/assert-no-warnings.sh`、`laiyipao-ci.yml:132` 的 `scripts/coverage-gate.mjs`）。
- **现状与问题**：pattern 写坏、路径改名、脚本被移出 git 时，门禁的失效形态是“更绿”。仓库反复吃过这个亏（`oa4rust-ci.yml:222-229` 的 21 个 `#[ignore]` 场景从未执行）。
- **建议动作**：为每个 pattern 加“注入已知坏输出必须 FAIL”的表驱动测试；把 `script-paths` 扩展到 workflow YAML。
- **预期收益**：门禁本身可被信任。
- **成本与风险**：中等代码量；可先覆盖最高频的 rust / vite / python 三类 pattern。
- **与现有计划重叠**：A7。
- **优先级初判**：**高**。

### B5. 维护成本：597 行脚本承载 5 个项目的构建知识

- **证据**：`scripts/check-warnings.mjs` 597 行；`CHECKS` 每项嵌入其他子项目的命令、路径、超时；`prepareHostEnvironment`（`:397-471`）为宿主注入做隔离；`.gitignore:62-103` 为被引用脚本维护 20+ 条 negation。
- **现状与问题**：任何子项目改脚本名/构建命令都要同步这里；它既是“统一入口”，又与各自 CI 重复实现同一判据（两套真值面，必然漂移）。
- **建议动作**：各子项目在 package.json / Makefile 暴露 `gate:warnings`，根脚本只做编排与汇总；pattern 与命令下沉到子项目。
- **预期收益**：所有权清晰，变更局部化。
- **成本与风险**：一次性搬迁，需一轮全量验证。
- **与现有计划重叠**：D3（.gitignore 联动）、F2（统一入口）。
- **优先级初判**：**中**。

---

## C. 文档

### C1. 两套文档站并存：Hugo/OINK 是现行，MkDocs 是遗留

- **证据**：`mkdocs.yml`（147 行；`:4` 仍写“推送到 main，GitHub Actions 自动构建并部署到 GitHub Pages”）、`requirements-docs.txt:2-3`（`mkdocs==1.6.1`、`mkdocs-material==9.8.2`）、`docs/stylesheets/extra.css`（只被 `mkdocs.yml:64` 引用）、根 `site/`（7.0 MB，被 `.gitignore:288` 忽略的 MkDocs 产物）、`.venv-docs/`（87.3 MB）、本地与远端 `gh-pages` 分支（提交 `42bc22b50` / `0ddf1db31` 的信息为 “Deployed … with MkDocs version: 1.6.1”）。同时 `docs/README.md:3` 明说 Hugo/OINK 已“替代原先的 MkDocs Material 发布流程”，`.github/workflows/` 里没有任何 mkdocs 步骤（grep 无命中）。
- **现状与问题**：两套配置、两份依赖清单、一个死分支、一个 87 MB 虚拟环境；`mkdocs.yml:99-147` 的 nav 只列 3 个项目，与四项目站点结构不一致。新人无法判断哪套是现行。
- **建议动作**：先给遗留文件加 `LEGACY — not deployed` 头注；取得用户同意后删除 `mkdocs.yml` / `requirements-docs.txt` / `docs/stylesheets/extra.css`，并处理 `gh-pages` 分支与 `.venv-docs`。
- **预期收益**：单一文档栈；少一份 7 MB 产物与 87 MB 本地环境；消除“跟错文档”的风险。
- **成本与风险**：删除不可逆；需确认 `gh-pages` 不再被 Pages 使用（`docs.yml:77-91` 已用 actions/deploy-pages）。
- **与现有计划重叠**：`docs/STRUCTURE.md`、`docs/site/STRUCTURE.md`。
- **优先级初判**：**中高**（先标注，再删）。

### C2. 两份 `STRUCTURE.md` 重复且已过时

- **证据**：`docs/STRUCTURE.md`（2734 B）与 `docs/site/STRUCTURE.md`（2733 B）正文相同（`Compare-Object` 无差异，仅差 1 字节）；`docs/STRUCTURE.md:53` 仍写例外 `linux-7.1.3/`，但 `docs/` 根已无该目录。
- **现状与问题**：同一约定两份拷贝，必然漂移；且已有一条失效条目。
- **建议动作**：保留 `docs/STRUCTURE.md`，另一份改为一行链接或删除；删掉失效例外。
- **预期收益**：约定只有一个真值源。
- **成本与风险**：极低。
- **与现有计划重叠**：C1。
- **优先级初判**：**中**。

### C3. `docs.yml` 的 HTML grep 断言脆弱，且没有链接检查

- **证据**：`.github/workflows/docs.yml:56-75`（`grep -q 'class=cards'`、`! grep -q '<span></span></a>'`、`! grep -q '<h1></h1>'` 等）。
- **现状与问题**：断言依赖 OINK 主题的 HTML 细节；主题升级或属性加引号就会假红/假绿。它也不检查链接、图片和 frontmatter。OINK 版本由 `docs/site/go.mod:5` 钉（`v1.9.0`），升级时必然要人工修这些断言。
- **建议动作**：内容层用 Hugo 的 `--panicOnWarning` / `--printPathWarnings`，产物层用 link checker（如 lychee）扫 `docs/site/public/`；保留“四项目栏目存在”这类结构性断言，删掉依赖具体标签的断言。
- **预期收益**：断言随内容而不是随主题变化；真正发现坏链。
- **成本与风险**：引入 link checker action（需 pin SHA）；要处理外链白名单与限速。
- **与现有计划重叠**：A8。
- **优先级初判**：**中**。

### C4. `docs/work` 与 `docs/projects` 分层合理，但比例失衡且缺保留策略

- **证据**：`git ls-files docs` 的二级目录计数：projects 52、shared 63、site 20、work 4182；`docs/STRUCTURE.md:7-10` 定义 projects 为“已发布文档源”、work 为“过程留痕，不进站点”。
- **现状与问题**：分层本身清楚，但约 98.6% 的文档文件不发布，站点只有 52 个源文件；`docs/work` 同时承担“审计证据”和“仓库体积”两个角色（见 D1）。
- **建议动作**：在 `docs/STRUCTURE.md` 增加“保留策略”一节（例如只保留最近 N 轮逐轮审计的截图，其余归档到外部或压缩），并明确发布文档是唯一需要维护的“产品”。
- **预期收益**：体积可控、检索更快、克隆更小。
- **成本与风险**：涉及删除历史证据，需用户决定。
- **与现有计划重叠**：D1。
- **优先级初判**：**中**。

---

## D. 仓库卫生

> 根目录体积清单见 `01-repo-inventory.md` §五；本节只给“为什么/怎么改”，不重复盘点。

### D1. `docs/work` 的逐轮审计占已跟踪体积的约七成

- **证据**：已跟踪文件合计 326.1 MB（逐文件求和），`.git` 481.6 MB；`docs/work/laiyipao` 228.7 MB / 3970 文件（其中 `audits/` 3754 文件）；最大文件：`laiyipao/server/testdata/engine_pure_vectors.json` 19,975,299 B、`docs/work/oa4rust/notes/2026-11-08-004-cjk-recovery-log.md` 15,121,224 B、`docs/work/cross/ops/2026-11-14-001-current-state.md` 1,869,300 B。
- **现状与问题**：每个 clone 都要付 326 MB；绝大多数是截图和一次性日志，不进站点、不被 CI 使用。历史里已无法瘦身（除非重写历史）。
- **建议动作**：定保留策略（保留每轮报告 `.md`，截图移出/压缩/放到 release 附件）；新轮次禁止提交截图；若必须保留二进制再评估 Git LFS。
- **预期收益**：克隆与磁盘减半以上。
- **成本与风险**：清理历史需要 `git filter-repo`（破坏全部 SHA，仓库有 633 个提交、21 个 tag、多个分支，成本高）；只做“未来不新增”是低风险方案。
- **与现有计划重叠**：`01-repo-inventory.md` §五、C4。
- **优先级初判**：**高**（增量部分），历史清理单列。

### D2. 根目录三份包管理文件并存，其中一份 lock 已陈旧

- **证据**：`package.json:1-6`（只有 `@playwright/test`，`packageManager: pnpm@11.25.0`）、`pnpm-lock.yaml:9-13`（`@playwright/test` 1.65.2）、`package-lock.json:8`（`@playwright/test: ^1.62.1`，陈旧）、根 `node_modules/` 36.4 MB；`oa4rust/package.json:28` 已声明 `@playwright/test: 1.65.2`。
- **现状与问题**：同一依赖三种声明，npm lock 落后；`.github/dependabot.yml:131` 又把根目录按 npm 管；读者无法知道该用哪个包管理器。
- **建议动作**：删除 `package-lock.json`（或整体删掉根 package.json，让 oa4rust 的 workspace 承担 playwright）；在 README/CONTRIBUTING 写清唯一包管理器。
- **预期收益**：一个真值源，少一份 lock 漂移。
- **成本与风险**：需确认没有脚本从根 `npm ci`（workflow 里没有根 npm 步骤）。
- **与现有计划重叠**：E3（dependabot）。
- **优先级初判**：**中**。

### D3. `.gitignore` 用“整目录忽略 + 逐文件反选”管理脚本

- **证据**：`.gitignore:62-103`（`oa4rust/backend/scripts/**` 后接 20+ 条 `!`），文件 649 行 / 37172 B；`oa4rust/backend/scripts` 中 7 个已跟踪脚本没有对应 negation：`audit_write_gating.mjs`、`bench_endpoint_latency.sh`、`bench_endpoint_latency_multi.sh`、`bench_release_profile.sh`、`fi002_column_scan.py`、`pre_build.rs`、`scan_row_get_column_mismatch.py`（`git add -f` 入库）。
- **现状与问题**：新增门禁脚本必须记得改 `.gitignore` 并加注释，否则干净克隆上“找不到文件”（仓库已因此吃过空转，见 `.gitignore:67-70` 注释）；7 个漏网说明规则已经不一致。
- **建议动作**：反转策略——不忽略 scripts 目录，只忽略确定的产物（generated/、token、临时输出）；或把 gate 脚本移到独立 `gates/` 目录统一入库。
- **预期收益**：加脚本不再需要改 ignore；消除“本地有、CI 无”的失效形态。
- **成本与风险**：需确认 scripts 下没有不该入库的东西（`.token` 已单独忽略）；改动后 `git status` 会暴露一批文件，需逐个判断。
- **与现有计划重叠**：B5。
- **优先级初判**：**高**。

### D4. 被跟踪的二进制与巨型文件

- **证据**：`oa4rust/backend/swagger-ui-v5.17.12.zip` 4,388,476 B；`auto-checkin/AutoCheckin.xml`；`laiyipao/server/testdata/engine_pure_vectors.json` 19,975,299 B；`docs/work/oa4rust/notes/2026-11-08-004-cjk-recovery-log.md` 15,121,224 B；`augmentor/OPTIMIZATION_LOOP.md` 1,731,329 B 与 `OPTIMIZATION_LOOP_2.md` 2,127,155 B。
- **现状与问题**：zip/xml 不可 diff；20 MB testdata 每次变更重存一份 blob。
- **建议动作**：swagger zip 改为运行时下载或 release 附件（若代码只解压一次）；testdata 若可生成则改为生成脚本 + 小样本；大 md 拆分或归档。
- **预期收益**：仓库变小、diff 有意义。
- **成本与风险**：需确认没有构建步骤依赖这些文件；历史清理需要 filter（只做“未来生效”即可）。
- **与现有计划重叠**：D1。
- **优先级初判**：**中**。

### D5. 根目录异常项（本地残留，非仓库内容）

- **证据**：`%SystemDrive%/`（0.9 MB / 3 文件，`.gitignore:740` 已拦，内容为 Windows 缓存数据库，属路径展开事故）、`_x/` 与 `data/` 空目录、`site/` 7.0 MB（MkDocs 产物）、`coverage.xml` 3.2 MB（未跟踪，`.gitignore:168`）。
- **现状与问题**：这些是本地环境残留；`%SystemDrive%` 这种目录名还会被 shell 误读。
- **建议动作**：确认无程序读取后清理（需用户授权）；可加一条“根目录只允许 X”的约定或清理脚本。
- **预期收益**：根目录可读性。
- **成本与风险**：删除本地目录不可恢复；需用户确认。
- **与现有计划重叠**：`01-repo-inventory.md` §五 已盘点。
- **优先级初判**：**低**。

### D6. 工具目录体积

- **证据**：`.tools/` 3,069.7 MB / 158,679 文件、`.agents/` 435.6 MB / 40,265 文件、`.venv-docs/` 87.3 MB、`.agent-teams/` 35.4 MB（全部被 `.gitignore` 拦住）。
- **现状与问题**：本地工具缓存与 agent 运行状态都堆在仓库根，备份/拷贝/杀毒扫描都变慢；新人无法判断哪些可删。
- **建议动作**：写一份 `docs/ops` 或 `.tools/README` 说明每个目录的用途与清理方式；把可重建缓存指向仓库外。
- **预期收益**：开发机整洁、减少误删风险。
- **成本与风险**：低。
- **与现有计划重叠**：`01-repo-inventory.md` §五。
- **优先级初判**：**低**。

---

## E. 依赖与供应链

### E1. 审计覆盖随子项目而异

- **证据**：`oa4rust-supply-chain.yml:53-63`（cargo audit + cargo deny bans/licenses/sources）；`laiyipao-ci.yml:353-402`（govulncheck + pnpm audit 基线）；其余依赖树无对应审计：`augmentor/web/package-lock.json`、`auto-checkin/package-lock.json`、`oa4rust/pnpm-lock.yaml`、根 `package-lock.json` / `pnpm-lock.yaml`，以及 Python（`augmentor/requirements*.txt`、`llm-lab/requirements*.txt`）无 pip-audit。
- **现状与问题**：同一仓库两套标准；Python 与三个 npm 树处于“未验证是否有已知漏洞”的状态。
- **建议动作**：新增一个 dependency-audit workflow：npm audit（每个 lock 一份，带基线文件）、pip-audit（加锁后）、复用现有 cargo audit；统一用**基线**而不是“必须 0”。
- **预期收益**：覆盖所有依赖树；基线让新漏洞显形。
- **成本与风险**：需要初始基线；审计结果随上游漂移，必须用基线文件而不是全绿。
- **与现有计划重叠**：`laiyipao/audit-baseline.ini` 是现成范式。
- **优先级初判**：**高**。

### E2. Python 依赖无锁文件，全是区间

- **证据**：`llm-lab/requirements.txt:3-4`（`numpy>=2.5.5`、`pytest>=9.2.0`）、`augmentor/requirements.txt`（全部为 `>=x,<y` 区间）、`augmentor/requirements-dev.txt`（区间）；`git ls-files` 里没有任何 pip 锁文件。CI 中 `warnings-gate.yml:57-58` 每次 `pip install -r llm-lab/requirements.txt`。
- **现状与问题**：每次 CI 解析当天最新版本；上游一个 patch 就能让门禁红/绿；与仓库“动作/工具一律 pin”的明文纪律矛盾（`laiyipao-ci.yml:357-359`）。
- **建议动作**：用 uv / pip-tools 生成 `requirements.lock`（或全部改成 `==`），CI 安装锁文件。
- **预期收益**：可复现；升级变成显式 PR。
- **成本与风险**：需要维护锁文件更新流程（dependabot 支持 pip，但锁文件需要生成器）。
- **与现有计划重叠**：A4、E3。
- **优先级初判**：**高**。

### E3. Dependabot 覆盖面与策略

- **证据**：`.github/dependabot.yml:52-161`：npm（miniapp、根、augmentor/web、auto-checkin、admin、oa4rust）、gomod、cargo、pip；**没有 `github-actions` 生态**。
- **现状与问题**：69 处 SHA pin 永不更新（安全补丁也进不来）；`docs.yml` 的浮动 tag 反而自动更新；根 `/` 指向两份锁文件（见 D2）；没有 group，每周 5 个 PR × 6 个生态会淹没在噪音里。
- **建议动作**：加 `github-actions` 生态（directory `/`）；为每个生态加 groups（如 patch 一组）；先按 D2 清理根依赖。
- **预期收益**：pin 的安全更新可持续；PR 噪音下降。
- **成本与风险**：需要及时关掉装不上的自动 PR（miniapp 已 ignore 一整族，是正确做法）。
- **与现有计划重叠**：A1、D2。
- **优先级初判**：**中高**。

### E4. SPDX 门禁的覆盖面与依赖许可证

- **证据**：`scripts/check-license-headers.mjs:22` 只匹配 `\.(ts|tsx|js|mjs|cjs|go|rs|py)$`；实测 111 个 `.vue` 中 59 个无 SPDX、756 个 `.sh` 中 753 个无 SPDX（多数在 `docs/work`）；`oa4rust-supply-chain.yml:62-63` 的 cargo deny 只覆盖 Rust 许可证。
- **现状与问题**：“license 项在 CI 绿”只说明 8 种扩展名合规；npm/pip/Go 依赖的许可证没有任何门禁。
- **建议动作**：把 `.vue`（以及产品代码里的 `.sh`）纳入，或明确写“只覆盖 X 类源码”；对 npm/pip 加 license-checker / pip-licenses 白名单。
- **预期收益**：许可证合规面完整。
- **成本与风险**：需要初始白名单与例外评审。
- **与现有计划重叠**：B1。
- **优先级初判**：**中**。

### E5. 没有 secret scanning

- **证据**：`.github/workflows` 中无 gitleaks / trufflehog / CodeQL（grep 无命中）；唯一的泄漏守卫是 `laiyipao/server/internal/domain/secrets_leak_test.go`（`AGENTS.md` 的“现有守卫”）。
- **现状与问题**：公开仓库，提交前自检靠人；一个 `.env` 误提交就会进历史。
- **建议动作**：加 gitleaks（PR + push，或 pre-commit），第一次全历史跑一遍建基线。
- **预期收益**：泄漏在合并前被拦。
- **成本与风险**：需要一个 action（pin SHA）+ baseline；误报需要 allowlist。
- **与现有计划重叠**：A1 的 pin 主题。
- **优先级初判**：**高**。

### E6. 发布路径的安全细节

- **证据**：`.github/workflows/ai-platform-cd.yml:131`（`ssh-keyscan -H "${{ secrets.DEPLOY_HOST }}" >> ~/.ssh/known_hosts`）、`:140`（远端命令里 `echo '${{ secrets.GITHUB_TOKEN }}' | docker login ...`）、`:72-88`（build-push 无 SBOM / 签名 / attestation）。
- **现状与问题**：`ssh-keyscan` 是 TOFU，同网段者可冒充主机；token 出现在目标主机的命令行/进程表；镜像不可验证来源。
- **建议动作**：known_hosts 作为 secret 或 pin 主机公钥；`docker login` 在 GitHub runner 侧完成（或远端用受限 registry token）；build-push 加 `provenance: true` / `sbom: true`，必要时 cosign 签名。
- **预期收益**：部署链路可验证。
- **成本与风险**：需要目标主机与 registry 配置调整，属运维改动。
- **与现有计划重叠**：F3。
- **优先级初判**：**中**。

---

## F. 开发者体验与发布

### F1. 缺少协作与治理文件

- **证据**：`git ls-files` 中没有 CONTRIBUTING / CHANGELOG / SECURITY / CODEOWNERS / PR 模板 / issue 模板 / `.editorconfig`（按文件名搜索无命中）；只有 `AGENTS.md` 与各子项目 README。
- **现状与问题**：外部贡献者（或未来的自己）不知道如何提 PR、如何跑门禁、如何报安全问题；`AGENTS.md` 是给 agent 的，不是给人类的。
- **建议动作**：加 CONTRIBUTING.md（一键门禁命令 + 子项目矩阵）、SECURITY.md（漏洞报告渠道）、PR 模板（门禁勾选项）、CHANGELOG（可由 Conventional Commits 生成）。
- **预期收益**：新人上手与发布记录。
- **成本与风险**：文档维护成本低。
- **与现有计划重叠**：F3。
- **优先级初判**：**中**。

### F2. 没有根任务运行器，也没有一键引导

- **证据**：根只有 `package.json`（playwright）；没有 Makefile / justfile / mise.toml / `.tool-versions`（搜索无命中）；上手需要 Rust、Go、Node、pnpm、Python、PostgreSQL、Hugo+Go 七套工具链（`README.md:326-336` 把要求分散在各子项目）。
- **现状与问题**：每个子项目各自的命令、版本、工作目录；CI 与本地命令还不同（CI 用 corepack 的 `pnpm@11.25.0`，本地可能任意版本）。
- **建议动作**：先用根 `package.json` scripts（零新工具）做统一入口（`gate`、`test <project>`）；再考虑 mise.toml 声明工具版本。
- **预期收益**：一条命令跑门禁；与 CI 命令同源。
- **成本与风险**：引入 just/mise 会增加依赖；npm scripts 方案成本最低。
- **与现有计划重叠**：B5（子项目暴露 gate）。
- **优先级初判**：**中**。

### F3. 没有版本/发布策略；唯一的 tag 驱动 CD 从未按设计触发

- **证据**：`git tag` 共 21 个，全部是 `archive/*`（过滤掉 `^archive/` 后为空）；`ai-platform-cd.yml:9-11` 只在 `ai-platform-v*` tag 或手动触发；其余子项目无 tag、无 CHANGELOG。
- **现状与问题**：“tag → 构建/发布/部署”的路径从未走过；版本只存在于镜像 tag（sha/dev），回滚只能靠 sha。
- **建议动作**：定义版本策略（每个子项目 semver + tag 前缀）与 release checklist；从 oa4rust / laiyipao 这类高活跃项目开始。
- **预期收益**：可回滚、可沟通、可归档。
- **成本与风险**：需要团队约定；tag 命名一旦定下难改。
- **与现有计划重叠**：F1、E6。
- **优先级初判**：**中**。

### F4. 文档站本地预览的工具链成本偏高

- **证据**：`docs/README.md:22-29`（需 Hugo >= 0.172 Extended + Go >= 1.27.4；Windows 上有文件锁/权限问题，建议在临时目录构建）；`docs/site/go.mod:3-5`（go 1.27.4、oink v1.9.0）；`.tools/docsbuild`、`.tools/hcache` 是本地缓存目录。
- **现状与问题**：改一行文档要装两套工具；OINK 是 Hugo Module，离线不可构建；Windows 的锁问题没有脚本化 workaround。
- **建议动作**：提供 `docs/site` 的容器化构建（或脚本封装“临时目录构建”），并让本地脚本与 `docs.yml:40,46` 使用同一 Hugo/Go 版本。
- **预期收益**：降低文档贡献门槛。
- **成本与风险**：容器需要网络拉 OINK。
- **与现有计划重叠**：C1、C3。
- **优先级初判**：**低**。

---

## Top 5 推荐

| # | 机会 | 为什么先做 | 起步动作（一个 PR 内） |
|---|---|---|---|
| 1 | **A2 + A3**：PR 内部分流 + 抽 composite | 同时解决“每 PR 18 个 job”和“599 行重复”，是所有其他 CI 改动的地基 | 先抽 postgres+migrate composite；再加 `changes` job 与聚合 `gate` |
| 2 | **B1 + B4**：把 6 项生成物门禁并入 CI + 给门禁加自测 | 门禁“绿”必须能证明它拦得住；否则 19 项只是文档 | 先接 6 项无依赖检查；再给 rust/vite/python pattern 加注入式测试 |
| 3 | **D3 + D1**：.gitignore 反选策略 + docs/work 保留策略 | 体积与“空转门禁”的根因都在这里 | 先停止新增截图；再把 scripts 目录改为“只忽略产物” |
| 4 | **E1 + E2**：统一依赖审计 + Python 锁 | 供应链覆盖从 2 个生态扩到全部，且可复现 | 先用基线接入 npm audit / pip-audit；再生成 Python 锁 |
| 5 | **A1 + E5**：docs.yml 钉 SHA + secret scanning | 高权限发布路径与公开仓库的最低安全线，成本最低 | 6 处 pin + dependabot github-actions；gitleaks 基线一次 |

---

## 三个“别做”的方向

1. **别用 `paths:` 过滤给 PR 减负。** required check 与 paths 互斥，仓库已经踩过（`laiyipao-ci.yml:8-20`）。要减负就用 workflow 内部的 `changes` job + 聚合 gate（A2）。
2. **别把 `docs/work` 一刀切清理或全量迁 Git LFS。** 它是审计证据，不可重建；先定保留策略（保留报告、外置截图）并取得用户同意（D1/C4）。
3. **别继续扩张 `check-warnings.mjs` 的检查项或 `.gitignore` 的 negation 白名单。** 现有 19 项里 6 项没有 CI、7 个脚本漏了 negation；先补覆盖与自测，否则只是在扩大"看起来有门禁"的面积（B1/B4/D3）。

---

## 补充核验与深化（attempt 5）

> 本节是 attempt 5 的独立补充，不改上文。先对上文关键论断做只读抽查（pass/fail 均给证据），再深挖「CI 瘦身 + 门禁补齐」的可执行方案。
> 抽查方法：`git ls-files` / `Get-Content | Select-String` / `git tag` / `git branch -a` / 文件体积逐文件求和；未改源码、未清理仓库。
> 时长数字均为**推断**（按 timeout 上限与 job 结构估算，未在 CI 上实测），标注为「推断」。

### 一、关键论断抽查（14 条：13 pass / 1 fail）

| # | 上文论断（位置） | 判定 | 证据 |
|---|---|---|---|
| 1 | 每个 PR 无条件跑约 18 个 job（A2） | **PASS（量级）** | PR 实际触发：`oa4rust-ci` 10（11 job 减 `if: workflow_dispatch` 的 `shared-coverage`，`oa4rust-ci.yml:544-545`）+ `laiyipao-ci` 4 + `auto-checkin-ci` 1 + `warnings-gate` 1 + `oa4rust-supply-chain` 的 `pinned-rustsec` 1（`:21` `if: != schedule`）+ `oa4rust-web` 1（仅前端变更）= 17~18；文档 PR 因 `oa4rust-ci.yml:8-11` 的 PR 无 paths 同样全触发。「18」成立，精确值随 dispatch-only job 计入与否在 17–19 间。 |
| 2 | postgres service 重复 6 份（A3） | **PASS** | `.github/workflows/oa4rust-ci.yml` 的 `image: postgres@sha256:f1c3…` 命中 6 次：`:87, :170, :252, :301, :360, :553`。 |
| 3 | Rust `1.98.1` 硬编码 7 处（A3） | **PASS** | `toolchain: 1.98.1` 配置 7 处：`:45, :107, :190, :269, :318, :378, :570`；`Select-String '1\.98\.1'` 共 15 处（另 8 处是注释）。`oa4rust/backend/rust-toolchain.toml` 存在但 CI 未读它。 |
| 4 | `Cache cargo registry` 7 份（A3） | **PASS** | step name 7 处：`:54, :113, :196, :272, :321, :381, :573`；grep 命中 10（另 3 处 `:51/:108/:194` 是注释）。 |
| 5 | 19 项 check-warnings，CI 只跑 5 项（B1） | **PASS** | `warnings-gate.yml:67` = `--only rust-lints,llm-lab,llm-lab-tests,augmentor-web,license`；`scripts/check-warnings.mjs:194-359` 定义 19 项，`:363-365` 的 `--list` 可复现。 |
| 6 | 6 项生成物一致性检查无 CI（B1） | **PASS** | 对 `admin-config-drift` / `script-paths` / `r7-readonly-cross-check` / `openapi-paths` / `generated-tests` / `generated-artifacts` 逐一 grep `.github/workflows/*.yml`，**全部 0 命中**。 |
| 7 | README:71「13 通过」vs README:135「19 项」（B2） | **PASS** | `README.md:71`「编译告警门禁 **13 通过 / 0 失败 / 0 跳过**」；`:135`「19 项检查清单」；`:139-159` 表列 19 行。自相矛盾成立。 |
| 8 | 已跟踪 326.1 MB / `.git` 481.6 MB（D1） | **PASS（微差）** | 逐文件求和 tracked = 341,165,884 B = **325.4 MB**（8561 文件）；`.git` = 504,981,079 B = **481.6 MB**。tracked 比草稿少 0.7 MB，属统计口径/时点差；`.git` 精确吻合。 |
| 9 | `docs/work/laiyipao` 228.7 MB（D1） | **PASS** | tracked 求和 239,795,614 B = **228.7 MB**（3970 文件，其中 `audits/` 3754）；全目录（含未跟踪）229.6 MB。 |
| 10 | dependabot 无 `github-actions` 生态（E3） | **PASS** | `.github/dependabot.yml` 的 `package-ecosystem` 仅 npm（`:56,:129`）/ gomod（`:141`）/ cargo（`:148`）/ pip（`:155`），无 `github-actions`。 |
| 11 | 无 secret scanning（E5） | **PASS** | workflows grep `gitleaks\|trufflehog\|codeql\|secret.scan\|zizmor` **0 命中**；唯一守卫是 `laiyipao/server/internal/domain/secrets_leak_test.go`（`AGENTS.md` 已载）。 |
| 12 | `docs.yml` 未钉 SHA（A1） | **PASS** | 6 处 `uses` 全为浮动 tag：`:33 @v4`、`:38 @v6`、`:44 @v3`、`:77 @v5`、`:78 @v3`、`:91 @v4`；其余 workflow 均为 40 位 SHA（全仓 `uses` 统计 69 pinned / 6 float，6 处全在此文件）。 |
| 13 | gh-pages 与 mkdocs 残留（C1） | **PASS（行数微差）** | `git branch -a` 有 `gh-pages` 与 `remotes/origin/gh-pages`；`mkdocs.yml` 实测 141 行（草稿写 147，微差）、`requirements-docs.txt:2-3` = `mkdocs==1.6.1` / `mkdocs-material==9.8.2`；`docs/README.md:3` 明说 Hugo/OINK「替代原先的 MkDocs Material 发布流程」；workflows 无任何 mkdocs 步骤。 |
| 14 | 「Apply migrations 4 份」（A3） | **FAIL → 应更正为 5 份** | 上文 A3 写「4 份（`:121, :204, :329, :386`）」，实测 `Select-String 'Apply migrations'` 命中 5 处：`oa4rust-ci.yml:121, :204, :329, :386, **:583**`。漏算的是 `shared-coverage` job（`:583`）。不影响 A3 结论方向，但数字需修正。 |

抽查结论：**13 pass / 1 fail**。唯一失准是 A3 的 migration 份数（4→5），另两处（tracked 体积、mkdocs 行数）为口径/时点微差，不改变任何机会的优先级判断。上文整体可信，可直接作为决策底稿。

### 二、深挖：CI 瘦身 + 门禁补齐

#### 2.1 哪些 job 怎么改（列 job 名）

`oa4rust-ci.yml` 的 11 个 job 按「触发时机」分三层，而不是继续让每个 PR 全跑：

| 层 | job 名 | 改动 |
|---|---|---|
| PR 快层（每次 PR） | `quality`、`openapi-guard`、`fi002-column-scan`、`column-nullability-scan`、`limit-scan` | 把 4 个秒级静态 job（`openapi-guard` / `fi002-column-scan` / `column-nullability-scan` / `limit-scan`）**合并为一个 `static-gates` job**：都只需 Python + 源码、不需要 PG、不需要 Rust 编译产物，合并省 4 次 runner 启动 + checkout + setup（每次约 30–60s，推断）。 |
| 慢层（进 merge queue 才跑） | `integration-tests`(90min)、`security-regression`(45min)、`seeded-route-scan`(45min)、`startup-smoke`(30min) | 这 4 个各起 PG、各跑不同 `cargo test` 目标，**不建议合并**（合并会串行化 90+45+45+30min）。改为只在 merge queue / main push 跑（见 2.2 两条路径）。 |
| 手动/nightly | `unit-tests`(60min)、`shared-coverage`(40min，已 `if: workflow_dispatch`) | `unit-tests` 改为 main push + nightly；PR 快层用 `quality` 的 clippy（已是 `cargo check` 超集）兜类型面。 |

两个配套改动：

- **workflow 内 `changes` job + 聚合 gate**（推荐路径 A，不改 required 语义）：保留 `pull_request` 无 paths（`oa4rust-ci.yml:8-9` 的纪律），新增 `changes` job 用 `dorny/paths-filter`（**pin SHA**）产出 `backend` / `frontend` / `docs` 三个输出；重型 job 加 `needs: changes` + `if: needs.changes.outputs.backend == 'true'`；把 branch protection 的 required check 统一指向一个 `if: always()` 的聚合 `gate` job，它汇总各 job 结论——这样不触发的 job 不会让 PR 永远 `Expected-waiting`。必须给「paths 命中必跑」写一条自测（与 `laiyipao-ci.yml:176-185` 的注入式失败守卫同范式）。
- **merge queue**（路径 B，需团队接受串行合并）：开启 repo merge queue，把 4 个慢 job 设为 required；普通 PR 只跑快层，入队时才跑慢层。**注意 merge queue 不减 job 总数，只把慢 job 从「每个 PR」移到「每次入队」**，收益在吞吐而非单次时长；单人/小团队可能不值得吞吐损失，故列为备选而非首选。

对其它 workflow：`ai-platform-ci.yml:12-18` 与 `oa4rust-web.yml:6-26` 已有 paths 过滤（augmentor/**、oa4rust 前端），保留；`laiyipao-ci.yml` 的 4 job（server/admin/miniapp/dependency-audit）可用同样的 `changes` job 按目录分流；`auto-checkin-ci.yml` 便宜（1~2min），无需改。

#### 2.2 重复 postgres service 怎么抽：reusable workflow，不是 composite action

**关键约束**：GitHub 的 `services:` 是 **job 级**配置，`using: composite` 的 action **不能声明 `services:`**——所以「抽一个 composite 包 postgres」是走不通的。正确拆分：

- **带 PG 的 5 个 job → reusable workflow**：新建 `.github/workflows/_rust-pg-job.yml`，`on: workflow_call`，inputs 为 `test_command` / `timeout` / `needs_coverage`。在其中**声明一次** `services: postgres`（digest / env / ports / health options 单点维护）、checkout、dtolnay toolchain、sccache、cache registry、`Apply migrations`。`oa4rust-ci.yml` 的 `unit-tests` / `integration-tests` / `security-regression` / `seeded-route-scan` / `startup-smoke` / `shared-coverage` 改为 `uses: ./.github/workflows/_rust-pg-job.yml` + `secrets: inherit` + 各自 `test_command`。**一处改 digest，6 处生效**。
- **无 PG 的 job（如 `quality`）→ composite action**：新建 `.github/actions/rust-setup/action.yml`，封装 dtolnay toolchain（**不传 `toolchain:` 参数，让它自动读 `oa4rust/backend/rust-toolchain.toml`**，一举消除 A3 的 7 处硬编码）+ sccache + cache registry。
- YAML anchor 跨 job 在 GitHub Actions 解析器里**不支持**，不要再走「用 anchor 去重 services」的路。

风险：reusable workflow 的 caller 不能直接用 `secrets` 上下文（要 `secrets: inherit`）；job 级 `env`（`RUSTC_WRAPPER` / `SCCACHE_GHA_ENABLED` / `DATABASE_DIALECT`）需在 template 内重声明。改完必须跑一轮全量 + 故意注入一个失败用例确认门禁仍红。

#### 2.3 19 项 check-warnings 怎么在 CI 全覆盖（时间预算）

**不要把 19 项塞进一个 job 全跑**——其中 8 项是重编译项（`rust`=clippy 30min、`desktop`/`mobile`/`admin`/`miniapp`/`augmentor-web` 前端 build、`go`、`auto-checkin`），塞进去等于把各子项目 CI 再做一遍。正确做法是「分层全覆盖，19/19 有主」：

- **warnings-gate 扩展到 11 项非重编译项**（当前 5 + 新增 6）：3 个静态守卫（`rust-lints` 已有 + `admin-config-drift` + `script-paths`）+ 2 个 Python 编译（`augmentor` + `llm-lab`，当前只跑了 `llm-lab`）+ `license` + `llm-lab-tests`（已有）+ 4 个生成物一致性（`r7-readonly-cross-check`、`openapi-paths`、`generated-tests`、`generated-artifacts`）。
- **8 项重编译项留在各自 workflow**，判据同源化：让子项目的 gate 命令从 `scripts/check-warnings.mjs` 的 `CHECKS[]` 派生（例如 `node scripts/check-warnings.mjs --only rust`），消除草稿 B5 指出的「两套真值面必然漂移」。
- **时间预算（推断）**：`generated-tests` 最慢（91 个产物逐字节比对，脚本 timeout 5min），`r7`/`openapi-paths`/`generated-artifacts` 各 2min；check-warnings.mjs 有并发池（`:480` 默认 4，当前 warnings-gate 无宿主注入），实测墙钟约 **6–8 分钟**。warnings-gate 现 `timeout-minutes: 15`（`warnings-gate.yml:39`）够用，无需上调；若接入后逼近上限再提到 20。前置：`setup-python 3.12`（`:51-55`）已具备；需确认 4 个生成物脚本的 Python 依赖是否在 `oa4rust/backend` 侧额外要求（`script-paths` 项本身会校验脚本已入库）。

#### 2.4 6 项生成物检查的具体接线

6 项全是 custom 或 Python 脚本、**不依赖 Rust 编译产物**，接 `warnings-gate.yml:67` 一行即可：

```
node scripts/check-warnings.mjs --only rust-lints,admin-config-drift,script-paths,llm-lab,llm-lab-tests,augmentor-web,license,r7-readonly-cross-check,openapi-paths,generated-tests,generated-artifacts
```

接线注意：① `admin-config-drift` 读 `laiyipao/server/internal/service/service.go` 与两个 `.vue`，`script-paths` 会 `git ls-files --error-unmatch` 每个引用脚本（`check-warnings.mjs:151-177`）——干净克隆上若漏入库会直接 FAIL，这正是要的效果；② `r7-readonly-cross-check` / `openapi-paths` / `generated-tests` / `generated-artifacts` 的 cwd 均为 `oa4rust/backend`，checkout 全量即可；③ 这 4 项此前从未进 CI，首次接入可能暴露真实漂移，建议先本地 `node scripts/check-warnings.mjs --only <6 项>` 跑一遍建基线，再进 PR 门禁，避免第一次就把主干卡红。

#### 2.5 secret scanning：GitHub 原生 + gitleaks 双线，分工明确

- **先确认 GitHub 原生 secret scanning 已开**：本仓库是公开仓库（`AGENTS.md`「推到公开远端（GitHub 可见）」），GitHub 对 public repo **默认免费启用** secret scanning 与 push protection。这是零成本第一道线，优先去 Settings → Security 核实开启状态，不要重复造轮子。局限：只认已知 provider 模式；自定义规则（secret scanning custom patterns）属 GHAS 付费功能。
- **再加 gitleaks 作第二道线**：本仓库有自定义泄漏判据（`AGENTS.md` 的「私钥路径 + `root@<IP>`」、`secrets_leak_test.go`），正是 gitleaks 自定义规则的用武之地。做法：加一个 gitleaks job（PR + push，**pin SHA**），规则复用 `secrets_leak_test.go` 的判据；第一次全历史扫建 `gitleaks.baseline.json`，之后用 baseline 增量拦新增；误报走 allowlist。可选 pre-commit hook 让开发者在提交前自扫。
- **不建议只靠 GitHub 原生**：它覆盖不了本仓库自定义的 IP/路径模式；**也不建议只靠 gitleaks**：它是第三方 action，需持续维护 baseline 与误报。两者互补。

#### 2.6 CI 时长预期（推断，按 timeout 上限与 job 结构估算）

| 场景 | 现状（推断） | 优化后（推断） | 节省来源 |
|---|---|---|---|
| 文档 / 单子项目 PR | 20–40min（17 个 job 全触发，墙钟由 `integration-tests` 90min / `unit-tests` 60min timeout 主导） | **2–8min**（`changes` job 过滤 + 聚合 gate，只跑 warnings-gate + 对应子项目快项） | 少跑 job，非单 job 提速 |
| oa4rust/backend 真变更 PR | 20–40min | **10–15min**（4 静态 job 合并省 runner 启动；慢 job 仍在快层则不变，走 merge queue 才真正降到快层） | 合并 job + merge queue 分流 |
| warnings-gate 单 job | ~1min（5 项） | **6–8min**（11 项，含 4 生成物检查） | **这是「补齐门禁」的必要代价，不是节省**——时长上升换来 19/19 覆盖 |

一句话：**真正的时长节省来自「少跑 job」（`changes` 过滤，把文档 PR 从 20–40min 降到 2–8min）和 merge queue 分流，而非合并 job 本身；扩展 warnings-gate 到 11 项会让该 job 从 ~1min 升到 ~6–8min，这是可接受的覆盖代价。**

### 三、给决策者的一句话

先做「`changes` job + 聚合 gate + reusable workflow 抽 PG + 6 项生成物进 warnings-gate + 原生 secret scanning 核实 + gitleaks」这一组（都不改业务代码、不删历史）；merge queue 与 `docs/work` 体积治理另开议题、需团队拍板。上文 Top 5 的顺序不变，本节只是把它们落到 job 名与行数级别。
