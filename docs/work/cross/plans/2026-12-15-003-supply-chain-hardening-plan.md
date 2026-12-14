# B4 · C25 供应链硬化（Now 部分）执行计划

- 日期：2026-12-15
- 性质：**plan**（只写方案，不改任何 workflow / dependabot 文件、不 commit / push、不切分支）
- 对应路线图：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:59`（C25，排名 8=，分数 3.95）、`:114`（Now 第 9 项，**1–2 人日**）、`:216`（§7 风险与回滚）
- 证据来源：`docs/work/cross/research/2026-12-14-next-evolution/06-platform-opportunities.md:16-23`（A1 供应链证据）
- 范围严格限定为 C25 的 **Now 部分**（pin SHA + dependabot `github-actions` + secret scanning 判定回填）。C25 的 Next 部分（gitleaks 全历史 baseline、全依赖审计、Python 锁、SBOM）**本次不做**，见 `09-roadmap-final.md:132` 与本文 §6。

---

## 0. 一句话目标

`.github/workflows/docs.yml` 是仓库唯一带 `pages: write` + `id-token: write` 高权限、却唯一仍用浮动 tag 钉 Action 的 workflow（`docs.yml:19-22`、`:33/:38/:44/:77/:78/:91`）；本计划把这 6 处改成已在其它 workflow 验证过的 40 位 SHA 钉法，给 dependabot 补 `github-actions` 生态让 75 处引用能自动更新，并把只能由人在 GitHub Settings 核实的 secret scanning 状态变成明确的回填交付物。

---

## 1. 证据底账（写改动前先对齐口径）

### 1.1 全仓 workflow 清单与钉 SHA 现状

`.github/workflows/` 共 **9 个文件**（`.github/workflows/ai-platform-ci.yml`、`.github/workflows/ai-platform-cd.yml`、`.github/workflows/auto-checkin-ci.yml`、`.github/workflows/docs.yml`、`.github/workflows/laiyipao-ci.yml`、`.github/workflows/oa4rust-ci.yml`、`.github/workflows/oa4rust-supply-chain.yml`、`.github/workflows/oa4rust-web.yml`、`.github/workflows/warnings-gate.yml`）。全仓 `uses:` 引用共 **75 处**，其中 **69 处已是 40 位 SHA**、**6 处浮动 tag 全部集中在 `docs.yml`**——与 `06-platform-opportunities.md:18` 的统计（pinned=True 69 / False 6）逐字一致。

已钉样张（证明“钉 SHA”不是新约定，只是补遗留）：

| workflow | 行号 | 引用 |
|---|---|---|
| `.github/workflows/warnings-gate.yml` | `:41` | `actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683` |
| `.github/workflows/warnings-gate.yml` | `:43` | `actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020` |
| `.github/workflows/warnings-gate.yml` | `:51` | `actions/setup-python@5fda3b95a4ea91299a34e894583c3862153e4b97` |
| `.github/workflows/laiyipao-ci.yml` | `:73`、`:338` | `actions/setup-go@44694675825211faa026b3c33043df3e48a5fa00` |
| `.github/workflows/oa4rust-ci.yml` | `:40`、`:102` 等 | `dtolnay/rust-toolchain@6bed0761d98439e5a578e2877258200ad565ba87` |
| `.github/workflows/oa4rust-ci.yml` | `:53`、`:112` 等 | `mozilla-actions/sccache-action@7d986dd989559c6ecdb630a3fd2557667be217ad # v0.0.9`（版本注释范式） |
| `.github/workflows/oa4rust-ci.yml` | `:55`、`:114` 等 | `actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |
| `.github/workflows/ai-platform-cd.yml` | `:63` | `docker/setup-buildx-action@c47758b77c9736f4b2ef4073d4d51994fabfe349` |
| `.github/workflows/ai-platform-cd.yml` | `:66` | `docker/login-action@9780b0c442fbb1117ed29e0efdff1e18412f7567` |
| `.github/workflows/ai-platform-cd.yml` | `:73` | `docker/build-push-action@4f58ea79222b3b9dc2c8bbdd6debcef730109a75` |
| `.github/workflows/ai-platform-ci.yml` | `:136`、`:193` | `actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02` |

### 1.2 唯一缺口：`docs.yml` 的 6 处浮动 tag

`.github/workflows/docs.yml:33` `actions/checkout@v4`
`.github/workflows/docs.yml:38` `actions/setup-go@v6`
`.github/workflows/docs.yml:44` `peaceiris/actions-hugo@v3`
`.github/workflows/docs.yml:77` `actions/configure-pages@v5`
`.github/workflows/docs.yml:78` `actions/upload-pages-artifact@v3`
`.github/workflows/docs.yml:91` `actions/deploy-pages@v4`

`docs.yml:19-22` 是全仓唯一同时声明 `pages: write` / `id-token: write` 的发布路径（`06-platform-opportunities.md:19`），因此“弱钉法出现在最高权限路径”是本次要消除的具体风险，不是泛泛的加固口号。

### 1.3 dependabot 现状

`.github/dependabot.yml:52` `version: 2`、`:54` `updates:`，现有生态：`npm`（`:56` miniapp、`:129-135` 根 / augmentor/web / auto-checkin / laiyipao/admin / oa4rust）、`gomod`（`:141`）、`cargo`（`:148`）、`pip`（`:155`）。**没有 `package-ecosystem: "github-actions"`**——与 `09-roadmap-final.md:59`、`06-platform-opportunities.md:19` 一致。后果：69 处已钉 SHA 也永远不会被机器人更新，版本注释会长期腐烂。

文件头 `.github/dependabot.yml:3-35` 记录了 miniapp 交给人工的四次破坏性升级事故，所以**不要**借这次改动去放松 miniapp 的 `ignore`（`:61-126`）；`github-actions` 生态与 npm 无关，互不影响。`dependabot.yml:39-42` 明确“配置里没提到的目录就不管”，所以新增一条 ecosystem 不会关掉任何现有更新。

### 1.4 secret scanning 现状（代码侧）

代码侧对 `gitleaks` / `trufflehog` / `codeql` / `zizmor` 全仓 0 命中（`06-platform-opportunities.md` 对应证据、`09-roadmap-final.md:216`）。仓库里唯一的秘密守卫是 `laiyipao/server/internal/domain/secrets_leak_test.go`（`AGENTS.md`「现有守卫」段）。仓库内**没有** `.github/secret_scanning.yml` 自定义配置（`.github/` 目录仅 `workflows/` 与 `dependabot.yml`，见 §1.1 清单）——因此**无法从代码判断 GitHub 原生 secret scanning / push protection 是否已开启**，这正是 §4 要回填的项。

---

## 2. 任务一：把 `docs.yml` 6 处浮动 tag 钉到 SHA

### 2.1 SHA 来源（全部实查，禁止编造）

查询时间 2026-12-14，命令形如 `gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`（`gh version 2.102.0`，账号具备 `repo` / `workflow` scope）。同时用 `gh api repos/<owner>/<repo>/tags --paginate` 反查版本名，结果如下：

| 现引用 | 行号 | 当前 tag 解析到的 SHA | 对应版本 | 说明 |
|---|---|---|---|---|
| `actions/checkout@v4` | `docs.yml:33` | `11d5960a326750d5838078e36cf38b85af677262` | v4.4.0 | `v4` 已前移到 v4.4.0；仓库其余 workflow 仍钉 v4.2.2（`11bd71901…`），见 §2.3 |
| `actions/setup-go@v6` | `docs.yml:38` | `924ae3a1cded613372ab5595356fb5720e22ba16` | v6.5.0 | 仓库其余处钉 v6.0.0（`446946758…`，`laiyipao-ci.yml:73/:338`） |
| `peaceiris/actions-hugo@v3` | `docs.yml:44` | `d1c81a15d4e6dca7086a17b9c2565cb70fd576bf` | v3.3.0 | 无其它 pin 可对照 |
| `actions/configure-pages@v5` | `docs.yml:77` | `983d7736d9b0ae728b81ab479565c72886d7745b` | v5.0.0 | 无其它 pin 可对照 |
| `actions/upload-pages-artifact@v3` | `docs.yml:78` | `56afc609e74202658d3ffba0e8f6dda462b719fa` | v3.0.1 | 无其它 pin 可对照 |
| `actions/deploy-pages@v4` | `docs.yml:91` | `d6db90164ac5ed86f2b6aed7e0febac5b3c0c03e` | v4.0.5 | 无其它 pin 可对照 |

### 2.2 目标写法

按仓库既有版本注释范式（`.github/workflows/oa4rust-ci.yml:53` 的 `# v0.0.9`）写成 `owner/repo@<40位SHA> # vX.Y.Z`，例如：

