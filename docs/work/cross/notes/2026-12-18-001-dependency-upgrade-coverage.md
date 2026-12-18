# 依赖升级自动化覆盖矩阵（dependabot × paths filter × 门禁）

- 日期：2026-12-18
- 来源：`docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md` P2-3
- 判据：每条结论都带 `文件:行号`；行号以本文件写作时的 `git` 工作树为准。写作时 `.github/workflows/{oa4rust-ci,oa4rust-web,supplychain-security}.yml` 有其它成员的未提交改动，行号按当时工作树取值（并发编辑可能让它们漂移）。
- 不凭印象：锁文件清单来自 `git ls-files`，paths filter 原文来自 workflow 文件的 `filters: |` 块。

## 结论摘要

1. Dependabot 已覆盖 5 类生态、11 个目录；唯一真实的**生态覆盖缺口**是文档站的 Go module（`docs/site/go.mod`），已补（`dependabot.yml:151-155`）。
2. `warnings-gate` 的 paths filter 漏了三棵输入树：`laiyipao/server/**`、`laiyipao/admin/**`（`admin-config-drift` 的输入）与 `docs/**`（`docs-integrity` 的输入），已补（`warnings-gate.yml:67-76`）。
3. 发现但**本轮未修**的两条（需要改 workflow 步骤而不是 paths filter，且本机无法运行 Actions 验证）：npm-audit 的目录集合小于它的 paths filter 覆盖面；Go 依赖没有漏洞扫描。详见 §4。

## 1. Dependabot 覆盖面（`.github/dependabot.yml`）

| ecosystem | directory | schedule | 分组 | ignore | PR 上限 | 行号依据 |
|---|---|---|---|---|---|---|
| npm | `/laiyipao/miniapp` | weekly | 无 | 有（vite/vitest、20 个 `@dcloudio/*`、`@vitejs/plugin-vue`、pinia、vue 家族） | 5 | `:56-68`（schedule `:58-59`、上限 `:60`、ignore `:61-126`） |
| npm | `/`、`/augmentor/web`、`/auto-checkin`、`/laiyipao/admin`、`/oa4rust` | weekly | 无 | 无 | 5 | `:129-138`（directories `:130-135`、schedule `:136-137`、上限 `:138`） |
| gomod | `/laiyipao/server` | weekly | 无 | 无 | 5 | `:141-145` |
| gomod | `/docs/site` | weekly | 无 | 无 | 5 | `:151-155`（**本轮新增**） |
| cargo | `/oa4rust/backend` | weekly | 无 | 无 | 5 | `:158-162` |
| pip | `/augmentor`、`/llm-lab` | weekly | 无 | 无 | 5 | `:165-171` |
| github-actions | `/` | weekly | `action-updates`（`patterns: ["*"]`） | 无 | 5 | `:174-182` |

锁文件清单（`git ls-files`）与覆盖对照：

| 锁文件 | 被本配置覆盖？ | 依据 |
|---|---|---|
| `pnpm-lock.yaml`（根） | 是（npm 生态按 lockfile 识别目录，仓库自己的口径见 `dependabot.yml:44-49` 与 `:130-135`） | `:129-138` |
| `oa4rust/pnpm-lock.yaml` | 是 | `:130-135` |
| `laiyipao/admin/pnpm-lock.yaml` | 是 | `:130-135` |
| `laiyipao/miniapp/pnpm-lock.yaml` | 是（但依赖被 ignore 钉死，见 `:61-126`） | `:56-68` |
| `augmentor/web/package-lock.json` | 是 | `:130-135` |
| `auto-checkin/package-lock.json` | 是 | `:130-135` |
| `laiyipao/server/go.sum` | 是 | `:141-145` |
| `docs/site/go.sum` | **此前否，本轮补上** | `:151-155` |
| `oa4rust/backend/Cargo.lock` | 是 | `:158-162` |
| `augmentor/requirements*.txt`、`llm-lab/requirements*.txt`、`llm-lab/pyproject.toml` | 是 | `:165-171` |
| `augmentor/requirements.lock.json` | 否（不是 Dependabot 的 pip 清单形态） | 见 §4 G6 |

