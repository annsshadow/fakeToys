# next-evolution-audit · 进化路线图研究档案（2026-12-14）

> 团队目标：全面评估 fakeToys 整个仓库下一步最值得做什么进化，综合离线仓库证据与线上生态信号。
> 本目录是一套**自包含决策档案**：从原始调研 → 草案 → 对抗式评审 → 定稿，全部留痕。

## 执行摘要（决策从 [`09-roadmap-final.md`](./09-roadmap-final.md) 开始）

六路调研合成 28 条带证据的机会，按 `Score = 0.40·Impact + 0.25·(6−Effort) + 0.20·Evidence + 0.15·(6−Risk)` 排序。对抗式评审（[`08`](./08-critique.md)）判草案 `needs_revision`，指出 1 blocker（Evidence 口径自相矛盾）+ 2 major（Now 容量超载、缺回滚方案）+ 6 minor；9 条 finding 已在定稿全部修复。

**如果只能做 3 件事**（定稿 §0）：
1. **C4 oa4rust 管理面后端授权** — `/log/list` 只靠前端隐藏 admin，真实越权读面，2 人日。
2. **C5 错误吞噬改 Fail loud** — 池/SQL 失败返空数组，违反 Fail loud，1 人日。
3. **C1 测试/门禁说真话（最小切片）** — 仅后端 45 条行为断言接入生成器，≤3 人日，是后续所有 oa4rust 重构的安全网。

第 4 名（C13 埋点闭环 / C14 体力蒸发 / C16 覆盖率回补，均 4.00）紧随。已在做的 8 项倡议不重复立项，只写"加速 / 收尾 / 加码"。高风险项（edition 2024 / SQLx 0.9 / SeaORM 2、shared 拆分、`docs/work` 瘦身、burn_cloud）进 Later 或需拍板。5 个拍板点见定稿 §6。

**证据口径**：02 线上信号经官方页面搜索摘要取得（`web_fetch` 受环境 SSRF 拦截）；03 的前端测试计数 436/237/216 已被证伪，改用实测 295 文件 / 205 `readFileSync` / 179 `toContain` 与变异分数；06 的 A3 migration 份数 4→5。Hindsight 在本工作区禁用，未查记忆页。所有时长 / 人日为推断值、未实测。

## 文件索引

| 编号 | 文件 | 用途 | 核心结论 |
|---|---|---|---|
| 01 | [`01-repo-inventory.md`](./01-repo-inventory.md) | 仓库现状底账（离线证据） | 5 子项目规模与技术栈、未闭环事项台账、TODO 热点、8 项进行中倡议、仓库卫生。注：`.gitignore` 实为 756 行（原记 649）、`scripts/` 顶层 9 文件（原记 10），已在文末 attempt 5 小节修正。"真实仍开着的待办 0"与后续开放事项口径不一致。 |
| 02 | [`02-ecosystem-signals.md`](./02-ecosystem-signals.md) | 外部生态与同类项目情报（线上证据） | 本仓版本基线 + 技术栈升级价值、同类项目对照、可验证趋势、每项目候选点；末尾列过时方向。补证 Vite 8.4.2 / antd 6.7.3 / Hugo 0.172.2，新增 Rust 2024 / SQLx 0.9 / SeaORM 2 / MCP 无状态规范等 8 条信号。 |
| 03 | [`03-oa4rust-opportunities.md`](./03-oa4rust-opportunities.md) | oa4rust 全栈机会审计 | 架构 / 后端 / 前端 / 质量 / 产品机会，Top 5 推荐 + 3 个别做方向。关键：619 处错误吞噬、3302 路由 / 3294 MCP 工具、读源码测试 205 处、shared 上帝 crate 15118 行。试点方案=后端 45 条 + 前端 R41 双 50，7–11 人日。 |
| 04 | [`04-laiyipao-opportunities.md`](./04-laiyipao-opportunities.md) | laiyipao 游戏与工程机会审计 | 玩法 / 服务端 / 前端 / 质量 / 运营机会，Top 5 + 3 个别做。关键：31 迁移 / 55 表、125 玩家路由、零客户端埋点（DAU 靠战报反推）、战斗中断体力蒸发、限流全进程内、覆盖率 ratchet 下调未回补。Top1=埋点闭环 ≈6 人日。 |
| 05 | [`05-tools-opportunities.md`](./05-tools-opportunities.md) | augmentor / auto-checkin / llm-lab 机会审计 | 三子项目各自机会 + 共性；每项目 Top 3 + 1 个别做。关键：`zlib.crc32` 伪语义、无 token 账本却提示按 token 计费、`replicas:1`、固定 sleep、DEPLOY 写主机名、覆盖率棘 ratchet 只盯 baseline。run record JSONL schema 从 auto-checkin 起步 ≈5 人天。 |
| 06 | [`06-platform-opportunities.md`](./06-platform-opportunities.md) | monorepo 工程平台 / CI/CD / 文档站 / 仓库卫生审计 | CI/CD、warnings gate 19 项、文档双轨、仓库体积、供应链、DX。关键：每 PR 17–18 job、warnings-gate 只跑 5/19 项、`docs.yml` 6 处浮动 tag、dependabot 无 github-actions、tracked 325.4 MB。给出 changes job + 聚合 gate + reusable PG 的 CI 瘦身方案。 |
| 07 | [`07-roadmap-draft.md`](./07-roadmap-draft.md) | 路线图草案（t7） | 六路合成的 28 条机会总账 + 8 主题 + 量规打分 + IN-FLIGHT 对齐 + 三时间层 + 15 不做清单 + 5 决策点。255 行。**已被 08 判 needs_revision**；仅供追溯，决策请用 09。 |
| 08 | [`08-critique.md`](./08-critique.md) | 对抗式评审（t8） | 抽查 16 条论断（15 精确命中）→ 9 条 finding：1 blocker（Evidence 口径矛盾）+ 2 major + 6 minor，verdict=`needs_revision`。附录 A 逐条核对。09 已逐条修复，处置见 09 附录 A。 |
| 09 | [`09-roadmap-final.md`](./09-roadmap-final.md) | **最终定稿（t9，决策入口）** | 自包含、可直接决策：一页结论 + 量规 + 28 条机会总账（重算重排）+ 8 项 IN-FLIGHT + Now/Next/Later + 15 不做清单 + 5 决策点 + 风险与回滚 + 证据口径 + 附录 A finding 逐条处置。 |

## 阅读顺序建议

- **只要结论**：直接读 [`09`](./09-roadmap-final.md) §0（三件事）、§4（排期）、§6（拍板点）、§7（回滚）。
- **要追溯某条判断**：从 09 §2 机会总账的"来源"列跳到 01–06 对应编号；评审异议看 [`08`](./08-critique.md)。
- **要看外部世界怎么走**：[`02`](./02-ecosystem-signals.md)；**要看仓库真实底账**：[`01`](./01-repo-inventory.md)。

> 本档案只做分析与修订，未修改任何代码、未跑全量测试、未清理仓库。目录内所有链接为同目录相对路径。