```
# docs.yml:33（改后）
- uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0
# docs.yml:38（改后）
uses: actions/setup-go@924ae3a1cded613372ab5595356fb5720e22ba16 # v6.5.0
# docs.yml:44（改后）
uses: peaceiris/actions-hugo@d1c81a15d4e6dca7086a17b9c2565cb70fd576bf # v3.3.0
# docs.yml:77（改后）
- uses: actions/configure-pages@983d7736d9b0ae728b81ab479565c72886d7745b # v5.0.0
# docs.yml:78（改后）
- uses: actions/upload-pages-artifact@56afc609e74202658d3ffba0e8f6dda462b719fa # v3.0.1
# docs.yml:91（改后）
uses: actions/deploy-pages@d6db90164ac5ed86f2b6aed7e0febac5b3c0c03e # v4.0.5
```

**只改这 6 行**，`with:` / `run:` / `permissions:`（`:19-22`）、并发组（`:24-26`）、Hugo 校验步骤（`:56-75`）一律不动。

### 2.3 一个必须写进提交说明的口径分歧

`actions/checkout@v4` 今天解析到 v4.4.0（`11d5960a…`），但仓库其余 8 个 workflow 钉的是 v4.2.2（`11bd71901…`，如 `.github/workflows/warnings-gate.yml:41`）；`setup-go` 同样（docs 用 v6.5.0 / `laiyipao-ci.yml:73` 用 v6.0.0）。**两种可选口径**：

