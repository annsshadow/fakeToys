# 门禁矩阵普查：孤儿门禁（本地能跑、CI 静默不跑）

- 日期：2026-12-18
- 任务：t237（背景 t236 只接了 4 个 oa4rust 生成物门禁）
- 范围：`scripts/check-warnings.mjs` 的 CHECKS、根 `scripts/` 下全部脚本、`scripts/tests/*.test.mjs`、`.github/workflows/*.yml`、`scripts/workflow-gate-contract.yml`、`scripts/security-supplychain-contract.yml`，以及各子项目 workflow 里实际调用的 lint/typecheck/audit 命令。
- 不改：`oa4rust/backend/`、`laiyipao/`、`augmentor/` 源码（本文件只读它们作为证据）。

## 方法

1. 从 `scripts/check-warnings.mjs` 抽出 20 个 CHECKS 条目（id + cmd/custom）。
2. 对根 `scripts/` 下每个文件，在全仓（`.github/`、`scripts/`、`docs/`、各子项目 workflow）里找调用点。
3. 对照 `.github/workflows/*.yml`：workflow 级 `paths:`、job 级 `if:`、`--only` 白名单、`continue-on-error`、`|| true`、job 内部的 paths-filter。
4. 每个门禁回答三问：(a) 调用点；(b) CI 上是否真会跑；(c) 有没有注入自测。
5. 判据：**有脚本但无调用点**，或**有调用点但被 `--only`/`paths`/`if` 静默跳过**，或**红了也不影响结果**（`continue-on-error`/`|| true`），都算孤儿/半孤儿。

## 结论摘要

- 新增接线 3 项：`check-warnings --only script-paths`、`node --test scripts/tests/check-warnings-only.test.mjs`、`python scripts/ci-workflow-gate.py --self-test`（warnings-gate）；另接 `pnpm sfx:check`（laiyipao-ci miniapp job）。
- **T275 后续接线 2 项**：`admin-config-drift` 加入 warnings-gate `--only`（实测 PASS）；`r7-readonly-cross-check` 的 CHECKS 命令前置 `--self-test`。
- ~~发现一项本地即红、但 CI 从不跑的门禁：`admin-config-drift`~~ → T275 时该检查已修复并实测 PASS，已接进 `--only`。
- `continue-on-error` 只有 1 处（llm-lab `torch-observe`），是明确记录在案的观察轨；`|| true` 共 11 处，全部逐条定性为「非门禁绕过」或「失败由后续真实门禁接管」（见 §6）。

## §1 check-warnings CHECKS 矩阵（20 项）

`warnings-gate.yml` 的 `--only` 白名单是关键：**CHECKS 里有、`--only` 里没有 = 本地能跑、CI 永远不跑**。

