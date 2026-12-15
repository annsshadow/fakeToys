# Later 清单据实可行性审计（2026-12-15）

- 类型：**只读审计 / 据实结论**（不改业务代码、不提交、不 push）
- 任务：AgentTeams `later-laiyipao-sprint` / t1（later-scout）
- 审计对象：`docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md` §4「Later（季度级，高风险或需拍板）」七行（C3 全量 / C28 / C7+C8 / C10 / C18 / C26 / burn_cloud）
- 审计基准：`main` HEAD `824750be9ffb6f5549d636466be1b1e68c77bd94`（2026-12-15），工作树 clean；四要素逐项核对：**触发条件是否到达、D2/D4/D5 决策原文、仓库真实现状、当前可安全落地性**
- 结论口径只允许四类：**可做 / 触发未到 / 高风险需拍板 / 已完成**；不为凑数硬做

---

## 0. TL;DR — 一句话结论与总表

**核心发现：路线图 §4 Later 表写于 2026-12-14，而 2026-12-15 当天 main 已连续落地约 15 个提交，把其中大部分条目做完了。该表已严重过时，必须以当前 HEAD 复核，不能照表施工。**

| Later 项 | 触发 / 决策条件 | 当前真实现状（HEAD 实测） | 判定 |
|---|---|---|---|
| C3 字段吞噬全量 | IN-FLIGHT②③ 收尾 + C1 安全网 | 触发**已到**（C1 Top200 行为断言 + IN-FLIGHT②③ 收尾均完成）；但全量仍有 550 处 `Json<Value>` / 52 文件 | **高风险需拍板**：触发已达，仅可按 Top-N 分批，不做全量一次性 |
| C28 工具链升级 | 决策 D5 | D5(b) 主体已落地：edition 2024 + 工具链 1.100.1 + SQLx 0.9.1 + SeaORM 2.0.4 | **已完成（主体）**；残留 Go 1.27.5 未到 + 1 个 rustsec 例外，**禁止重做** |
| C7 shared 拆分 / C8 数据模型治理 | C3 完成后；C8 需回滚策略 | C3 全量未完成 → 前置不成立；65/71 crate 依赖、227 迁移仅正向 | **触发未到**（依赖 C3 全量）+ C8 **高风险需拍板**（回滚策略） |
| C10 mobile/SDK 运行时拆分 | D5 的 uni-app 版本结论 | uni-app 结论实为「不升 Vue、拆 core」（§5 不做清单 + pnpm 注释）；版本结论已明确但拆分未做 | **高风险需拍板**：结论已定=不升版本，拆分本身季度级结构性，非本轮安全落地 |
| C18 单实例/SLO/CD | DAU 上千或滚动发布（触发式） | 触发**未到**；最小准备件已落地且默认关闭（显式 opt-in 启动锁 + SLO 基线 + CD dry-run） | **触发未到**：不激活即不硬做 |
| C26 docs/work 历史清理 | 决策 D4（排除 01–09 + README） | 内容层清理完成（2168 张截图移除、MkDocs 三件套删除、保留策略就位）；filter-repo **未应用** | **已完成**：符合 D4(a)；无本轮可落地项 |
| burn_cloud / 内容版本化 | 决策 D2（先版本化再上） | D2(a) 已压缩落地：D1 表权威 + 内容哈希前置 + burn_cloud 双端固定燃烧云均已实现 | **已完成（主体）**；残留重放版本标识仍 `whole-battle/v2`，**需 captain 核实** |

**本轮没有新的「可安全落地」Later 项**：五项已完成或触发未到，两项（C3 全量、C10 拆分）属高风险需拍板/季度级结构改动，不建议为凑迭代数硬做。

---

## 1. 审计口径与证据基准

- 路线图 §4 Later 原文（`:138-148`）：

| 机会 | 路线图写的触发条件 / 前置决策 |
|---|---|
| C3 字段吞噬全量 | IN-FLIGHT②③ 收尾 + C1 安全网；结构改动需行为断言兜底（§7） |
| C28 工具链升级 | 决策 D5；独立分支，edition 迁移与工具链升级拆两提交；1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性 |
| C7 shared 拆分 / C8 数据模型治理 | C3 完成后；共享 65/71 crate，先有 DTO 快照再拆；C8 需回滚策略 |
| C10 mobile/SDK 运行时拆分 | 决策 D5 的 uni-app 版本结论；白屏教训在前，禁止直接升 mobile Vue |
| C18 单实例/SLO/CD | DAU 上千或滚动发布（触发条件未到）；当前单实例够用，提前做是过度工程 |
| C26 docs/work 历史清理 | 决策 D4；排除本目录 01–09 + README；审计证据不可重建，删除需用户同意 |
| burn_cloud / 内容版本化 | 决策 D2；无版本化会毁掉全部历史战报回放 |