`docs/site/go.mod` 的真实性：`module github.com/annsshadow/fakeToys/docs` + `require github.com/pgsty/oink v1.9.0`，且 `docs/site/hugo.yaml` 的 `module.imports` 指向同一个模块 —— 它是文档站构建的真实依赖树，不是残留文件。

## 2. PR 触发矩阵（只改一个锁文件时）

前提：大部分 workflow 的 **trigger 层没有 paths 过滤**（`oa4rust-ci.yml:2-18`、`laiyipao-ci.yml:23-28`、`ai-platform-ci.yml:9-14`、`llm-lab-ci.yml:16-19`、`oa4rust-web.yml:3-8`、`oa4rust-supply-chain.yml:3-10`、`supplychain-security.yml:3-10`、`warnings-gate.yml:23-25`、`auto-checkin-ci.yml:15-20`），真正决定「跑不跑」的是各 workflow 里 `dorny/paths-filter` 的 `filters:` 块。唯一的例外是 `docs.yml`：只有 push 到 main 且 `docs/**` 才跑（`docs.yml:7-17`），PR 永不触发。

| 只改这个文件 | 会跑（依据） | 不会跑（依据） |
|---|---|---|
| `oa4rust/backend/Cargo.lock` | `oa4rust-ci` 的 backend job（PR 无过滤 `oa4rust-ci.yml:10-11` + backend 过滤器 `:49-50`）；`oa4rust-supply-chain`（`oa4rust-supply-chain.yml:35-38` + `:41-42`）；`warnings-gate`（`warnings-gate.yml:60`）；`supplychain-security` 的常驻 job `python-lock-consistency`/`sbom`（`:199-208`、`:210-263`） | `oa4rust-web`（`oa4rust-web.yml:35-36` 的 `!oa4rust/backend/**`）；`laiyipao-ci` 三个 job（过滤器 `laiyipao-ci.yml:53-68` 无命中的无关路径）；`docs.yml`（PR 不触发） |
| 根 `pnpm-lock.yaml` | `supplychain-security` 的 npm-audit（`supplychain-security.yml:55` + `:140-141`）；常驻的 `python-lock-consistency`/`sbom`（`:199-208`、`:210-263`） | `laiyipao-ci`（`laiyipao-ci.yml:53-68` 没有根 pnpm-lock）；`oa4rust-web`（`oa4rust-web.yml:35-43` 只列 `oa4rust/pnpm-lock.yaml`）；`warnings-gate`（`warnings-gate.yml:53-76`） |
| `oa4rust/pnpm-lock.yaml` | `oa4rust-web`（`oa4rust-web.yml:39`）；`supplychain-security` 的 npm-audit（`supplychain-security.yml:57`）；常驻 job 同上 | `oa4rust-ci` 的 backend job；`warnings-gate`（`warnings-gate.yml:53-76`） |
| `laiyipao/admin/pnpm-lock.yaml` | `laiyipao-ci` 的 frontend job（`laiyipao-ci.yml:61-63` + `:183-184`/`:248-249`）；`supplychain-security` 的 npm-audit（`supplychain-security.yml:57` + `:140-141`，**但审计目录不含 laiyipao/admin**，见 §3）；常驻 job | `warnings-gate`（补后命中，见 §4 G2；补前不命中） |
| `laiyipao/miniapp/pnpm-lock.yaml` | `laiyipao-ci` 的 frontend job（`laiyipao-ci.yml:61-63`）；`supplychain-security` 的 npm-audit（`:57`，**不审 miniapp**）；常驻 job | `oa4rust-web`、`oa4rust-ci` backend |
| `augmentor/web/package-lock.json` | `ai-platform-ci` 的 frontend job（`ai-platform-ci.yml:44-46` + `:174-175`）；`supplychain-security` 的 npm-audit（`:58` + `:153-156` 真的审 augmentor/web） | `laiyipao-ci` |
| `auto-checkin/package-lock.json` | `auto-checkin-ci`（`auto-checkin-ci.yml:46-48` + `:51-52`）；`supplychain-security` 的 npm-audit（`:58`，**不审 auto-checkin**） | `laiyipao-ci` |
| `laiyipao/server/go.sum` | `laiyipao-ci` 的 backend job（`laiyipao-ci.yml:58-60` + `:81-82`）；`supplychain-security` 的常驻 sbom（`scripts/security-baseline-tools.py:338` 读它） | 没有任何漏洞审计：`supplychain-security.yml:38-67` 里没有 Go 过滤器，也没有 govulncheck |
| `docs/site/go.sum` | 无。`docs.yml` 只在 push main 且 `docs/**` 时跑（`docs.yml:7-17`）；SBOM 输入不含它（`scripts/security-baseline-tools.py:336-343`） | 所有 PR 门禁 |
| `augmentor/requirements*.txt` | `ai-platform-ci` backend + docker（`ai-platform-ci.yml:40-43`、`:47-51`）；`supplychain-security` 的 pip-audit（`:61` + `:164-166`）；常驻 `python-lock-consistency`（`:199-208`） | `laiyipao-ci`、`oa4rust-ci` |
| `augmentor/requirements.lock.json` | `supplychain-security` 的 pip-audit + 常驻 lock-check（`:62`、`:165-166`、`:199-208`） | `ai-platform-ci` 的 docker job（`requirements*.txt` 才匹配，`:49`） |