| id | 命令/判据 | CI 调用点 | 真跑？ | 注入自测 |
|---|---|---|---|---|
| rust-lints | 全部 crate 继承 `[lints] workspace=true` | warnings-gate:119 `--only` | 是（paths 命中时） | 否；等价硬门：oa4rust-ci:101 `clippy -D warnings` |
| admin-config-drift | admin 枚举副本 vs 服务端白名单 | warnings-gate:122 `--only`（T275） | 是（paths 命中时） | 否；T275 接线时实测 PASS |
| script-paths | CHECKS 引用的本地脚本存在且被 git 跟踪 | 无 → **本轮接进 warnings-gate:119** | 是（接线后） | 否（本身是静态守卫） |
| rust | `cargo clippy --workspace --all-targets` | oa4rust-ci:101（等价命令，更严 `-D warnings`） | 是 | 否（`-D warnings` 让告警必红） |
| desktop | `pnpm build`（oa4rust） | oa4rust-web:101 | 是 | 否（构建失败即红） |
| mobile | `build:h5 && build:mp-weixin` | oa4rust-web:106、:111 | 是 | 否 |
| go | `go build ./... && go vet && gofmt -l` | laiyipao-ci:124（vet）、:137（gofmt），同 job 内构建/测试 | 是 | 否 |
| admin | `npm run build`（laiyipao/admin） | laiyipao-ci:228 | 是 | 否（type-check 有注入守卫 :207-217） |
| miniapp | `npm run build:h5` | laiyipao-ci:322 | 是 | 否（type-check 注入守卫 :289-300） |
| auto-checkin | `tsc --noEmit && npm test` | auto-checkin-ci:70、:75 | 是 | 否（另有 ratchet :83） |
| augmentor-web | `npm run build && npm run lint` | warnings-gate:119 | 是 | 否 |
| augmentor | `compileall -W error::SyntaxWarning` | ai-platform-ci:110 | 是 | 否 |
| llm-lab | `compileall -W error::SyntaxWarning` | warnings-gate:119 | 是 | 否 |
| llm-lab-tests | `pytest -q` | warnings-gate:119 | 是（CI 装 pytest；`requires` 守门） | 否（llm-lab-ci 另有 skip 基线 gate） |
| r7-readonly-cross-check | `python scripts/cross_check_r7_readonly.py` | warnings-gate:135（t236） | 是 | **是（T275：CHECKS 命令前置 `--self-test`）** |
| license | 全仓源码 SPDX 头 | warnings-gate:119 | 是 | 否 |
| openapi-paths | OpenAPI 产物与路由源码一致 | warnings-gate:132（t236） | 是 | 否（脚本自身 regen diff） |
| generated-tests | `tests_generated.rs` 与生成器逐字一致 | warnings-gate:132（t236） | 是 | 否 |
| generated-artifacts | MCP 路由表等产物一致 | warnings-gate:132（t236） | 是，但 **HEAD 上可能红**（t236 已注明：本机绿是靠工作树里另一成员的 parity 重生成） | 否 |
| docs-integrity | 文档里的路径/互链真实存在 | warnings-gate:119 + :147 `node --test docs-integrity.test.mjs` | 是 | **是**（注入死路径必须红） |

## §2 根 `scripts/` 矩阵（17 个文件）

| 脚本 | 是什么 | 调用点 | 处置 |
|---|---|---|---|
| `add-license-headers.sh` | 批量补 SPDX 头的**修复器** | 无 | 不接线（不是门禁） |
| `assert-no-warnings.sh` | 构建日志 0 告警断言 | ai-platform-ci:217；laiyipao-ci:229、:323；oa4rust-web:98/102/107/112 | 已接线 |
| `check-docs-integrity.mjs` | 文档路径/互链 | CHECKS `docs-integrity` → warnings-gate:119 | 已接线 |
| `check-license-headers.mjs` | SPDX 头 | CHECKS `license` → warnings-gate:119 | 已接线 |
| `check-slo.mjs` | 玩家链路 SLO 基线守卫 | **无**（仅文档引用） | 不接线：需要 playertest 产出的结果 JSON，CI 没有该输入；本地按需跑 |
| `check-warnings.mjs` | 门禁总入口 | warnings-gate:119、:132 | 已接线 |
| `ci-gate-body.py` | 生成 gate `run:` 块的**代码生成器** | 无 | 不接线（不是门禁） |
| `ci-workflow-gate.py` | 全部 workflow 的结构契约 + 注入自测 | 仅被 `scripts/tests/supplychain-contract.test.mjs` 引用，而该测试从未进 CI ⇒ **CI 上等于孤儿** | **本轮接线**：warnings-gate 直接跑 `--self-test` |
| `ci-yaml-check.py` | 12 行 YAML 解析辅助 | 无 | 不接线：`ci-workflow-gate.py` 已用 PyYAML 解析全部 workflow，纯冗余 |
| `generate-python-lock.py` | 生成 `requirements.lock.json` | 无（只被错误文案引用） | 不接线（生成器） |
| `multi-instance-check.mjs` | 多副本就绪矩阵 | 无 | 不接线：需真实 PG + 两个 API 实例 |
| `rust-env.sh` | 本地 Rust 环境变量 | 无 | 不接线（本地环境助手） |
| `security-baseline-tools.py` | gitleaks/pip-audit/lock 基线 | supplychain-security:131、:177、:191、:208、:219 | 已接线 |
| `seed_java.py` | 数据播种 | 无 | 不接线（工具） |
| `trace-pull.mjs` | 按 trace id 拉日志 | 无 | 不接线（排障工具） |
| `workflow-gate-contract.yml` | 契约数据 | ci-workflow-gate.py | 已消费 |
| `security-supplychain-contract.yml` | 契约数据 | ci-workflow-gate.py | 已消费 |