- **A（推荐）**：按“tag 今天指向什么就钉什么”处理——本计划 §2.2 即此口径。理由：这是浮动 tag 今天实际会拉到的版本，钉住它等于冻结现状；版本差异交给 §3 的 dependabot 在可见 PR 里收敛。
- **B**：为短期一致性把 `docs.yml` 钉到仓库现用的 v4.2.2 / v6.0.0。代价是等于主动回退这两个 action 的版本，需要额外验证 Hugo/Go 1.27.4（`docs.yml:40`）在旧版 action 下仍工作。

不选 B 的理由：本计划的目标是“消除浮动依赖 + 让更新可见”，不是“统一版本”；把统一版本伪装成安全加固会引入无关的构建验证面。若用户明确要求一致性，改走 B 并单列验证步骤。

---

## 3. 任务二：dependabot 增加 `github-actions` 生态

### 3.1 改动内容（一行生态 + 一段配置，加到 `.github/dependabot.yml:161` 文件末尾）

```yaml
  # ── GitHub Actions：让 75 处 SHA 钉法有自动更新通道 ──────────────
  - package-ecosystem: "github-actions"
    directory: "/"
    schedule:
      interval: "weekly"
    open-pull-requests-limit: 5
    groups:
      action-updates:
        patterns:
          - "*"
```

### 3.2 设计说明

- `directory: "/"` 是 github-actions 生态的标准写法：它会扫描 `.github/workflows/` 下的全部引用，不需要按依赖树列多个目录（对比 `dependabot.yml:129-135` 的 npm 多目录）。
- `groups`（`:最后一段`）把一周内的 action 更新合并成一个 PR。理由：`06-platform-opportunities.md:22` 已提示“SHA 更新会产生 PR 噪音，可用 dependabot group 收敛”；不分组时 9 个 workflow / 十几类 action 会各自开 PR。
- 与现有生态**零交叉**：`dependabot.yml:3-35` 的 miniapp 事故注释与 `ignore` 清单（`:61-126`）只作用于 `package-ecosystem: "npm"`，不受影响。
- **不放松**任何现有 `ignore`，不修改 `:52-161` 任何一行已有内容。

### 3.3 依赖顺序

任务一与任务二可同一提交完成；但**先合入钉 SHA 再让 dependabot 接管**，否则机器人可能先对浮动 tag 开无意义 PR。执行时按“先 docs.yml 六行 → 再 dependabot 一段”的顺序落 diff。