## 3. 供应链门禁实际审什么（不是「filter 命中 = 已审」）

- npm-audit 的审计目录是**硬编码**的：`for dir in . oa4rust augmentor/web`（`supplychain-security.yml:153`）与 `for dir in . oa4rust`（`:158`）。而 npm 过滤器匹配 `**/pnpm-lock.yaml`、`**/package-lock.json`（`:57-58`）—— 也就是说 `laiyipao/admin`、`laiyipao/miniapp`、`auto-checkin` 的锁变化会**触发**这个 job，却**不被审**。
- pip-audit 只审 `augmentor/requirements.txt`（`supplychain-security.yml:185`）。
- SBOM 的输入集合（`scripts/security-baseline-tools.py:336-343`，Python 部分 `:447-453`）：`oa4rust/backend/Cargo.lock`、`laiyipao/server/go.sum`、根/oa4rust/laiyipao-admin 三份 `pnpm-lock.yaml`、`augmentor/requirements.lock.json`。**不含** `docs/site/go.sum`、`laiyipao/miniapp/pnpm-lock.yaml`、`auto-checkin/package-lock.json`、`llm-lab/requirements*.txt`。
- 结论：`sbom` job 是**常驻**的（`supplychain-security.yml:210-263`，无 needs/if），它保证「入库的 sbom.cdx.json == 由锁文件生成的件」（`:227-234`），所以它覆盖的锁文件一旦变化、而 sbom 没重生成，PR 必红。**不在输入集合里的锁文件没有这层保护**。

## 4. 真实缺口与处置