- 决策原文位置：D2 `:182-185`、D4 `:192-195`、D5 `:197-200`（均取 `09-roadmap-final.md` §6）；本审计逐项引用其 (a)/(b) 与推荐。
- 命名澄清：`09-roadmap-final.md` §6 的 **D2 = burn_cloud**、**D4 = docs/work 治理**、**D5 = 工具链升级**；`docs/projects/laiyipao/04-决策记录.md` 里另有一个同名 **D2 = 反应机制（corrosion_spread / burn_cloud）**，PRD `2026-12-15-001-...prd.md` 已把两者合并处理，本审计以路线图 §6 编号为准并显式标注差异。
- 仓库基线实测：`git rev-list --count HEAD` = **7329**（路线图记录的 633 为写稿时口径，已不适用）；本地 tag = 0（远端 21 个 `archive/*` 未动）；`git replace -l` 空、无 shallow → **无 filter-repo 重写痕迹**。

---

## 2. 逐项据实审计

### 2.1 C3 字段吞噬全量 — 判定：高风险需拍板（触发已达，但不做全量一次性）

- **触发条件核对**：
  - C1 安全网：已完成。`3ae3284b4`（12-15）落地 behavior assertions Top200（`oa4rust/backend/crates/parity/src/behavior_specs.rs`，232 处行为函数/标记），叠加 `dee195f35`/`5b63f74bf`（12-14）的 C1 parity 行为真相表与语义修正。写稿时「仅 45 条 behavior 断言 + 205 读源码测试」的安全网缺口已补齐。
  - IN-FLIGHT②（IA 百轮）：已收尾，`0a43b1153`/`9e24158c1`（12-07，#364）合入 main。
  - IN-FLIGHT③（字段吞噬 Top10）：已收尾。T-01（`c04b7c6d9`，12-02）、T-02/R47（`6bcf61837`，12-03）、T-03/R48（`a683b4b48`，12-03）、R63 read_id 17→3（`7ca1e95de`，12-03）均台账收官 pass95 零 finding。
  - 结论：**C3 的两个触发条件现在都已到达**（写稿时「IN-FLIGHT③ 未实施」的表述已过时）。
- **仓库真实现状**：`Json<Value>` 仍有 **550 处 / 52 个 crate 文件**；processplatform 29,728 行；shared 仍被 65/71 crate 依赖。Top20 typed DTO 快照未见落地。即「全量」远未完成。
- **据实判定**：触发条件已达，但 C3「全量」是季度级结构改动，路径依赖行为断言兜底。已有 T-01~T-03/R63 的按 Top-N 分批先例（每批 RED→GREEN + 契约活断言 + 台账收官），这是唯一可安全推进的形态。**不建议本轮做全量一次性拆分**；若 captain 要继续，应按 Top-N 逐批立任务，不得为凑数宣称「全量完成」。

### 2.2 C28 工具链升级 — 判定：已完成（主体），禁止重做

- **D5 决策原文**（`:197-200`）：(a) 只做 patch 级安全更新、暂缓 edition 2024 / SQLx 0.9 / SeaORM 2（**推荐**）；(b) 立专项分支一次性升级，代价「1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性 / SeaORM 实体重生成，至少季度级」。
- **仓库真实现状**（当前 HEAD 实测）：
  - `oa4rust/backend/Cargo.toml:176` `edition = "2024"`、`:177` `rust-version = "1.85"` —— edition 迁移已完成（提交 `dee195f35`，12-14）。
  - `oa4rust/backend/rust-toolchain.toml` `channel = "1.100.1"` —— 注释明确记录 1.99.0 触发 openapi crate ICE、1.100.1 实测已修（`cargo +1.100.1 check -p openapi --locked` exit 0），工具链升级已完成。本机 PATH 上 `rustc 1.99.0` 只是环境值，仓库钉 1.100.1 为准。
  - `Cargo.lock`：sqlx **0.9.1** / sea-orm **2.0.4**，升级落地于 `5b64060aa`（12-15）；动态 SQL 适配见该提交 `shared/src/db/mod.rs` 等 22 文件。
  - `security/rustsec-exceptions.toml`：rsa / lopdf 例外已移除，仅剩 1 个 libsqlite3-sys 0.30.1（lockfile-only，sqlite feature 未启用、不进活动依赖图，30 天到期强制重 triage）。