## §3 `scripts/tests/` 矩阵（3 个）

| 测试 | 守卫什么 | 调用点 | 处置 |
|---|---|---|---|
| `docs-integrity.test.mjs` | docs-integrity 门禁会红 | warnings-gate:147 | 已接线 |
| `check-warnings-only.test.mjs` | `--only` 参数校验（未知项点名、缺参、`--list`） | **无** | **本轮接线**：warnings-gate |
| `supplychain-contract.test.mjs` | supplychain workflow 结构 + gitleaks/pip-audit 基线 + 注入式 gate | **无** | 不接线（理由见 §9） |

## §4 子项目门禁命令（gate 形态）

| 子项目 | 命令 | CI 调用点 | 备注 |
|---|---|---|---|
| laiyipao/miniapp | `type-check` | laiyipao-ci:271 | 配**注入守卫** :289-300（故意写类型错误，必须失败） |
| laiyipao/miniapp | `type-check:test` | laiyipao-ci:312 | |
| laiyipao/miniapp | `test` / `test:coverage` | laiyipao-ci:314 / :318 | 覆盖率阈值在 vitest.config（ratchet） |
| laiyipao/miniapp | `a11y:check` | **无独立步骤** | 不接线：`src/styles/c12A11yGate.e2e.test.ts` 已子进程真跑门禁并做负向注入，由 `test` 覆盖 |
| laiyipao/miniapp | `sfx:check` | **无** | **本轮接线**：laiyipao-ci:318（本地 `音效已是最新（8 个）`） |
| laiyipao/miniapp | `size:check` | 无（2026-11-14 平台调整后移除，:324-327 有说明） | 不接线：判据是已不存在的 mp-weixin 产物 |
| laiyipao/admin | `type-check`、`test:coverage`、`build`、`size:check` | laiyipao-ci:206、:222、:228、:239 | type-check 也有注入守卫 :207-217 |
| laiyipao/server | `go test` + 覆盖率闸门 + 反漂移守卫 | laiyipao-ci:148-172（`coverage-gate.mjs` + 其自测 `coverage-gate.test.mjs` :165） | 门禁与「守卫的守卫」都在 CI |
| laiyipao/server | 进程存活窗口检查 / 静态窗口守卫 | laiyipao-ci:172 / :178 | 有手工破坏实验记录，无自动注入 |
| laiyipao/server | npm audit 闸门 + 其自测 | laiyipao-ci:423-436 / :437-440 | `audit-gate.cjs` + `audit-gate.test.cjs` |
| oa4rust | `test`、`test:coverage`、`test:mobile`、`test:mobile:coverage`、`typecheck`、`gen-api-tests`、desktop/mobile 构建 | oa4rust-web:74-111 | |
| oa4rust | `lint` / `lint:check` | **无** | 不接线：oa4rust-web:95 明确「不再作为 CI 门禁」 |
| oa4rust | `format:check` | **无** | 不接线：纯风格门禁，且与上一条同口径 |
| oa4rust | `test:e2e` / `test:e2e:list`（Playwright） | **无** | 不接线：需要浏览器与后端环境 |
| augmentor/web | `build`、`lint`、`format:check` | warnings-gate:119、ai-platform-ci:202 | |
| auto-checkin | `tsc`、`npm test`、`test:ratchet` | auto-checkin-ci:70、:75、:83 | |
| llm-lab | pytest + skip 基线 gate | llm-lab-ci（pytest 解析 gate） | torch 轨见 §6 |

## §5 工作流结构门禁与契约数据