| id | 缺口 | 证据 | 处置 |
|---|---|---|---|
| G1 | 文档站 Go module 不在 Dependabot 覆盖里 | `docs/site/go.mod` 有 `require github.com/pgsty/oink v1.9.0`；旧配置只有 `/laiyipao/server`（`dependabot.yml` 旧 141-145） | **已修**：`dependabot.yml:151-155` |
| G2 | `warnings-gate` 的 filter 漏掉它守护的输入树 | `admin-config-drift` 读 `laiyipao/server/internal/service/*.go`、`laiyipao/server/internal/httpapi/handlers_admin.go`、`laiyipao/admin/src/views/{EconomyView,ContentView}.vue`（`scripts/check-warnings.mjs:94`、`:104`、`:126`、`:129`），而 filter 只有 `llm-lab/**`、`augmentor/web/**`、`oa4rust/backend/**`、`scripts/**`、自身（旧 `warnings-gate.yml:52-66`） | **已修**：`warnings-gate.yml:67-76`（加 `laiyipao/server/**`、`laiyipao/admin/**`、`docs/**`） |
| G3 | npm 过滤器命中但审计目录不含对应依赖树 | `supplychain-security.yml:57-58` vs `:153-162` | **未修**：要改审计循环（workflow 步骤），不是 paths filter；本机无法运行 Actions 验证 `pnpm audit` 在这些目录是否可用。建议单独一轮。 |
| G4 | Go 依赖没有漏洞扫描（只有 SBOM 一致性） | `supplychain-security.yml:38-67` 无 Go 过滤器；无 govulncheck | **未修**：要新增工具与步骤，超出本任务范围。 |
| G5 | SBOM 输入不含 4 棵依赖树 | `scripts/security-baseline-tools.py:336-343` | **未修**：`scripts/` 不在本任务范围；对应 roadmap P1-5。 |
| G6 | `requirements.lock.json` 不是 Dependabot 能识别的 pip 清单 | `dependabot.yml:165-171` 指向目录；锁由 `scripts/generate-python-lock.py` 生成 | **不适用**：锁一致性由 `supplychain-security.yml:177` 与 `:199-208` 押住 —— 升级 PR 必须同时重生成锁，否则 CI 红。这是合并策略的一部分，不是缺口。 |

## 5. 合并策略（只写仓库内可证据的部分）

- Dependabot PR 上限一律 5（`dependabot.yml:60`、`:138`、`:145`、`:155`、`:162`、`:171`、`:178`）；只有 GitHub Actions 做了分组（`:179-182`），其余每个依赖一个 PR。
- 门禁 job 的设计前提：带 paths 过滤的 workflow **不能**设为 required check（`warnings-gate.yml:12`、`:19-20`；`oa4rust-ci.yml:8-9`），所以门禁都被写成 always-on 的 gate job（`warnings-gate.yml:163-211`、`supplychain-security.yml:265-327`），由 gate 内部读 needs 判定，而不是靠 GitHub 的 required check 短路。
- 分支保护 / required checks 本身是 GitHub 仓库设置，不在工作树里，本文件不做断言。

## 6. 检查过但不需要改

| 项 | 理由 |
|---|---|
| pnpm 归在 `npm` 生态 | 仓库自己的口径：`dependabot.yml:44-49` 按 lockfile 分目录，`:130-135` 直接列 pnpm 工作区。 |
| `laiyipao/server/go.sum` | 已在 `dependabot.yml:141-145` 覆盖。 |
| `Cargo.lock` | `oa4rust-supply-chain.yml:35-38` + 常驻 SBOM（`scripts/security-baseline-tools.py:337`）双覆盖。 |
| 根 `pnpm-lock.yaml` | npm-audit（`supplychain-security.yml:55`）与 SBOM（`:340`）都覆盖。 |
| `docs.yml` 没有 PR 触发 | 它是部署 workflow（push main + `docs/**`，`docs.yml:7-17`），删掉/增加 PR 触发会改变部署语义；属于产品决定，不在依赖矩阵里。 |
| `oa4rust-ci.yml` 的 PR 不设 paths 过滤 | 注释写明是 required check 的要求（`oa4rust-ci.yml:8-9`），不是遗漏。 |
| `admin-config-drift` 已在 `--only` 列表 | `warnings-gate.yml:132`（T275 接线；行号在本轮 filter 改动后）。G2 修的是「它何时被触发」，不是「它是否接线」。 |

## 7. 复现

```bash
# 锁文件全集
git ls-files | grep -E '(package-lock\.json|pnpm-lock\.yaml|go\.sum|Cargo\.lock|requirements.*\.txt|requirements\.lock\.json|pyproject\.toml)$'
# 每个 workflow 的 paths-filter 原文（带行号）
grep -n -A 40 'filters: |' .github/workflows/*.yml
# 结构门禁
python scripts/ci-workflow-gate.py
python scripts/ci-workflow-gate.py --self-test
```