- **据实判定**：D5(b) 的主体（edition 2024 + 1.100.1 + SQLx 0.9 + SeaORM 2）已在 main 上一次性完成，**C28 核心内容属已完成，禁止重复升级**。残留两点：① 路线图 C28 标题含「Go 1.27.5」，当前 `laiyipao/server/go.mod` 为 **go 1.26.12**（`38d0e3338` 钉），未到 1.27.5；② 1 个 rustsec 例外待后续 sqlx 版本清理。两者均为低风险 patch 级跟进，不构成「高风险需拍板」，但是否本轮动 Go 版本由 captain 定。

### 2.3 C7 shared 拆分 / C8 数据模型治理 — 判定：触发未到；C8 另需回滚策略拍板

- **触发条件核对**：路线图明确两者都以「C3 完成后」为前置。C3「全量」未完成（§2.1：550 处 `Json<Value>`），**前置不成立 → 触发未到**。
- **仓库真实现状**：
  - C7：shared 上帝 crate 仍被 65/71 crate 依赖、约 15,118 行；`lib.rs:26/:34` 测试替身仍无条件公开；无 typed DTO 快照。 roadmap §5 不做清单亦列「拆 71 crate 成微服务」为不做。
  - C8：227 迁移 / 391 表 / 仅 12–13 外键 / 107 组重复编号；`migrate.rs` 仍只执行正向，无 squash 基线、无唯一编号 lint、无回滚策略。
- **据实判定**：两者**触发未到**，本轮不得启动。C8 另有独立阻塞：路线图要求「C8 需回滚策略」，而 `migrate.rs` 正向-only，回滚策略必须先由 captain 拍板，属**高风险需拍板**。C7 即便触发到达也应先有 DTO 快照再拆，不可与 C3 全量并行硬上。

### 2.4 C10 mobile/SDK 运行时拆分 — 判定：高风险需拍板（结论已定=不升版本，拆分本身季度级）

- **触发条件核对**：路线图写「决策 D5 的 uni-app 版本结论」。**需指出一处口径错位**：D5 决策原文（`:197-200`）只谈工具链升级节奏，**并未给出 uni-app 版本结论**；真正的 uni-app 结论在路线图 §5 不做清单（`:158`）与 `pnpm-workspace.yaml:53-70` 注释：实测 Vue 3.5 致 uni-app H5 白屏（2026-11-20 复盘），故钉 Vue 3.4.21 家族、**不升 mobile Vue**，应「拆 core 而非升版本」。因此「版本结论」事实上已明确（=不升），触发所指的结论已存在，只是引用位置标注有误。
- **仓库真实现状**：`oa4rust/frontend/packages/sdk` 存在，但未见独立 mobile SDK core 拆分；`pnpm-workspace.yaml` 仍列 `frontend/apps/*` / `frontend/packages/*` / `mobile`，3 个 Vue 副本 / 2 个 Pinia 大版本仍在；`@dcloudio/uni-*` pin 在 `3.0.0-alpha-*`。
- **据实判定**：C10 的拆分是季度级结构性工作，白屏教训在前。**版本结论已定=不升 Vue**（这一点无需再拍板）；但是否启动 SDK core 拆分属**高风险需拍板**，且必须维持「不升 mobile Vue」底线。本轮不建议硬做。

### 2.5 C18 单实例/SLO/CD — 判定：触发未到（最小准备件已落地，默认关闭）

- **触发条件核对**：路线图写入「DAU 上千或滚动发布（触发条件未到）」。当前无任何证据表明 DAU 达千或已滚动发布 → **触发仍未到达**。
- **仓库真实现状**：`623324fb2`（12-15）已落地「C18 单实例启动锁 + SLO 基线守卫 + CD dry-run 最小准备件」：
  - `laiyipao/server/cmd/api/single_instance.go`（+ `_unix.go` flock / `_windows.go` 无锁明示错误），env `SINGLE_INSTANCE_LOCK` **默认未设置即不放锁**；文件头注释明确写「roadmap §4 说单实例够用、提前做是过度工程，所以这里不是强制单实例，而是默认关闭、显式开启的启动守卫」。
  - `laiyipao/server/scripts/check-slo.mjs` + `slo_baseline.json`、`laiyipao/scripts/cd-dry-run.mjs`。
- **据实判定**：**触发未到**，且实现方已按路线图意图把准备件做成默认关闭、不激活。**不激活即不构成提前过度工程**，本轮无可执行项；若 captain 要激活单实例锁或真正上 CD，须先确认触发条件（DAU/滚动发布）已发生，否则违反路线图约束。