---

## 4. 任务三：secret scanning 判定回填（**需用户操作**交付物）

这是本次唯一**不能由 agent 从代码推断**的项。`09-roadmap-final.md:216` 已明确：“GitHub 原生 secret scanning 对公开仓库默认免费启用，但启用状态在仓库 Settings 中、**本稿无法从代码核实**——作为 Now#9 的明确交付物：到 Settings→Security 核实并在此回填‘已覆盖/未覆盖’，勿悬置。”

### 4.1 用户操作步骤（精确到菜单）

仓库 `annsshadow/fakeToys`（个人仓库，非 Organization，因此是仓库级 Settings）：

1. 打开仓库 → **Settings** → 左侧 **Code security**（旧版 UI 为 **Security**）→ **Secret scanning**。
2. 记录：页面顶部是否显示 “Secret scanning is enabled for this repository”（公开仓库默认开启且免费）；若有 **Alerts** 列表，记录是否存在未处理告警及数量。
3. 同一 **Code security** 页 → **Push protection**，记录是否为 enabled（公开仓库同样免费可开）。
4. 若两者都关闭，在该页点 **Enable** 开启（这是一次性开关操作，属于本次交付物的一部分）。
5. 可选：Settings → Code security → **Secret scanning → Custom patterns**，确认无需为本仓库补充自定义模式（仓库业务秘密形状见 `AGENTS.md`「Secrets & Environment Data」段）。

### 4.2 回填目标（三处，缺一不可）

| 回填位置 | 填什么 |
|---|---|
| 本文件 §4.3 表格 | 把 `待核实` 改成 `已启用` / `未启用-已开启` / `未启用-用户选择保持关闭`，填核实日期与告警数 |
| `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:216`（§7 C25 行） | 把“本稿无法从代码核实”的悬置表述回填成实际状态，保留原风险说明 |
| `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md:59`（C25 证据栏） | 在证据串末尾追加 secret scanning 实测状态一句 |

### 4.3 回填表（当前全为待核实）

| 项 | 路径 | 状态 | 核实日期 | 备注 |
|---|---|---|---|---|
| Secret scanning（仓库级） | Settings → Code security → Secret scanning | 待核实 | — | 公开仓库默认免费开启，需人确认 |
| Push protection | Settings → Code security → Push protection | 待核实 | — | 公开仓库免费可开；开启后拦推送中的秘密 |
| 未处理 secret scanning 告警 | Security → Secret scanning → Alerts | 待核实 | — | 若为 0 直接填 0；非 0 需逐条 triage（不在本计划内） |
| 自定义模式需求 | Settings → Code security → Secret scanning → Custom patterns | 待核实 | — | 仓库秘密形状见 `AGENTS.md` |

### 4.4 明确边界

- 本计划**不**声称 secret scanning 当前是开是关；任何“已覆盖”结论必须来自 §4.1 的人工核实并写入 §4.3。
- `laiyipao/server/internal/domain/secrets_leak_test.go`（`AGENTS.md`「现有守卫」段）是仓库内的第二道守卫（比对 `.local.keys` 真值 + 私钥路径/`root@<IP>` 登录），它**不能替代** GitHub 侧的 secret scanning，二者互补。
- **gitleaks 属 Next**：先对全历史建 baseline 再增量拦（`09-roadmap-final.md:216`），本次**不引入**任何 gitleaks / trufflehog / codeql / zizmor workflow。

---

## 5. 治理风险披露（本次不改，仅记录）

用 `gh api repos/:owner/:repo/rulesets/<id>` 实查（2026-12-14）确认两个 ruleset 都带：

```
"bypass_actors": [{"actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always"}]
"current_user_can_bypass": "always"
```