| 门禁 | 调用点 | 真跑？ | 注入自测 |
|---|---|---|---|
| workflow gate 契约（11 个 workflow 的 gate/needs/always_on/gated/pair/optional 分类） | `ci-workflow-gate.py` ← 本轮接线到 warnings-gate | 是 | **是**（`--self-test`：把每个 workflow 自己的 gate Python body 注入 needs 结果真执行，断言 paths 命中时 skipped 必红）。**always 注入**：contract 登记了 `always_on` 的 workflow 会再注一次「always_on 成员全 skipped」，要求 gate 必须判红——删掉 gate body 里的 always_on 断言会被这一条抓到（实测把 `warnings-gate.yml` 的 `if name in always_on and state == "skipped"` 改成 `if False and ...`，`--self-test` 立即 exit 1 并点名该 workflow） |
| supplychain-security 的 `gitleaks`/`npm`/`pip` paths-filter | supplychain-security:26-60 | 是（按过滤器） | 由 gate 的 matched 注入覆盖（same gate） |
| `docs.yml` 的 `paths: docs/**` | docs.yml:10 | 只在文档变更时 | workflow 级 paths 与 required check 互斥 —— docs.yml 未设 required，可接受 |
| `oa4rust-ci.yml` 的 push `paths` | oa4rust-ci:5 | 仅 push；PR 无 paths | 见 :10 注释 |
| `ci-yaml-check.py` | 无 | 否 | 否 |
| `ci-gate-body.py` | 无 | 否 | 否 |

## §6 `continue-on-error` / `|| true` 逐条定性

| 位置 | 内容 | 定性 |
|---|---|---|
| llm-lab-ci:111 | job `torch-observe` `continue-on-error: true` | **有意的观察轨**：torch 版本漂移不阻断主干，契约里登记为 gated 但非 required。不是门禁绕过；代价是 torch 真坏了也只黄不红 |
| ai-platform-ci:142、:145、:148 | pytest 摘要里的 grep | **非门禁**：仅把失败行格式化成 `::error::` 注解；步骤最终 `exit $rc`（:151）保留 pytest 退出码 |
| ai-platform-ci:157 | `coverage report ... \|\| true` | **非门禁**：`if: always()` 的摘要步骤；覆盖率门槛在 pytest 的 `--cov-fail-under` |
| ai-platform-ci:287 | `docker logs ai-ci \|\| true` | **非门禁**：失败现场取证 |
| ai-platform-ci:292 | `docker rm -f ai-ci \|\| true` | **非门禁**：清理 |
| laiyipao-ci:430 | `pnpm audit --json > audit.json \|\| true` | **不是绕过**：`|| true` 只为拿到 JSON；真正的门禁是 :431 的 `audit-gate.cjs check-counts` + `exit $fail`，并有守卫的守卫 :437 |
| oa4rust-ci:431 | `trap 'kill ... \|\| true' EXIT` | **非门禁**：清理 |
| oa4rust-ci:458 | `curl ... \|\| true` 取状态码 | **不是绕过**：非 200 立即 `exit 1`（:459-462） |
| supplychain-security:186 | pip-audit 产出报告 `\|\| true` | **不是绕过**：报告缺失即 `exit 1`（:187-190），随后 `pip-audit-guard` 判定 |
| add-license-headers.sh:52 | `chmod --reference ... \|\| true` | **非门禁**：修复器保留权限 |
| assert-no-warnings.sh:29 | grep 管道 `\|\| true` | **不是绕过**：无告警时 grep 退出 1 是期望值；有告警则 :30-36 报错退出 1 |

## §7 孤儿门禁清单与处置