### 2.6 C26 docs/work 历史清理 — 判定：已完成

- **D4 决策原文**（`:192-195`）：(a) 只做「未来不新增截图」+ 保留策略（**推荐**）；(b) `git filter-repo` 重写历史。**必选例外**：`docs/work/cross/research/2026-12-14-next-evolution/` 内 01–09 + README 是决策档案，清理范围排除，外置而非删除。
- **仓库真实现状**（当前 HEAD 实测）：
  - `git ls-tree -r --name-only HEAD -- docs/work | grep -Ei '\.(png|jpg|jpeg|gif|webp)$' | wc -l` = **0**（提交 `bfa615b85` 移除 2168 张截图，镜像备份外置）。
  - MkDocs 三件套与 gh-pages 死引用已删（`79f3ee34e`）；`.gitignore:765-771`  insure「未来不新增截图」；`docs/STRUCTURE.md:51` 已记「work/ 保留策略（C26 / 2026-12-15 用户授权更新）」；C26 自主项与包管理归一见 `48b412a39`/`bfbcecb35`。
  - 决策档案 10 文件仍 tracked 存活（例外保持）。
  - filter-repo **未应用到 main/远端**：`git replace -l` 空、无 shallow；D4-b 终裁 NO-GO（`6d7ff7011` + `docs/work/cross/ops/2026-12-15-002-d4b-history-rewrite-verdict.md`），dry-run 仅在临时副本做（同目录 `003-filter-repo-dryrun-verdict.md`）。
- **据实判定**：**已完成**，且完成形态严格符合 D4(a) 推荐与必选例外。残留：131 个 md 仍含 `screenshots/` 链接、`docs/work` 历史 blob 仍在 `.git`（约 24 MB 本地体积）——这两点在 D4(a) 下属**已接受现状**，不是未完成项。本轮无可落地项；**filter-repo 不得作为「顺手清理」重提**（需重新拍板 + 重采基线）。

### 2.7 burn_cloud / 内容版本化 — 判定：已完成（主体），残留重放版本需核实

- **D2 决策原文**（`:182-185`）：(a) 先做内容版本化、季度后再上（**推荐**）；(b) 永久搁置。代价：版本化是季度级前置，期间火区不可用。对应 §5 不做清单 `:165`「无内容版本化前实现 burn_cloud 火区 → 所有历史战报不可重放」。
- **仓库真实现状**（当前 HEAD 实测）：
  - 版本化前置已落地：`bb5e023fa`（12-15）「D1 关卡内容以表为权威 + 进程缓存与写后失效 + 版本哈希纳入关卡」——`levels` 表成为玩家侧权威（`level_authority.go` 243 行）、`configVersionHash` 纳入关卡内容（`service.go:1632/1681/1784`）；HEAD `824750be9` 为 D1 回归修复（配置版本哈希置零 + ctx 贯通 /config 调用链）。注意这与 `docs/projects/laiyipao/04-决策记录.md:35-41` 原 D1 推荐 (b) 相反，PRD `2026-12-15-001-...prd.md` 记录用户已拍板改走 (a) 表权威。
  - burn_cloud 已实现：`973dbbb0d`（12-15）「D2 burn_cloud 双端固定燃烧云 + aoeRadius 100 + vectors 同步」——服务端 `engine_combat.go:92-99,638-660,844` 的 `BurnCloud`（固定位置燃烧云，`BurnCloudMS=4000`、`BurnCloudDpsPermille=500`，4 秒 DoT），客户端 `elements.ts` / `engine.ts` + `burn_cloud.test.ts`（200 行），canonical `reaction_specs.json`（`aoe_radius:100`）与 vectors 双端同步。
- **据实判定**：D2(a) 的「先版本化、再上 burn_cloud」在本轮被压缩到同一天完成，**主体已完成，禁止按旧表当「未做」重做**。
  - **残留风险（需 captain 核实）**：`laiyipao/server/internal/service/recompute_engine.go:50` 仍为 `RecomputeEngineVersionWholeBattle = "whole-battle/v2"`，而 PRD R5/不变量 I-11 要求关卡进权威后引入新版本标识（如 v3）以隔离旧战报；HEAD 的「配置版本哈希置零」是否在回放链路上等价覆盖了重放版本化，需据代码/实测确认。若未覆盖，属旧战报回放兼容性隐患，应在 captain 决定后处理，不自行放宽校验（PRD 明确「版本化而非放宽校验」）。

---

## 3. 交叉发现与对 captain 的建议

