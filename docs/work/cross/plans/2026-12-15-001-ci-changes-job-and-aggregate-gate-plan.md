# D3 CI 减负实施计划：workflow 内 `changes` job + 聚合 `gate`

> 决策来源：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:187-190`（D3 推荐路径 A）、`:217`（风险行）。
> 本文是**实施前置 plan**，不改任何 workflow、不提交、不切分支；所有 YAML 为可直接粘贴的目标片段。
> 用户已拍板 **D3 = (A)**，不开 merge queue（路径 B 见 `09-roadmap-final.md:189-190`，本文不展开）。

---

## 0. 硬约束与铁律（先读，违反即死锁）

1. **带 `paths:` 过滤的 workflow 永远不能是 required check**：未触发时 required check 显示 `Expected — waiting for status to be reported`，PR 永远合不了。仓库已踩过并专门修过——`oa4rust-ci.yml:8-9` 注释「required checks 必须对每个 PR 都存在」、`laiyipao-ci.yml:8-20` 长注释同款、`auto-checkin-ci.yml:10-12`、`docs/work/cross/ops/2026-11-08-005-optimization-1000-oa4rust-laiyipao.md:324`（contract-gate 因 PR `paths` 死锁，`1af11b427` 去掉过滤才解）。
2. 因此方案必须是：**触发器保持无 `paths`** + **workflow 内部 `changes` job** + **重型 job 用 `needs: changes` / `if:`** + **永远存在的聚合 `gate` job（`if: always()`）**。`06-platform-opportunities.md:431` 明确此路径。
3. **聚合 gate 不能跨 workflow `needs`**：GitHub 的 `needs` 只在单个 workflow 内生效，无法用一个 gate 观察其他 workflow 的 job。因此本文主方案是「**每个含被过滤 job 的 workflow 各加一个 gate**」（oa4rust-ci、laiyipao-ci），而非全仓一个 gate。warnings-gate 本身是单 job、无 paths、不 skipped，保持原 context 即可。
4. pin SHA：全仓惯例见 `warnings-gate.yml:41`（`actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683`）、`:44`（`actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020`）。新增第三方 action 必须 pin 完整 SHA，不得用浮动 tag。
5. 队长实测的 required 清单（**直接引用，作为基线**）：
   ```
   ruleset 24845982 laiyipaoCIRuleset（active，ref_name.include=["~DEFAULT_BRANCH"]）
     9 个：Server build, vet & test (PostgreSQL) / Miniapp type-check, test & build
           Admin type-check, test & build / quality / fi002-column-scan / openapi-guard
           test / Dependency vulnerability gate / warnings-gate
   ruleset 22504571 protect-main（active）
     1 个：security-regression
   两 ruleset bypass_actors 均 [{"actor_id":5,"actor_type":"RepositoryRole","bypass_mode":"always"}]（role 5 = admin）
   ```
   **待确认**：队长文字称「9 个」，但逐项列出仅数出 8 个名称；且 `openapi-guard test` 与代码中 job id `openapi-guard`（`oa4rust-ci.yml:448`，无 `name:` 字段）是否同一 context 存疑。实施第 ① 步必须到 Settings→Rules 逐条核对 exact context 名（大小写/空格敏感），以 Settings 实际值为准。

---

## 1. 逐 workflow job 清单：哪些可加条件、哪些必须无条件跑

来源：对 `.github/workflows/*.yml` 逐个 `grep -n '^  [a-z].*:'`（job id）+ `name:` 字段实读。9 个文件如下。

| # | workflow 文件 | job（行号） | 触发与 paths 现状 | 可加 `if:`/`needs: changes`？ | 本计划动作 |
|---|---|---|---|---|---|
| 1 | `.github/workflows/oa4rust-ci.yml` | `quality`:25 / `unit-tests`:72 / `integration-tests`:158 / `security-regression`:239 / `seeded-route-scan`:288 / `startup-smoke`:347 / `openapi-guard`:448 / `fi002-column-scan`:473 / `column-nullability-scan`:493 / `limit-scan`:525 / `shared-coverage`:544 | push 带 paths（`:3-7`），**PR 无 paths**（`:8-11`），dispatch。**11 job**。 | **quality / openapi-guard / fi002-column-scan 是 required → 无条件跑，不加 `if:`**。重型 `integration-tests`/`seeded-route-scan`/`startup-smoke`/`unit-tests`/`shared-coverage` 加 `needs: changes` + `if: backend`。`column-nullability-scan`/`limit-scan` 属静态快层（见 `06-platform-opportunities.md:425`）可保持无条件（秒级，加了 gate 收益小反而增加 skipped 判定面）。`security-regression` 是 protect-main 的 required，**无条件跑**。 | 加 `changes` job + 重型 job `if:` + 聚合 `gate`（§3）。 |
| 2 | `.github/workflows/laiyipao-ci.yml` | `server`:47 / `admin`:152 / `miniapp`:215 / `dependency-audit`:331 | push+pull_request **均无 paths**（`:23-28`；`:8-20` 铁律注释）。**4 job，全部 required**。 | 4 个都是 required → 若分流必须靠 gate 把 skipped 折算成 success。加 `changes` job，`server` 挂 backend、`admin`/`miniapp` 挂 frontend、`dependency-audit` 无条件（依赖审计便宜且应每次跑，见 `06-platform-opportunities.md:434`）。 | 加 `changes` job + 3 个 job `if:` + 聚合 `gate`。 |
| 3 | `.github/workflows/warnings-gate.yml` | `warnings-gate`:37（`name: warnings-gate` 在 `:21`） | push+pull_request 无 paths（`:23-25`；`:19-20` 铁律注释）。**单 job**。 | 不加 `if:`——单 job 无分流对象，保持 required context 原样。 | 不动；仅作为 required 收敛后的保留 context。 |
| 4 | `.github/workflows/oa4rust-web.yml` | `frontend-qa`:38 | push/pull_request 均**已有 paths**（`:6-15`、`:18-27`，`oa4rust/**` 排除 backend + 前端配置 + 自身），dispatch。 | 已 paths 过滤但**非 required**，无死锁风险；保持现状（`:431` 明确保留）。 | 不动。 |
| 5 | `.github/workflows/ai-platform-ci.yml` | `backend-test`:33 / `frontend-build`:147 / `docker-build`:202 | push/pull_request 均已有 paths（`:9-20`，`augmentor/**` + 自身），dispatch。非 required。 | 已有 paths，保留（`:434`）。 | 不动。 |
| 6 | `.github/workflows/auto-checkin-ci.yml` | `test`:30 | 无 paths（`:15-20`，`:10-12` 注释「不带 paths，约 1~2min，刻意全跑」）。非 required。 | 便宜（1~2min），保持无条件（`:434`）。 | 不动。 |
| 7 | `.github/workflows/oa4rust-supply-chain.yml` | `pinned-rustsec`:20（`if: != schedule`）/ `floating-rustsec`:65（`if: == schedule \|\| dispatch`） | PR+push+schedule+dispatch 无 paths（`:3-10`）。`pinned-rustsec` 是 required（`:21`）。 | 已有 job 级 `if:` 但按 event 而非 paths，且 `pinned-rustsec` 在 PR 恒跑（`:21 != schedule`），保持。 | 不动（属 t17 供应链硬化范围）。 |
| 8 | `.github/workflows/docs.yml` | `build`:29 / `deploy`:82（`needs: build`） | 仅 push main + paths（`:7-17`）+ dispatch，**无 PR 触发**。 | 非 required，且 `deploy needs build`，保持现状。注：`:33` 用浮动 `actions/checkout@v4`，与 pin 惯例不符——归 t17 处理，本文不动。 | 不动。 |
| 9 | `.github/workflows/ai-platform-cd.yml` | `publish-image`:35 / `deploy`:98（`needs: publish-image` + vars gate）/ `release-notes`:170（`needs: publish-image`） | 仅 push tags + dispatch（`:8-12`）。非 required。 | tag 触发、有依赖链，与 PR 门禁无关。 | 不动。 |

**小结**：真正需要动的是 **#1 oa4rust-ci.yml** 和 **#2 laiyipao-ci.yml** 两个 workflow；其余 7 个保持现状（原因逐条见上表）。这与 `06-platform-opportunities.md:425-434` 的 job 分层结论一致。

---

## 2. `changes` job 的输出定义与 filters YAML

### 2.1 完整 YAML（可直接粘贴到 oa4rust-ci.yml 的 `jobs:` 之后）

```yaml
  # 判定本次 PR 触及哪些区域；触发器和 required check 都不带 paths，
  # 这里只做 workflow 内部分流。filters 的 paths 依据见下方说明。
  changes:
    runs-on: ubuntu-24.04
    outputs:
      backend:  ${{ steps.filter.outputs.backend }}
      frontend: ${{ steps.filter.outputs.frontend }}
      mobile:   ${{ steps.filter.outputs.mobile }}
      docs:     ${{ steps.filter.outputs.docs }}
      ci:       ${{ steps.filter.outputs.ci }}
    steps:
      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - uses: dorny/paths-filter@de90cc6fb38fc0963ad72b210f1f284cd68cea36 # v3.0.2
        id: filter
        with:
          filters: |
            backend:
              - 'oa4rust/backend/**'
            frontend:
              - 'oa4rust/frontend/**'
              - 'oa4rust/package.json'
              - 'oa4rust/pnpm-lock.yaml'
              - 'oa4rust/vite.config.*'
            mobile:
              - 'oa4rust/mobile/**'
            docs:
              - 'docs/**'
              - 'README.md'
            ci:
              - '.github/workflows/**'
              - 'scripts/**'
```

laiyipao-ci.yml 加同名 `changes` job，filters 改成：

```yaml
          filters: |
            backend:
              - 'laiyipao/server/**'
              - 'laiyipao/deploy/**'
            frontend:
              - 'laiyipao/admin/**'
              - 'laiyipao/miniapp/**'
            docs:
              - 'docs/**'
            ci:
              - '.github/workflows/**'
              - 'scripts/**'
```

### 2.2 每个分组的 paths 依据

| 分组 | 依据 |
|---|---|
| `backend` | `oa4rust-ci.yml:5` push paths 已有 `oa4rust/backend/**`；`laiyipao-ci.yml:47-151` server job 的 `working-directory` 为 `laiyipao/server`。 |
| `frontend` | `oa4rust-web.yml:6-15` 已把 `oa4rust/frontend/**` + `oa4rust/package.json` + lockfile 定为前端触发面；laiyipao 侧 `admin`:153 / `miniapp`:216 两个 job 的 working-directory 对应 `laiyipao/admin` / `laiyipao/miniapp`。 |
| `mobile` | `oa4rust-web.yml` 的 `oa4rust/**` 覆盖 mobile；`oa4rust-web.yml:69-75` 有独立 mobile 测试/覆盖门禁。 |
| `docs` | `docs.yml:10-16` 的 docs paths；`06-platform-opportunities.md:186` 给出 `docs/**` 规模（work 4182 文件）——文档 PR 应只跑快层。 |
| `ci` | workflow 自身或 `scripts/**` 改动必须触发全部门禁（防止改了门禁脚本却跳过门禁）。 |

**pin SHA 复核步骤**（实施前必做，写入 PR 描述）：
```
gh api repos/dorny/paths-filter/git/ref/tags/v3.0.2 --jq .object.sha
```
确认输出与 `de90cc6fb38fc0963ad72b210f1f284cd68cea36` 一致再粘贴；若不一致以 `gh api` 实查值为准（该 SHA 来自 tag v3.0.2 的 web 检索，尚未在本仓库验证，标**待确认**）。

### 2.3 重型 job 的接线范式

以 oa4rust-ci 的 `integration-tests` 为例（其余 `seeded-route-scan`/`startup-smoke`/`unit-tests`/`shared-coverage` 同构）：

```yaml
  integration-tests:
    needs: changes
    if: needs.changes.outputs.backend == 'true'
    runs-on: ubuntu-24.04
    # ...原有 body 完全不动
```

laiyipao-ci 的 `server` job：`needs: changes` + `if: needs.changes.outputs.backend == 'true'`；`admin`/`miniapp` 挂 `frontend`；`dependency-audit` 保持无条件。

---

## 3. 聚合 `gate` job 完整 YAML（关键：skipped ≠ 失败）

### 3.1 oa4rust-ci.yml 的 gate

```yaml
  # 聚合 gate：永远存在（if: always），把「因 paths 未命中而 skipped」折算成通过；
  # 只有真 failure/cancelled、或 backend 变更却漏跑重型 job 才让门禁红。
  # required check 指向本 job（name: oa4rust CI gate），不指向单个重型 job。
  gate:
    name: oa4rust CI gate
    if: always()
    needs:
      - changes
      - quality
      - unit-tests
      - integration-tests
      - security-regression
      - seeded-route-scan
      - startup-smoke
      - openapi-guard
      - fi002-column-scan
      - column-nullability-scan
      - limit-scan
      - shared-coverage
    runs-on: ubuntu-24.04
    steps:
      - name: Decide gate result
        env:
          NEEDS_JSON: ${{ toJSON(needs) }}
          BACKEND_CHANGED: ${{ needs.changes.outputs.backend }}
        run: |
          set -euo pipefail
          python3 - "$NEEDS_JSON" "$BACKEND_CHANGED" <<'PY'
          import json, sys
          results = json.loads(sys.argv[1])
          backend_changed = sys.argv[2] == "true"

          # 无条件门禁：任何情况下都不允许 skipped
          always_on = ["changes", "quality", "security-regression",
                       "openapi-guard", "fi002-column-scan"]
          # backend 变更时必须跑的重型 job
          backend_gated = ["unit-tests", "integration-tests",
                           "seeded-route-scan", "startup-smoke", "shared-coverage"]

          failures = []
          for name, payload in results.items():
              state = payload["result"]
              if state in ("failure", "cancelled"):
                  failures.append(f"{name}={state}")
              if name in always_on and state == "skipped":
                  failures.append(f"{name} 被跳过（核心门禁不允许 skipped）")
              if backend_changed and name in backend_gated and state == "skipped":
                  failures.append(f"{name} 在 backend 变更时被跳过")

          if failures:
              print("::error::oa4rust CI gate 未通过：" + "；".join(failures))
              sys.exit(1)
          print("oa4rust CI gate 通过")
          PY
```

### 3.2 laiyipao-ci.yml 的 gate

```yaml
  gate:
    name: laiyipao CI gate
    if: always()
    needs: [changes, server, admin, miniapp, dependency-audit]
    runs-on: ubuntu-24.04
    steps:
      - name: Decide gate result
        env:
          NEEDS_JSON: ${{ toJSON(needs) }}
          BACKEND_CHANGED: ${{ needs.changes.outputs.backend }}
          FRONTEND_CHANGED: ${{ needs.changes.outputs.frontend }}
        run: |
          set -euo pipefail
          python3 - "$NEEDS_JSON" "$BACKEND_CHANGED" "$FRONTEND_CHANGED" <<'PY'
          import json, sys
          results = json.loads(sys.argv[1])
          backend_changed = sys.argv[2] == "true"
          frontend_changed = sys.argv[3] == "true"

          always_on = ["changes", "dependency-audit"]
          gated = {"server": backend_changed,
                   "admin": frontend_changed,
                   "miniapp": frontend_changed}

          failures = []
          for name, payload in results.items():
              state = payload["result"]
              if state in ("failure", "cancelled"):
                  failures.append(f"{name}={state}")
              if name in always_on and state == "skipped":
                  failures.append(f"{name} 被跳过（核心门禁不允许 skipped）")
              if name in gated and gated[name] and state == "skipped":
                  failures.append(f"{name} 在其 paths 命中时被跳过")

          if failures:
              print("::error::laiyipao CI gate 未通过：" + "；".join(failures))
              sys.exit(1)
          print("laiyipao CI gate 通过")
          PY
```

### 3.3 判定规则说明（为什么 skipped 不算失败、又不会被漏放）

- `needs.<job>.result` 只有五种：`success` / `failure` / `cancelled` / `skipped`（job 因 `if:` 未命中）/ 无（前置失败）。gate 用 `if: always()` 保证即使前置 job 失败自己仍运行。
- **skipped 折算为通过**：只判 `failure`/`cancelled` 为红；`skipped` 不进 failures——否则未触发的 job 会让 gate 恒红，回到死锁。
- **防漏放**：对「核心门禁」(always_on) 与「paths 命中却 skipped」(gated) 两类单独断言 skipped 非法。这样 `if:` 写错导致真变更跳过时 gate 会红，而不是静默放过——直接落实 `09-roadmap-final.md:217` 的兜底要求。
- 由于 `needs` 的 job 未跑完时 gate 不会启动（`if: always()` 仍会等所有 needs 结束），不存在竞态。

---

## 4. required 列表变更方案（含必须手动的 GitHub Settings 步骤）

### 4.1 context 映射

| 原 required context（来自 Settings 实测，见 §0.5） | 来源 workflow | 新 context | 变化 |
|---|---|---|---|
| `Server build, vet & test (PostgreSQL)` | laiyipao-ci.yml:48 | `laiyipao CI gate` | 收敛 |
| `Miniapp type-check, test & build` | laiyipao-ci.yml:216 | `laiyipao CI gate` | 收敛 |
| `Admin type-check, test & build` | laiyipao-ci.yml:153 | `laiyipao CI gate` | 收敛 |
| `Dependency vulnerability gate` | laiyipao-ci.yml:332 | `laiyipao CI gate` | 收敛 |
| `quality` | oa4rust-ci.yml:25 | `oa4rust CI gate` | 收敛 |
| `fi002-column-scan` | oa4rust-ci.yml:473 | `oa4rust CI gate` | 收敛 |
| `openapi-guard test`（context 名**待确认**） | oa4rust-ci.yml:448 | `oa4rust CI gate` | 收敛 |
| `warnings-gate` | warnings-gate.yml:21 | `warnings-gate`（不变） | 保留 |
| — | — | `oa4rust CI gate`（新增） | 新增 |
| `security-regression`（protect-main 独立 rule） | oa4rust-ci.yml:239 | `security-regression`（不变） | 保留：它在另一个 ruleset，且保持无条件跑 |

收敛后 required 从 **10 个**（9+1）变为 **4 个**：`laiyipao CI gate`、`oa4rust CI gate`、`warnings-gate`、`security-regression`。

> 注：`security-regression` 是否也纳入 `oa4rust CI gate` 由用户决定。保持独立的好处是 protect-main ruleset 不动、变更面小；坏处是它仍是单点 context。本计划**默认保留独立**（与 `oa4rust-ci.yml:239` 无条件跑一致），如要一并收敛，把 §4.2 步骤中对它的删除也列上即可。

### 4.2 必须由用户手动完成的 Settings 操作（代码无法完成）

1. 打开 `Settings → Rules → Rulesets`，编辑 `laiyipaoCIRuleset`（id 24845982）。
2. 在 `Require status checks to pass` 列表里，**先新增** `laiyipao CI gate`（必须先让带 gate 的 PR 跑过一次，GitHub 才会让该 context 可选），确认它出现在候选项后**再删除**原来 4 个 context。
3. 同理编辑 `protect-main`（id 22504571）：把 `oa4rust CI gate` 加入 require 列表；按用户裁决决定是否移除 `quality`/`fi002-column-scan`/`openapi-guard test`（注意这三个在 laiyipaoCIRuleset 里也出现过，两个 ruleset 要同步，别漏）。
4. **顺序不可反**：先加新 gate、验证 PR 能绿、再删旧 context；否则中间态会出现 required 列表为空或指向不存在 context，导致 PR 可无门禁合入。
5. bypass_actors（role 5 = admin always bypass）保持不动——这是既有配置，本计划不改变它。
6. 每一步在 PR 里留截图/记录；context 名大小写与空格必须和 workflow 的 `name:` 完全一致。

---

## 5. 注入式自测：证明「paths 命中必跑」

范式来源：`laiyipao-ci.yml:133-137`（`Coverage gate must actually fail when it should` → `node scripts/coverage-gate.test.mjs`）、`:176-185`（`Type-check must actually fail on a type error`，写 `__typecheck_probe.ts` 故意类型错，若 type-check 成功则 `::error::` + `exit 1`，`trap` 清理）、`:256-267`、`:397-402`。

### 5.1 在 gate job 里加一个自测 step（把判定逻辑抽成可测脚本）

先把 §3 的 python 判定抽成 `scripts/ci-gate.test.mjs`（仓库已有 `scripts/coverage-gate.test.mjs` 同构），gate job 调它；再在 workflow 里加：

```yaml
      - name: CI gate self-test must actually fail on a broken filter
        # 注入：模拟 backend 变更 + integration-tests 被 skipped，gate 必须红。
        # 若自测通过（gate 没拦住），说明 skipped 折算逻辑失效 → 本 step 报错。
        run: |
          set -euo pipefail
          if node scripts/ci-gate.test.mjs --case backend-changed-but-skipped; then
            echo "::error::CI gate 未能在注入的漏跑场景下失败"
            exit 1
          fi
```

### 5.2 `scripts/ci-gate.test.mjs` 的用例矩阵（行为级，非文本匹配）

参照 `docs/work/cross/ops/...:320` 的纪律：静态关键词匹配会系统性漏抓，必须用行为用例。每个用例喂一组 `needs` 结果 + changes 输出，断言 gate 的退出码：

| 用例 | 输入 | 期望 |
|---|---|---|
| 全绿 | 所有 job `success` | gate 通过（exit 0） |
| 真失败 | 任一 job `failure` | gate 红（exit 1） |
| 未触发被跳过 | backend 未变更、重型 job `skipped` | gate 通过（skipped 不算失败） |
| **注入漏跑** | backend 变更=true、`integration-tests`=`skipped` | gate 红（证明 `if:` 漏配会被抓） |
| 核心门禁被跳过 | `quality`=`skipped` | gate 红 |
| cancelled | 任一 job `cancelled` | gate 红 |

破坏实验（先红后绿，与 `:176-185` 同范式）：临时把 gate 判定里的 `if backend_changed and ... skipped` 分支删掉 → 「注入漏跑」用例应转绿（即 gate 没拦住），自测 step 报错；还原后恢复红→自测 step 通过。两次结果都要记入 PR。

---

## 6. 风险与回滚

| 风险 | 后果 | 兜底 / 回滚 |
|---|---|---|
| **触发器误加 `paths:`** | required check 在未触发时 Expected-waiting，PR 永久合不了 | 触发器保持无 `paths`（§0.1）；PR review 专门核对 diff 不含 `pull_request:` 下的 `paths`。若已合入，按 `docs/work/cross/ops/...:324` 的先例，单独提交去掉 PR `paths` 并验证文档 PR 的 required 实跑（state=pass，非 skipped）。 |
| **`if:` 漏配让真变更跳过门禁** | backend 代码变更却没跑测试就合入 | 三层防护：① gate 的 `backend_changed && skipped → 红` 断言（§3.3）；② 注入式自测（§5）；③ 核心 required job（quality/security-regression/fi002/openapi-guard）**不加 `if:`**，恒跑。回滚 = 删掉该 job 的 `needs/if` 两行、单独 revert commit。 |
| **skipped 被当成 failure** | 又变死锁 | gate 只把 `failure`/`cancelled` 判红，`skipped` 不进 failures（§3.3）；自测用例「未触发被跳过」钉住此行为。 |
| **required 上下文切换顺序错** | 中间态 required 指向不存在 context → PR 可无门禁合入 | §4.2 严格「先加后删、验证后再删」；admin bypass 保持不动，切换窗口只影响非 admin PR，需在低峰操作。 |
| **`dorny/paths-filter` SHA 失效/被供应链攻击** | action 代码不可控 | pin 完整 SHA（§2.2），并纳入后续 C25 secret scanning / dependabot 治理（t17 范围）。 |
| **`changes` job 自身失败** | needs.changes 失败使所有下游 cancelled | changes job 只做 checkout + paths-filter（无编译/无 DB），失败概率极低；gate 的 `needs` 含 changes，一旦它 cancelled 会被 gate 判红（fail loud，不放行）。 |

**回滚总原则**（`09-roadmap-final.md:206`）：每个阶段保留一个可 revert 的提交；先验 gate 逻辑，再切 required，两个动作拆成两个 PR，前者可独立回滚。

---

## 7. 本地建基线的步骤（首次进 PR 前，避免第一次就卡红主干）

来源：`09-roadmap-final.md:217`（「先本地建基线再进 PR，避免首次就卡红主干」）、`06-platform-opportunities.md:462`（「先本地跑一遍建基线，再进 PR 门禁」）。

1. **记录基线**：在改 workflow 前的 HEAD 上，对 9 个 workflow 的 job 名与触发条件留档（`grep -n '^  [a-z].*:' .github/workflows/*.yml` + `grep -n 'name:' ...`），作为 diff 对照。
2. **本地跑 gate 判定脚本**：`node scripts/ci-gate.test.mjs` 全用例应绿（尚未接 workflow 时它是纯函数测试，不依赖 GitHub 环境）。
3. **本地模拟 `changes` 输出**：用 `git diff --name-only <base>...HEAD` 喂给 filters 的 glob，确认 backend/frontend/docs 分组命中符合预期；构造至少 3 个场景（纯 docs、纯 frontend、backend+docs），逐一跑 gate 判定脚本，确认纯 docs 场景 gate 通过、backend 场景重型 job 不被判 skipped 漏放。
4. **注入式自测**：执行 §5.2 的破坏实验两次（删断言→自测失败、还原→自测通过），把两次输出贴进 PR。
5. **先在独立分支跑完整 CI**（不改 required 设置），确认 `oa4rust CI gate` / `laiyipao CI gate` 两个新 context 实际出现且 state=pass（非 skipped）——与 `docs/work/cross/ops/...:324` 验证 contract-gate 的口径一致。
6. **再切 required**（§4.2），切换后用一个纯 docs PR 验证：只跑快层、两个 gate context 均为 pass，17~18 job 降到预期数量（`06-platform-opportunities.md:31,474`）。

---

## 8. 验收清单

- [ ] 9 个 workflow 的 job 清单与本文 §1 一致，required 相关 job 均无条件跑（未加 `if:`）。
- [ ] 两个 workflow 的 `changes` job 使用 pin SHA 的 `dorny/paths-filter`，filters 按 §2.2 分组。
- [ ] 两个 `gate` job 为 `if: always()`、`needs` 全量、skipped 折算通过、漏跑判红（§3）。
- [ ] required 收敛为 4 个 context；Settings 手动步骤有记录，顺序为「先加后删」。
- [ ] 注入式自测 6 用例全绿 + 破坏实验红→绿留痕。
- [ ] 本地基线（步骤 1–6）完成，纯 docs PR 的 gate 为 pass 而非 skipped。
- [ ] 全程未改业务代码、未 commit/push、未切分支；唯一写入文件为本 plan。

---

## 9. 证据来源

- `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:187-190,206,217`（D3 决策、通用回滚、风险行）
- `docs/work/cross/research/2026-12-14-next-evolution/06-platform-opportunities.md:26-44,80-91,384,400-402,417-436,462,474-482`（job 数、paths 铁律、分层、reusable PG、基线纪律）
- `docs/work/cross/ops/2026-11-08-005-optimization-1000-oa4rust-laiyipao.md:320,322,324`（判据纪律、直推禁令、contract-gate 死锁先例）
- `.github/workflows/oa4rust-ci.yml:3-11,25,72,158,239,288,347,448,473,493,525,544-545`（11 job + 触发 + required 源）
- `.github/workflows/laiyipao-ci.yml:8-28,47-48,152-153,176-185,215-216,256-267,331-332,397-402`（4 job + 铁律注释 + 注入范式）
- `.github/workflows/warnings-gate.yml:19-21,23-25,41,44,72-74`（单 job + pin SHA 惯例 + 自测范式）
- `.github/workflows/oa4rust-web.yml:6-15,18-27,38,69-75`（前端 paths 依据）
- `.github/workflows/ai-platform-ci.yml:9-20,33,147,202`（augmentor paths，保留）
- `.github/workflows/auto-checkin-ci.yml:10-12,15-20,30`（刻意全跑，保留）
- `.github/workflows/docs.yml:7-17,29,33,82`（仅 push+paths，保留）
- `.github/workflows/ai-platform-cd.yml:8-12,35,98,170`（tag 触发，保留）
- 队长实测：ruleset 24845982 / 22504571 的 required 与 bypass_actors（见 §0.5，**待确认** 9 vs 8 与 `openapi-guard test` context 名）
- dorny/paths-filter v3.0.2 commit SHA `de90cc6fb38fc0963ad72b210f1f284cd68cea36`（web 检索，**待确认**，实施前用 `gh api` 复核）