| # | 门禁 | 判据 | 当前本地 | 为什么没进 CI | 处置 |
|---|---|---|---|---|---|
| 1 | `admin-config-drift`（CHECKS） | admin 枚举副本 ≠ 服务端白名单 | 绿（T275 实测 PASS） | 从未进 `--only` | **T275 已接线**（warnings-gate:122） |
| 2 | `script-paths`（CHECKS） | CHECKS 引用的脚本不存在/未跟踪 | 绿 | 从未进 `--only` | **已接线**（warnings-gate:119 + `scripts/**` 路径） |
| 3 | `ci-workflow-gate.py`（根 scripts） | 全部 workflow 结构契约 + 注入自测 | 绿（0.4s） | 只被一个从未进 CI 的测试引用 | **已接线**（warnings-gate:143，含 PyYAML 安装） |
| 4 | `check-warnings-only.test.mjs` | `--only` 参数回归 | 绿（0.5s） | 从未被调用 | **已接线**（warnings-gate:136） |
| 5 | `supplychain-contract.test.mjs` | 基线语义 + gate 注入 | 绿（14/14，1.6s） | 从未被调用 | **不接线**：guard 部分已被 #3 全量覆盖；基线自测与 supplychain-security 的生产门禁重复；接线要额外装 PyYAML 并依赖 `.gitleaks-report.json`/`pip-audit-baseline.json` |
| 6 | `ci-yaml-check.py` | YAML 可解析 | 可跑 | 无调用点 | **不接线**：#3 已用 PyYAML 解析全部 workflow |
| 7 | `check-slo.mjs` | SLO 预算/漂移/错误率 | 需输入 | 无调用点 | **不接线**：需 playertest 结果 JSON |
| 8 | `multi-instance-check.mjs` | 多副本六项矩阵 | 需 PG + 双实例 | 无调用点 | **不接线** |
| 9 | `sfx:check`（miniapp） | 音效生成物逐字节 | 绿 | 无调用点 | **已接线**（laiyipao-ci:318） |
| 10 | `oa4rust lint` / `format:check` / `test:e2e` | 见 §4 | 未跑 | 有意/缺环境 | **不接线**（理由见 §4） |
| 11 | `r7-readonly-cross-check --self-test` | 注入 UPDATE 必红 | 绿（0.1s） | CHECKS 只跑裸命令 | **T275 已接线**：CHECKS cmd 前置 `--self-test`（warnings-gate:135 的 step 内自动生效） |
| 12 | `test_security_baseline_tools.py`（scripts/tests） | SBOM 组件口径、`sbom-diff` 退出码等语义回归 | 绿（6 passed，1.8s） | 没有任何 workflow 或脚本调用它 | **T306 已接线**：warnings-gate 的 `cheap-gates` job 新步骤 `python -m pytest scripts/tests/test_security_baseline_tools.py -q`（并显式 `pip install pytest`）；`ci-workflow-gate.py` 新增孤儿测试断言（scripts/tests 下每个测试必须被 workflow 的 `run:` 调用或登记理由）防止它再变成孤儿 |

## §8 本轮接线改动与验证

### 改动

`warnings-gate.yml`：
1. paths-filter：`scripts/check-warnings.mjs` + `scripts/tests/docs-integrity.test.mjs` → `scripts/**`（新增的门禁步骤、被引用的脚本、测试都在其下）。
2. 安装步骤：`python -m pip install --quiet -r llm-lab/requirements.txt pyyaml`（`ci-workflow-gate.py` 需要 PyYAML）。
3. `--only` 增加 `script-paths`。
4. 新步骤 `check-warnings --only argument handling` → `node --test scripts/tests/check-warnings-only.test.mjs`。
5. 新步骤 `Workflow gate structural contract (all workflows)` → `python scripts/ci-workflow-gate.py --self-test`。

`laiyipao-ci.yml`：
6. miniapp job 新步骤 `Generated SFX assets must match the generator` → `pnpm sfx:check`。

T275（后续接线）：
7. `warnings-gate.yml` 的 `--only` 再增加 `admin-config-drift`（实测 PASS）。
8. `scripts/check-warnings.mjs` 的 `r7-readonly-cross-check` cmd 改为
   `python scripts/cross_check_r7_readonly.py --self-test && python scripts/cross_check_r7_readonly.py`。
   两处接线的「拆掉后能否被发现」实测：`ci-workflow-gate.py`、其 `--self-test`、
   `check-warnings-only.test.mjs` 在当前结构下都发现不了（留给 P0-3 的结构门禁）。

### 本地等价验证（全部真跑）