1. **路线图 §4 Later 表已过时**：2026-12-14 写稿时标为「Later / 触发未到」的多项，已在 2026-12-15 的 main 提交中完成（C28/D5、C18 准备件、C26、D1/D2 burn_cloud 版本化、C1 安全网、IN-FLIGHT③）。**任何后续排期必须以当前 HEAD 复核为准，不得照 §4 表施工或据此宣布「Later 尚未开始」。**
2. **本轮没有可安全落地的 Later 新项**：已完成 4 项（C28 主体、C26、burn_cloud 主体、C18 准备件），触发未到 2 项（C7/C8 的 C3 前置、C18 激活），高风险需拍板 2 项（C3 全量、C10 拆分）。**建议不为凑数启动 C3 全量或 C10 拆分。**
3. **需要 captain 拍板/核实的两个具体问题**：
   - C3：是否按 Top-N 分批继续（有先例），还是本轮冻结？——不做全量一次性。
   - burn_cloud：核实 `whole-battle/v2` 是否仍符合重放版本化要求（PRD I-11）；若不符合，单独立任务，不放宽旧 hash 校验。
4. **两个「禁止重做」**：C28 工具链主体已升级、C26 的 filter-repo 已终裁 NO-GO，二者不得作为「Later 未完成」重新立项。
5. **审计边界**：本审计只读，未运行测试、未改任何业务代码、未提交/推送；唯一写入为本文档（域 A：`docs/work/cross/ops/2026-12-15-001-later-feasibility.md`）。所有结论附可复跑命令（§4）。

---

## 4. 证据命令汇总（可复制复跑，均在仓库根）

```bash
# 基线与历史完整性
git rev-parse HEAD                                                    # 824750be9...
git status --porcelain                                                # 空（clean）
git rev-list --count HEAD                                             # 7329
git tag -l | wc -l                                                    # 0（本地）
git replace -l                                                        # 空 → 无 filter-repo
test -f .git/shallow && echo SHALLOW || echo NO_SHALLOW               # NO_SHALLOW

# C28 / D5
grep -nE 'edition|rust-version' oa4rust/backend/Cargo.toml            # edition 2024 / rust-version 1.85
cat oa4rust/backend/rust-toolchain.toml                               # channel 1.100.1
grep -A1 '^name = "sqlx"$' oa4rust/backend/Cargo.lock                 # 0.9.1
grep -A1 '^name = "sea-orm"$' oa4rust/backend/Cargo.lock              # 2.0.4
head -3 laiyipao/server/go.mod                                        # go 1.26.12

# C3 / C1 安全网
grep -rho 'Json<Value>' oa4rust/backend/crates --include='*.rs' | wc -l  # 550
git show --stat 3ae3284b4                                             # behavior Top200

# C26 / D4
git ls-tree -r --name-only HEAD -- docs/work | grep -Ei '\.(png|jpg|jpeg|gif|webp)$' | wc -l  # 0
grep -n 'docs/work' .gitignore | tail -8                              # 765-771 未来不新增截图
cat docs/work/cross/ops/2026-12-15-002-d4b-history-rewrite-verdict.md # D4-b NO-GO

# C18
ls laiyipao/server/cmd/api/single_instance*.go                        # 启动锁（默认关闭）
ls laiyipao/server/scripts/check-slo.mjs laiyipao/scripts/cd-dry-run.mjs

# burn_cloud / D2
grep -n 'BurnCloud\|triggerBurnCloud' laiyipao/server/internal/domain/engine_combat.go
grep -n 'RecomputeEngineVersionWholeBattle' laiyipao/server/internal/service/recompute_engine.go  # 仍 v2
git show --stat 973dbbb0d                                             # D2 burn_cloud 双端
```

---

## 5. 诚实边界

- 所有数字与行号取自 2026-12-15 对当前 HEAD 的只读命令与文件读取；**未运行任何测试/构建**，故不宣称「测试通过」。C28 的 ICE 修复、burn_cloud 双端逐位一致等结论引用自仓库内既有提交说明与文档记录，本审计未重新执行验证。
- 路线图写稿时（12-14）的部分口径（633 提交 / 21 tag、IN-FLIGHT③ 未实施、C18 触发未到且无准备件、burn_cloud 与版本化未做）与当前 HEAD 不一致，本审计以当前实测为准并逐条标注差异来源。
- 「已完成」指主体内容已在 main 落地并有提交/代码佐证，不等于对每个子项都做了端到端回归；残留项（Go 版本、rustsec 例外、`whole-battle/v2` 重放版本）已显式列出，未隐藏。
- 本审计不替 captain 做拍板；C3 全量、C10 拆分、burn_cloud 重放版本核实三项的最终处置权在 captain。