- ruleset `24845982` `laiyipaoCIRuleset`（active，required checks 9 项，含 `warnings-gate`）；同一风险在仓库文档 `docs/work/cross/ops/2026-11-08-003-fresh-db-500-closure-round.md:161` 已记录（“admin 可无限制 bypass，required 只对 PR 流程与协作成员生效，不拦你本人直推”），`docs/work/cross/ops/2026-11-08-001-comprehensive-optimization-round.md:485` 亦有对应说明。
- ruleset `22504571` `protect-main`（active，required `security-regression` + copilot code review）；仓库文件 `docs/work/oa4rust/plans/2026-11-08-053-refactor-httponly-cookie-cargo-audit-rustsec-db-biome-2-5-11-plan.md:442` 曾登记它需加 required status checks（当时为 EXTERNAL 未完成项），本次 API 实测确认其 required check 已落地但 bypass 仍为 admin always。

**风险含义**：role 5 = Repository Admin，`bypass_mode: always` 意味着管理员直推可绕过全部 required check——供应链加固（钉 SHA / dependabot / secret scanning）提升的是“PR 流程”的安全水位，但**不拦管理员直推**。这是既有治理决策，不在 C25 Now 范围；此处仅披露，避免把“已钉 SHA”误解为“发布路径已不可绕过”。是否收窄 bypass 需用户单独决策（`gh api --method PUT repos/:owner/:repo/rulesets/<id>`），本计划不执行。

---

## 6. 风险与回滚（`09-roadmap-final.md:216` 口径）

| 风险 | 缓解 / 回滚 |
|---|---|
| 钉错 SHA（copy 错字符 / 引用到非 release commit） | SHA 全部来自 §2.1 实查并附版本名；改动后 `workflow_dispatch` 手动跑一次 docs 站发布，验证 Hugo 0.172.0（`docs.yml:46`）与 Go 1.27.4（`:40`）正常；失败 `git revert` 单提交即回退 6 行 |
| `docs.yml:33` 钉到 v4.4.0 而其余 workflow 是 v4.2.2（§2.3） | 写入提交说明；由 dependabot `action-updates` group 在可见 PR 中收敛；不追求一次性全仓统一 |
| dependabot group 把版本更新合到一个 PR 后难以逐项 review | group PR 里逐条看 action diff，CI 全绿再合；`dependabot.yml:39-42` 的“配置替换默认行为”约束已确认新增 ecosystem 不关掉既有更新 |
| secret scanning 回填被悬置 | §4.2 指定三处回填目标，其中 §7（`:216`）与 C25 证据栏（`:59`）是路线图正式文件；未回填前本任务不算完成 |
| 误报与基线缺失（`09-roadmap-final.md:216`） | 本次不引入新扫描器，误报面仅来自 GitHub 原生 secret scanning；gitleaks 全历史 baseline 属 Next，不做 |
| 高权限路径仍可被管理员直推绕过（§5） | 已披露为既有治理决策；不做静默改动 |

---

## 7. 验收清单（完成后逐项打勾）

- [ ] `.github/workflows/docs.yml:33/:38/:44/:77/:78/:91` 六处均为 40 位 SHA + `# vX.Y.Z` 注释，且 SHA 与 §2.1 表逐字相符
- [ ] 全仓 `uses:` 统计：**75 处中 0 处浮动 tag**（`06-platform-opportunities.md:18` 的 69/6 变为 75/0）
- [ ] `.github/dependabot.yml` 新增 `package-ecosystem: "github-actions"` + `directory: "/"` + `groups`，原有 `:52-161` 内容零改动
- [ ] §4.3 表格三项（secret scanning / push protection / 告警数）全部从“待核实”变为实际状态
- [ ] `09-roadmap-final.md:216` 与 `:59` 两处完成回填
- [ ] `workflow_dispatch` 手动跑一次 docs 站发布成功（Hugo 产物四个项目首页存在，校验步骤 `docs.yml:56-75` 通过）
- [ ] `git status --porcelain` 只包含本计划允许改的 3 类文件（docs.yml / dependabot.yml / 回填的两份 docs）——**本 plan 阶段不改任何文件，此条留给执行阶段**
- [ ] 未 `git commit` / `push` / 切分支；未改其它 workflow；未引入 gitleaks / trufflehog / codeql / zizmor

## 8. 工作量

1–2 人日（`09-roadmap-final.md:114`）：6 行 SHA + 1 段 dependabot 约 0.5 人日；用户 Settings 核实 + 三处回填约 0.5 人日；docs 站手动发布验证约 0.5 人日；余量用于 §2.3 口径分歧的决策沟通。