| 命令 | 结果 |
|---|---|
| `python scripts/ci-workflow-gate.py` | exit 0 · `workflow gate OK: 11 workflow(s) checked` |
| `python scripts/ci-workflow-gate.py --self-test` | exit 0 · `workflow gate OK: 11 workflow(s) checked`（输出里的 `::error::workflow gate failed: ...` 是**注入分支的预期打印**，不是失败） |
| `node --test scripts/tests/supplychain-contract.test.mjs` | exit 0 · tests 14 / pass 14 / fail 0 |
| `node --test scripts/tests/check-warnings-only.test.mjs` | exit 0 · tests 4 / pass 4 / fail 0 |
| `node scripts/check-warnings.mjs --only script-paths` | exit 0 · `各项引用的本地脚本存在且已入库（防空转） … PASS` |
| `pnpm sfx:check`（laiyipao/miniapp） | exit 0 · `音效已是最新（8 个）` |

（`--only` 的完整步骤还包含 clippy / Vite / pytest 等长尾，本机不具备全部工具链，只对新增的 `script-paths` 单项做了真跑；其余项未改动。）

## §9 不接线清单与理由汇总

- **admin-config-drift**：T275 已接线（实测 PASS）；此前本地红时修复落在 laiyipao/admin。
- **supplychain-contract.test.mjs**：结构契约已被 `ci-workflow-gate.py --self-test` 全量覆盖；基线自测与 supplychain-security.yml 的线上门禁重复；接线需额外依赖与基线文件。
- **ci-yaml-check.py / ci-gate-body.py / generate-python-lock.py / seed_java.py / add-license-headers.sh / rust-env.sh / trace-pull.mjs**：工具/生成器/修复器，不是门禁。
- **check-slo.mjs / multi-instance-check.mjs**：需要外部输入（压测结果 / 真实 PG + 双实例），CI 无可复现环境。
- **oa4rust lint / format:check / test:e2e**：lint 已被仓库明确排除出 CI 门禁；format 是风格项；e2e 需浏览器与后端环境。

## §10 后续（2026-12-18 t276）：孤儿判据已可执行

人工矩阵里最容易腐烂的部分（「有脚本、CI 不跑」）已落成 `scripts/ci-workflow-gate.py` 的断言：

- **判据**：`scripts/check-warnings.mjs` 的 CHECKS 每个 id 必须满足其一：出现在某个 workflow 的 `--only` 白名单；或在脚本内 `UNWIRED_CHECKS` 登记表里带**非空理由**。两条都不满足 → exit 1 并点名。
- **防腐烂**：登记表条目若已不在 CHECKS 中 → 同样 exit 1（与 `field_inventory` 的 exemptions 同一思路）。
- **注入自检**（`--self-test`）：三种坏形态（未登记 id / 登记但理由为空 / 登记表腐尸）必须红并点名；正向形态不得误报。把判据改成恒绿时，自检本身会失败（已实测：`::error::注入自检未红/未点名…`）。
- **当前覆盖**：20 个 CHECKS id，12 个由 `--only` 覆盖，8 个登记为「不在 check-warnings 接线」并写明等价 CI 命令（rust→oa4rust-ci clippy `-D warnings`、desktop/mobile→oa4rust-web 构建、go/admin/miniapp→laiyipao-ci、auto-checkin→auto-checkin-ci、augmentor→ai-platform-ci compileall）。
- **仍保留人工矩阵的部分**：根 `scripts/` 的「是否接线 / 是否有注入自测」、子项目门禁命令清单、`continue-on-error` / `|| true` 的逐条定性。这些不是「CHECKS id 覆盖」能表达的，变更时仍以本文档为准更新。

## 限制

- 矩阵基于 workflow 与脚本的静态阅读 + 本地真跑，没有在 GitHub Runner 上实跑整条 warnings-gate（缺 rustfmt/clippy/全部 npm 依赖等）。
- 子项目 `package.json` 只枚举了 gate 形态的命令；`dev`/`build:app` 这类非门禁脚本未逐条列入。
- `generated-artifacts` 在当前 HEAD 可能红（t236 已记录），本任务未改它的 timeout 或口径。
