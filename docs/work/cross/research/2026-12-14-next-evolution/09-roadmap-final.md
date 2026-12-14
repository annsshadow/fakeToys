# 09 · 进化路线图（最终版，可直接决策）

> 日期：2026-12-14 · 这是 `next-evolution-audit` 研究的**决策入口**。由 `07-roadmap-draft.md` 按 `08-critique.md` 的 9 条 finding 修订而来，逐条处置见**附录 A**。
>
> 本文件自包含：不需要读 01–08 即可理解与决策。所有数字来自 01–06 报告，时长/人日为**推断值**（未实测）。机会 ID 为 `C1…C28`；**附录 A 的 `C1…C9` 是评审 finding 编号，属不同命名空间**，引用时以「finding C#」与「机会 C#」区分。
>
> 口径：02 的线上信号经官方页面搜索摘要取得（`web_fetch` 受环境 SSRF 拦截），未核实数字未作事实引用；03 的前端测试数 436/237/216 已被 attempt5 证伪（实测 295 文件 / 205 `readFileSync` / 179 `toContain`），一律改用实测并以变异分数度量；06 的 A3 migration 份数已由 4 更正为 5。Hindsight 在本工作区禁用，未查记忆页。

---

## 0. 如果只能做 3 件事

| # | 机会 | 为什么是它 | 起步动作（≤3 天可见结果） |
|---|---|---|---|
| 1 | **C4 管理面后端授权**（4.40，排名第 1） | 真实越权读面：`/log/list` 只靠前端隐藏 admin，`requires_admin` 只覆盖写前缀、`rbac.rs` 兜底 `Authenticated`。安全洞优先堵 | 后端对 `/log/list` 显式 `Admin` + 前后端路由对照测试（见 §7 灰度） |
| 2 | **C5 错误吞噬改 Fail loud**（4.25，排名第 2） | 池失败/SQL 失败返空数组，违反 Fail loud；1 天、收益确定、无依赖 | 只在 `process_surface` 单 crate 灰度两处，观察 1 迭代，保留 revert（619 处其余 617 处不在本次范围） |
| 3 | **C1 测试/门禁说真话——最小切片**（4.15，排名第 3） | 所有后续 oa4rust 重构的安全网；当前 205 个读源码测试 + parity 只断言非 404，门禁"绿"不代表拦得住 | 仅后端 `behavior_tests.rs` 45 条接入生成器 behavior 注入（≤3 人日），前端 R41 与变异评分放 Next |

**若有第 4 件**：`C13 埋点闭环`（4.00，Next 序 1，≈6 人日）——它是 laiyipao 终局内容/SLO/留存的度量前置；与 `C14`(4.00)/`C16`(4.00) 并列第 4 名。为什么前三没选 C13：C4/C5 是可见的安全与正确性修复，C1 是解锁后续工程改动的前置；C13 作为唯一产品侧地基紧随其后，在 2 人并行的 1–2 周内可与第 1–3 件同时启动（见 §4）。

**立即不做**：edition 2024 / SQLx 0.9 / SeaORM 2 / Go 1.27 升级、shared 上帝 crate 拆分、`docs/work` 历史清理、burn_cloud —— 均为 Later 或需拍板（见 §5、§6）。已在做的 8 项倡议不重复立项，只写加速/收尾/加码（见 §3）。

---

## 1. 量规与排序方法

四项均取 1–5，`Effort`/`Risk` 反向归一（越省力/越安全分越高）：

```
Score = 0.40×Impact + 0.25×(6−Effort) + 0.20×Evidence + 0.15×(6−Risk)    # 落在 1–5
```

| 维度 | 含义 | 权重 | 理由 |
|---|---|---|---|
| Impact | 对用户/维护者的实际价值 | 40% | 目标是"下一步进化最好"，价值优先 |
| Effort | 实现成本（1 最省力） | 25% | 团队容量有限，低成本项优先兑现 |
| Evidence | 线上线下交叉验证强度 | 20% | 抑制投机性立项；单源证据降权但不否决 |
| Risk | 破坏性/回滚难度（1 最安全） | 15% | 公开仓库 + 多子项目，优先可回滚项 |

`Evidence` 打分口径：5=离线实测+线上信号互证；4=离线多点实测或单点实测+弱线上信号；3=单一报告内多证据但未交叉复核；2=单点观察；1=推断。**硬约束：标注"仅离线证据"的项 Evidence 上限为 4**（本次修订已对 8 行执行到底，见附录 A finding C1）。因此离线实测再充分，也低于有线上互证的项——这是刻意的保守偏置。

---

## 2. 机会总账（28 条，合并去重，每条 ≤3 条最硬证据）

按修正后 Score 降序；同为"仅离线证据"的行 Evidence 已封顶 4。来源编号：`Sxx`=02，`#x/Axx/…`=03–06。

| 排名 | ID | 机会 | 来源 | 主题 | 最硬证据（≤3） | 证据类型 | I | E | R | Ev | Score |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | C4 | oa4rust 管理面后端授权（真实越权读面） | 03#7、01-A3 | 安全 | `/log/list` 只前端判 admin；`requires_admin` 只覆盖写前缀；`rbac.rs` 兜底 `Authenticated` | 仅离线 | 5 | 2 | 2 | 4 | **4.40** |
| 2 | C5 | 错误吞噬改 Fail loud（`legacy_success` 619 处） | 03#5、AGENTS.md | 质量 | `process_surface/lib.rs:21/:34` 池/SQL 失败返空数组；全 workspace 619 处；单处 1 天 | 仅离线 | 4 | 1 | 2 | 4 | **4.25** |
| 3 | C1 | 测试/门禁说真话：读源码→行为断言 + 无库硬失败 + 6 项生成物门禁进 CI + 门禁自测 | 03#12/17、06-A7/B1/B4 | 质量 | 205 `readFileSync` / 179 `toContain`（attempt5 实测）；约 765 处 SKIPPED 分散各 crate `tests_generated.rs`（`parity/generated_tests.rs:13` 仅记录 2811 条 parity 汇总、无 behavior 标记；45 条 behavior 在 `behavior_tests.rs`）；88 DB 测试无库静默通过 + 6 项生成物检查 CI 零命中 | 仅离线 | 5 | 3 | 2 | 4 | **4.15** |
| 4= | C13 | laiyipao 客户端埋点闭环（三表 + 单一出口批量上报 + 10 事件） | 04#21 | 产品玩法 | 全目录 grep 零产品埋点；DAU 由 `stats.go:333-368` 从战报反推、30 天 prune 后即删；隐私白名单见 §7 | 仅离线 | 5 | 3 | 3 | 4 | **4.00** |
| 4= | C14 | laiyipao 战斗中断体力蒸发修复（自动兜底） | 04#1 | 产品玩法 | `battle.vue:1305-1307` 进页面扣体力、内存 token 刷新即丢（`battleabandon.go:21` 的 `onUnload` 只停渲染器；手动放弃 `battle.vue:1614`/`battleabandon.go:48` 已存在）；`battle_token_recovery_test.go:11-21,54-63` 是服务端 OS 崩溃丢行+重取再扣体力（R151 已知代价），**不是**"刷新丢 token"的证据 | 仅离线 | 4 | 2 | 2 | 4 | **4.00** |
| 4= | C16 | laiyipao 覆盖率 ratchet 回补 | 04#17、05-B6 | 质量 | miniapp thresholds 89/82/84/90（实测 89.78/83.09/84.99/90.51）vs 原基线 94.35/89.95/93.32/95.26；admin thresholds 79/78/84/82（实测 80.42/78.87/84.90/83.02）vs 原目标 92+；下调一个半月未回补 | 仅离线 | 3 | 1 | 1 | 4 | **4.00** |
| 4= | C6 | SW 缓存认证 GET 串号修复 | 03#14 | 安全 | `sw.js:22-34` 对所有 GET `cache.put`（含 Authorization/Cookie）；退出登录不清；缓存键不含用户身份 | 仅离线 | 4 | 2 | 2 | 4 | **4.00** |
| 8= | C2 | oa4rust API/MCP 面收敛：路由分类 + 工具收敛 50–100 + 非回环强制鉴权、禁 mock 回退 | 03#4、02-T01/B4 | 安全 | 3302 处 `.route()` / 3294 MCP 工具 vs 前端约 323 端点；无 key、非回环仅 warn、无 `DATABASE_URL` 回退 mock；线上 MCP 2026-07-28 无状态规范待适配 | 离线+线上 | 5 | 4 | 3 | 5 | **3.95** |
| 8= | C19 | augmentor 真实语义嵌入 + token/费用账本 + 降级可见 | 05-A1/A2/A6、02-C03/T08 | AI | `semantic.py:17-21` 用 `zlib.crc32` 伪语义；Web 写"按 token 计费"却无 token 计数（`DataManagement.tsx:502`）；线上 DataDesigner v0.10.0 转向校验 | 离线+线上 | 4 | 3 | 2 | 5 | **3.95** |
| 8= | C25 | 供应链与发布安全：补齐钉 SHA + dependabot actions + secret scanning + 全依赖审计 + Python 锁 + SBOM | 06-A1/E1/E2/E3/E5/E6、02-T03 | 安全 | 6 处浮动 tag 全在 `docs.yml`（唯一带 `pages:write`）；`warnings-gate.yml:41/43/51` **已钉 SHA**（本次只补遗留）；dependabot 无 `github-actions` 生态；代码侧 secret scanning 0 命中。**【t22 实测回填 2026-12-14】上述 Now 项缺口已消除**：`docs.yml:33/38/44/77/78/91` 六处浮动 tag 已钉 40 位 SHA、`dependabot.yml:163-172` 已新增 `github-actions` 生态（含 group）；GitHub Settings 实测 `secret_scanning=enabled`、`push_protection=enabled`，当前 open alerts=0（3 条历史告警全 `resolved`），无自定义 pattern（无需 in-repo 配置）。gitleaks 第二道线/全历史 baseline、全依赖审计、Python 锁、SBOM 仍属 Next | 离线+线上 | 4 | 3 | 2 | 5 | **3.95** |
| 11 | C24 | CI 瘦身：`changes` job + 聚合 gate + reusable workflow 抽 PG + 4 静态 job 合并 | 06-A2/A3/A5、06§2.1-2.2 | 交付 | 每 PR 17–18 job；postgres service 6 份 / Rust 1.98.1 硬编码 7 处；composite 不能声明 `services`（须 reusable workflow） | 离线+线上 | 4 | 3 | 3 | 5 | **3.80** |
| 12= | C11 | 可观测性与性能基线（OTLP + DB 池/5xx/慢 SQL 告警 + p95 预算 + LIMIT） | 03#10/11、02-T02、04#8 | 交付 | 只 2 个 HTTP 指标、无告警；617 处无 LIMIT 查询；线上 OTel 语义约定成熟 | 离线+线上 | 4 | 3 | 2 | 4 | **3.75** |
| 12= | C12 | a11y 门禁（axe-core + WCAG 2.2，修 H5 亮/暗色违例） | 03#16、04#16、02-T04 | 体验 | H5 亮色 6 类违例、焦点 1.0/主按钮 1.67/暗色标题 1.37；线上 axe-core/WCAG 2.2 成熟（WCAG 3 仍是草案，不做） | 离线+线上 | 3 | 2 | 1 | 4 | **3.75** |
| 12= | C15 | laiyipao 终局/周期内容（每日/周常/邮件，最小闭环） | 04#2、02-C02/B8 | 产品玩法 | 100 关后无每日/每周/赛季/活动/邮件；`seed.go` 固定 12 任务；线上同类仍 demo 层（差异化反证成立） | 离线+线上 | 5 | 4 | 3 | 4 | **3.75** |
| 12= | C17 | laiyipao 浏览器端到端 + 真机基线 + 双引擎差分 fuzz | 04#13/19/18、02-T07 | 质量 | `e2e.ps1` 只 API 级、CI miniapp job 无浏览器；无 `func Fuzz`、靠 19.9 MB 固定向量；线上服务端权威/回放校验原则 | 离线+线上 | 4 | 3 | 2 | 4 | **3.75** |
| 12= | C27 | DX 协作治理：CONTRIBUTING/SECURITY/PR 模板 + 根任务运行器 + 版本策略 | 06-F1/F2/F3/F4、05-D4 | DX | 根无 CONTRIBUTING/CHANGELOG/SECURITY/CODEOWNERS；7 套工具链无根 runner；21 个 tag 全 `archive/*` | 仅离线 | 3 | 2 | 1 | 4 | **3.75** |
| 17 | C22 | llm-lab 讲义代码同步 + CI + 现代 LLM 块 | 05-C1/C3/C5、02-C04/B7 | AI | `README.md:23` 讲 RoPE 但 `minigrad/nn.py:204-221` 用学习式绝对位置；9 个 workflow 无 llm-lab；线上 LLMs-from-scratch 新增注意力变体章节 | 离线+线上 | 3 | 3 | 2 | 5 | **3.55** |
| 18= | C20 | augmentor 部署形态 + Web key 边界 + 面板隐私 | 05-A4/A5/B5/A8 | 安全 | `docker-compose.yml:52-54 replicas:1`；`api.ts:188-202` localStorage 明文 key；`server.ts:146-167` `/screenshots` 无 token 直出；`DEPLOY.md:5` 写主机名 | 仅离线 | 4 | 4 | 3 | 4 | **3.35** |
| 18= | C21 | auto-checkin 事件驱动等待 + 结构化失败分类 + 截图隐私 | 05-B1/B2/B5/B8 | DX | 大量 `waitForTimeout(1500/2000/3000/4500)`；`types.ts:47-66` 只四态+自由文本；`/screenshots` 含账号余额邮箱；`DEPLOY.md:5` 主机名 | 仅离线 | 3 | 3 | 2 | 4 | **3.35** |
| 18= | C3 | 字段吞噬治理：巨型文件按子域拆 + Top20 typed DTO + 字段清单快照 | 03#2、01-A2/IN-FLIGHT③ | 质量 | 562 处 `Json<Value>` / 7562 处 `Value`；processplatform 29,728 行；后端 SELECT 17–22 列只序列化 3 字段 | 仅离线 · IN-FLIGHT | 4 | 4 | 3 | 4 | **3.35** |
| 18= | C23 | 跨项目运行记录 schema（run record JSONL）+ 依赖治理 | 05-D1/D3/D6 | DX | 三项目只文本日志、无 `/metrics`、无运行产物；`DEPLOY.md` 主机名；无最小/可选/重依赖矩阵 | 仅离线 | 3 | 3 | 2 | 4 | **3.35** |
| 22= | C26 | 文档站与仓库卫生：MkDocs 遗留标注/删除 + STRUCTURE 去重 + 保留策略 + `.gitignore` 反选 + 包管理归一 | 06-C1/C2/C4/D1/D2/D3/D4、01§五 | 文档 | `mkdocs.yml` 141 行遗留 + `gh-pages` 死分支 + `.venv-docs` 87 MB；`docs/work/laiyipao` 228.7 MB 占七成；`.gitignore` 7 个脚本漏 negation；根 3 份包管理文件（清理排除本目录，见 §6 D4） | 仅离线 | 3 | 3 | 3 | 4 | **3.20** |
| 22= | C9 | 设计系统四层收敛到 `o2-design.css` 唯一令牌源 | 03#13 | 体验 | `o2-design.css` 被用 555 次；Naive UI 只空 Provider、UnoCSS 空转、Tailwind 几乎未用 | 仅离线 | 3 | 3 | 3 | 4 | **3.20** |
| 24 | C18 | laiyipao 单实例假设解除 + 结算 SLO/压测 + 告警/CD（触发式） | 04#7/8/11/22 | 交付 | 限流/熔断/看板缓存全进程内（`middleware.go:876-879,1025-1043`）；`cmd/loadtest` 仅单 URL；`METRICS_ENABLED=false`、无 CD | 仅离线（触发式） | 3 | 4 | 3 | 4 | **2.95** |
| 25= | C8 | oa4rust 数据模型治理（squash 基线 + 唯一编号 lint + 关键 FK + 回滚） | 03#6 | 质量 | 227 迁移 / 391 表 / 仅 12–13 外键 / 107 组重复编号；`migrate.rs` 只执行正向 | 仅离线 | 3 | 4 | 4 | 4 | **2.80** |
| 25= | C10 | mobile/SDK 双运行时拆分（拆 SDK core + Vue bindings，不升 mobile Vue） | 03#15、02-S05 | 交付 | 3 个 Vue 副本 / 2 个 Pinia 大版本；`pnpm-workspace.yaml:53-72` 记 Vue 3.5 致 uni-app H5 白屏；线上 uni-app 版本体系未确证 | 离线+线上 | 3 | 4 | 4 | 4 | **2.80** |
| 27 | C28 | 工具链升级：Rust 1.100.x/edition 2024 + SQLx 0.9/SeaORM 2 + Go 1.27.5 + patch bumps | 02-S01/S03/S04/S05、02§B1/B2/B3 | 交付 | `rust-version 1.85` 满足但 1.99 触发 openapi crate ICE、rustfmt 1186 hunk；本仓 sqlx 0.8/sea-orm 1.0 vs 线上 0.9.1/2.0.4；官方版本确认 | 离线+线上 | 3 | 5 | 5 | 5 | **2.60** |
| 28 | C7 | oa4rust shared 上帝 crate 可逆拆分 | 03#1 | 质量 | 65/71 crate 依赖、15,118 行；`lib.rs:26/:34` 测试替身无条件公开 | 仅离线 | 3 | 5 | 4 | 4 | **2.55** |

> 去重：`06-A7` 与 `03#17` 同源并入 C1；`02-T02` 与 `03#10/04#8` 并入 C11；`05-D6` 与 `06-C1` 的密钥/主机名治理并入 C20/C23；`06-E3` 与 `06-A1` 并入 C25。`01` 主要作底账与 IN-FLIGHT 来源，未单独产新机会。
>
> **读法（已按 finding C1 重写）**：排名是**价值密度**排序，不是排期。Now 的收录标准是三条同时满足：① 分数在 4.00 以上或有明确前置价值；② 相互独立、可并行；③ **零架构决策**（不需要先拍板）。因此 Now 里 C27（3.75，排名 12=）与 C22-CI（3.55，排名 17）是**被"零风险 + 补齐短板"选入**的，不是靠分数挤进前 7 的——它们排不进前 7，这正是"排名≠排期"的证据，不应再用"前 7 名构成 Now 主体"这类说法。8–17 名构成 Next 主体；18 名以后多为结构性/高风险/触发式，进 Later 或需拍板。C2/C19/C25/C22 的分数含线上信号加分——这些线上信号是**方向性验证**，不是对本仓改动成败的直接证明（C22 是唯一"离线+线上"却仍给 Ev=5 的低分项，因其线上教学章节与离线代码缺口相互印证）。

---

## 3. 与进行中倡议对齐（IN-FLIGHT，不重复立项）

| 进行中倡议（来自 01） | 关联机会 | 建议动作 | 不重复立项的边界 |
|---|---|---|---|
| ① oa4rust 三端全生命周期闭环（master-plan 2026-12-09-001，rev1，七维递归 R0→R4 + 连续 3 轮零发现收敛） | C1、C2、C3 | **加码**：把 C1 行为断言作为该闭环 R 层的"真覆盖"验收门禁 | 不新建"覆盖率专项"，切片并入现有递归 |
| ② oa4rust IA 百轮（2026-12-07-001，分支 ia-business-rebuild-100r） | C3 | **收尾**：字段吞噬 Top10 完成后以 typed DTO 快照收口 | 不新开 IA 轮次 |
| ③ oa4rust 后端字段吞噬 / IA 下一目标（SELECT 17–22 列只序列化 3 字段，未实施） | C3 | **加速**：与 C1 行为断言同批做，防改字段时断言失效 | 不重做字段清单盘点 |
| ④ oa4rust 三端重构路线图（2026-12-07-001，Blocker/High） | C2、C7、C9、C10 | **对齐**：C2 路由分类与 C7/C9/C10 结构改动排入既有槽位 | 不另起"重构路线图" |
| ⑤ augmentor 全栈优化（2026-11-08-002，active） | C19、C20 | **收尾**：token 账本作为该倡议的可度量产出 | 不再新增 REST 端点/页面（已 81 端点 11 页面） |
| ⑥ laiyipao 逐轮审计 round 1–124（447 篇） | C13、C14、C16 | **转化**：审计结论转执行项 | 不再产出第 125 轮同类审计 |
| ⑦ open-value backlog 批 A/B/C | C3(A2)、C4(A3)、C5、C15(C1 决策) | **并入**：沿用 backlog 编号与触发条件 | 不新建 ledger |
| ⑧ laiyipao 文档站 P6–12 余项 | C26、C27 | **收尾**：P6–12 完成后并入 C26 保留策略 | 不新建文档站专项 |

---

## 4. 三时间层与依赖顺序

### Now（1–2 周，2 人并行，**15–16 人日**；2 人 × 2 周 = 20 人日，余量 4–5 人日）

| 序 | 机会 | 起步动作 | 人日（推断） | 理由 / 回滚 |
|---|---|---|---|---|
| 1 | C4 管理面授权 | `/log/list` 后端显式 `Admin` + 前后端路由对照测试 | 2 | 排名第 1，真实越权读面；先确认合法调用方再上（§7） |
| 2 | C5 Fail loud | 仅 `process_surface` 两处池/SQL 失败改报错 | 1 | 排名第 2，最便宜正确性修复；单 crate 灰度 + revert（§7） |
| 3 | C1 最小切片 | 仅后端 45 条 `behavior_tests.rs` 接生成器 behavior 注入 | ≤3 | 排名第 3；前端 R41 与变异评分放 Next；先于任何 oa4rust 重构 |
| 4 | C16 覆盖率回补 | miniapp/admin 四组 thresholds 改回原基线 | 1 | 纯配置，改门槛不改断言（实测已达标，见 §2） |
| 5 | C22 的 CI 部分 | 加 `llm-lab-ci.yml`（ruff + pytest，torch 可选） | 1 | 低成本补齐，无业务代码风险 |
| 6 | C27 治理文件 | CONTRIBUTING / SECURITY / PR 模板三份 | 2 | 零代码风险；SECURITY.md 给漏洞报告渠道 |
| 7 | C6 SW 缓存 | API 改 network-only、只缓存带 hash 静态产物、登出清缓存 | 2 | 隐私串号；revert 安全，注意一次性缓存失效（§7） |
| 8 | C14 体力蒸发 | 在三选一里定自动兜底方案（推荐 storage 恢复 token） | 2 | 用户可感知；手动放弃已存在，本次**只补自动兜底**，不重造按钮（§7） |
| 9 | C25 低成本安全项 | 补 `docs.yml` 等遗留钉 SHA + dependabot `github-actions` + **回填** secret scanning 判定（**t22 已于 2026-12-14 实测完成，见 §7**） | 1–2 | 仓库已在 `warnings-gate.yml` 等处钉 SHA，只补遗留；判定口径见 §7。实测：6 处浮动 tag 已钉 SHA、`dependabot.yml:163-172` 已加 `github-actions`、Settings 侧 secret scanning / push protection 均 enabled、open alerts=0（3 条历史全 resolved）、无自定义 pattern |

**依赖**：1–9 中 1/2/4/5/6/9 互相独立可并行；3 必须在 C2/C3 任何 oa4rust 重构之前拿到首批行为断言；7/8 各自回归。**C12（a11y）已从 Now 移至 Next**（容量约束，finding C2）。

### Next（1–2 月，需协调但已有方案）

| 序 | 机会 | 前置依赖 | 理由 |
|---|---|---|---|
| 1 | C13 埋点闭环 | 无 | ≈6 人日，C15/C18 的度量前置，必须最先；含迁移/隐私三项（§7） |
| 2 | C1 试点→Top200 人工标注 | Now#3 已启动 | 双 50 通过后扩面 + 变异评分（试点 ≥60%）；全量 60–90 人日不建议做 |
| 3 | C2 API/MCP 收敛 | C1 行为断言安全网 | 防收敛时误伤端点；适配 2026-07-28 MCP 无状态规范 |
| 4 | C19 语义+token 账本 | C5 的 Fail loud 口径 | 对应 05-A1/A2 试点方案 |
| 5 | C23 run record schema | 无 | 从 auto-checkin 起步 ≈5 人天，是 C11 数据源 |
| 6 | C11 可观测性/性能 | C23 | 有运行记录后才谈 DB 池/5xx/慢 SQL 告警 |
| 7 | C17 E2E+真机+fuzz | C13 | 有埋点后冒烟用例才知道测什么 |
| 8 | C15 终局内容 | C13 | 用埋点验证 D1/D7/D30，避免盲做 |
| 9 | C12 a11y 门禁 | 无（从 Now 移入） | 接 axe-core、修焦点 1.0/主按钮 1.67，工具链成熟 |
| 10 | C24 CI 瘦身 | 无（可与 1–9 并行） | `changes` job + 聚合 gate + reusable PG；先本地建基线再进 PR，决策 D3 |
| 11 | C25 剩余（gitleaks 基线 + npm/pip-audit + Python 锁） | C24（减 PR 噪音） | 基线接入避免第一次就红主干 |
| 12 | C20/C21 工具隐私与事件驱动 | 无 | 各自 3–4 天，独立可并行 |
| 13 | C9 设计系统收敛 | C12 | 令牌唯一化后再删空 Provider |

**依赖链**：`C13 → C15 / C17 / C18`；`C1 → C2 / C3`；`C23 → C11`；`C12 → C9`；`C24 → C25(剩余)`。Now 已启动 C1 最小切片与 C25 低成本部分。

### Later（季度级，高风险或需拍板）

| 机会 | 触发条件 / 前置决策 | 理由 / 回滚 |
|---|---|---|
| C3 字段吞噬全量 | IN-FLIGHT②③ 收尾 + C1 安全网 | 结构改动需行为断言兜底（§7） |
| C28 工具链升级 | 决策 D5；独立分支，edition 迁移与工具链升级拆两提交 | 1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性；高风险 |
| C7 shared 拆分 / C8 数据模型治理 | C3 完成后 | 共享 65/71 crate，先有 DTO 快照再拆；C8 需回滚策略 |
| C10 mobile/SDK 运行时拆分 | 决策 D5 的 uni-app 版本结论 | 白屏教训在前，禁止直接升 mobile Vue |
| C18 单实例/SLO/CD | DAU 上千或滚动发布（触发条件未到） | 当前单实例够用，提前做是过度工程 |
| C26 docs/work 历史清理 | 决策 D4；**排除本目录 01–09 + README**（§6） | 审计证据不可重建，删除需用户同意 |
| burn_cloud / 内容版本化 | 决策 D2 | 无版本化会毁掉全部历史战报回放 |

---

## 5. 不做清单（每项理由 + 来源）

| 不做 | 理由 | 来源 |
|---|---|---|
| 拆 71 crate 成微服务 | 共享单 PG/shared/迁移未解，成本爆炸 | 03-别做① |
| 前端补齐 3285 端点追 legacy 全功能 | 约 90% 无 UI 消费者 | 03-别做② |
| 升 mobile Vue 3.4 / Pinia 2 到 SDK 版本 | 实测 Vue 3.5 致 uni-app H5 白屏；应拆 core 而非升版本 | 03-别做③、02-S05 |
| **做 i18n / 国际化** | 源码已主动移除且有测试守护（`desktop/src/main.test.ts:88-92` 的 `// i18n removed 优化轮37` + `NOT.toContain('createI18n')`）；产品定位单语（企业内部 OA + 中文小程序）。若未来出海另立决策，不重复"为什么没有"的考古 | 08-finding C4 |
| 继续堆 augmentor REST 端点/页面 | 81 端点 11 页面已是宽面，应转向语义/账本 | 05-别做 |
| 自动绕过人机验证/反爬 | `DEPLOY.md:47-50` 明确不在范围 | 05-别做 |
| 把 llm-lab 打包成 pip 库 | `pyproject.toml:3-5` 明确不做打包 | 05-别做 |
| laiyipao 让装备等级/星级生效 | 实测否决：攻击预算已超上限 1080 vs 1000，14/21 敌人攻击 0 | 04-别做① |
| 把"后台改关卡直接对玩家生效"当顺手修复 | 推翻 replay 前缀/平衡/双端一致，须产品决策+版本化 | 04-别做② |
| 无内容版本化前实现 burn_cloud 火区 | 所有历史战报不可重放 | 04-别做③ |
| 用 `paths:` 过滤给 PR 减负 | required check 与 paths 互斥，仓库已踩过；用 `changes` job + 聚合 gate | 06-别做① |
| `docs/work` 一刀切清理或全量迁 Git LFS | 审计证据不可重建（排除本目录，见 D4） | 06-别做② |
| 继续扩张 `check-warnings.mjs` 检查项 / `.gitignore` negation 白名单 | 19 项里 6 项无 CI、7 个脚本漏 negation；先补覆盖与自测 | 06-别做③ |
| 为"统一"而统一技术栈 | Python/Node/NumPy 各有存在理由 | 05-别做 |
| 按 WCAG 3 草案 / 有状态握手 MCP / "更多增强算子"当 augmentor 主线 | 均已被线上信号判定为过时方向 | 02-过时方向增量 |
| `git filter-repo` 重写历史瘦身 | 633 提交 / 21 tag / 多分支，破坏全部 SHA | 06-D1 |

---

## 6. 需要拍板的决策点（互斥选项 + 推荐 + 代价）

**D1 · laiyipao 内容发布管线（04#9）**
- (a) 生成器读 DB per-level override（与难度调参 #4 同机制）
- (b) 砍后台编辑 UI，运营改走生成器配置
- **推荐 (a)**；代价：必须补版本化 + 双端一致性 E2E，非顺手修复。选 (b)：运营失去自助调参。

**D2 · burn_cloud 火区（04#3）**
- (a) 先做内容版本化，季度后再上
- (b) 永久搁置该玩法
- **推荐 (a)**；代价：版本化是季度级前置，期间火区不可用。选 (b)：放弃玩法但零历史回放风险。

**D3 · CI 减负路径（06§2.1）**
- (A) workflow 内 `changes` job + 聚合 `gate`（不改 required 语义）
- (B) 开启 repo merge queue（慢 job 移至入队时跑）
- **推荐 A**；代价：重设 branch protection required 列表 + 写"paths 命中必跑"自测。选 B：串行合并吞吐损失，单人/小团队不值，且不减 job 总数。

**D4 · `docs/work` 体积治理（06-D1/C4）**
- (a) 只做"未来不新增截图"+ 保留策略（保留报告 `.md`，截图外置/压缩）
- (b) `git filter-repo` 重写历史
- **推荐 (a)**；代价：clone 仍需付现存约 325 MB。**例外（必选）**：`docs/work/cross/research/2026-12-14-next-evolution/` 内 01–09 号文件与 `README.md` 是**决策档案，清理范围排除之**；如需外置，归档到 `docs/shared/solutions/` 或外部归档而非删除——否则第一批被删的正是本路线图自己（finding C8）。

**D5 · 工具链升级节奏（02-S01/S03/S04）**
- (a) 只做 patch 级安全更新，暂缓 edition 2024 / SQLx 0.9 / SeaORM 2
- (b) 立专项分支一次性升级
- **推荐 (a)**；代价：继续背着 `rustsec-exceptions.toml` 的两个例外。选 (b)：1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性 / SeaORM 实体重生成，需独立分支逐项验证，至少季度级。

---

## 7. 风险与回滚（本版新增，落实 finding C3）

**通用原则**：每个 Now 项保留一个可 revert 的提交；语义类改动（C5/C4）加灰度 + 观测期；数据类改动（C13）必须 up/down 脚本 + 分批上线；任何"一次性删历史"（D4-b）都需要团队拍板，默认不做。

| 机会 | 主要风险 | 回滚 / 缓解方案 |
|---|---|---|
| C5 Fail loud | 依赖"失败返空、下游继续"的调用方会从静默空列表变显式错误，可能链路断裂 | **只在 `process_surface` 单 crate 灰度两处**，观察 1 个迭代的 5xx 与空列表比例；保留一行 revert commit。**619 处其余 617 处不在本次范围**，不一次性全改 |
| C4 管理面授权 | 原本靠前端隐藏的调用方加守卫后可能收 403 | 先加前后端路由对照测试确认合法调用方清单，再上后端 `Admin`；保留 revert |
| C6 SW 缓存 | 改缓存策略会让已缓存的认证响应一次性失效 | 只改缓存键策略（静态带 hash / API network-only），登出清缓存；revert 安全，无数据迁移 |
| C14 体力蒸发 | 三选一方案若选错会重复扣体力或引入新状态 | 优先 storage 恢复 token；**手动放弃路径已存在（`battle.vue:1614` / `battleabandon.go:48`），本次只补自动兜底，不重造放弃按钮**；改动前确认 R151 重取再扣体力是已知代价（`battle_token_recovery_test.go:11-21,54-63`） |
| C1 行为断言 | 改生成器可能污染生成物 | 只增断言不改生产代码；若改生成器保留原生成物 diff；用变异分数（试点 ≥60%）证明断言会失败 |
| C13 埋点闭环 | 新增表与上报端点的迁移/隐私风险 | ① 三表迁移提供 **up/down 脚本**，分批：建表 → 上报 → 回填看板；② 客户端上报失败**静默丢弃、不阻断战斗**；③ 隐私字段白名单：不采设备指纹/精确位置/`guest_token`/`Authorization`（`client.ts:185-203` 凭证键），DAU/留存/漏斗口径统一 Asia/Shanghai |
| C25 secret scanning | 误报与基线缺失 | 代码侧确认 0 命中（workflows 无 gitleaks/trufflehog/codeql/zizmor）。**【t22 实测回填 2026-12-14】Settings→Code security 实测：`secret_scanning=enabled`、`push_protection=enabled`，当前 open alerts=0（3 条历史告警全部 `resolved`），Secret scanning 无自定义 pattern（无需 in-repo 配置）——Now#9 判定已闭环，原"本稿无法从代码核实"的悬置已消除。gitleaks 作第二道线，先全历史建 baseline 再增量拦，仍属 Next** |
| C24 CI 瘦身 | `if` 漏配让真变更跳过门禁 | 保留 `pull_request` 无 paths；用**总是存在的聚合 `gate` job（`if: always()`）**兜底 required check；写"paths 命中必跑"注入式自测（同 `laiyipao-ci.yml:176-185` 范式）；先本地建基线再进 PR，避免首次就卡红主干 |
| C26/D4 docs/work | 审计证据不可重建 + 自指（路线图也是证据） | 排除 01–09 + README（见 D4 例外）；只做"未来不新增截图"，历史清理需用户同意 |
| C28 工具链升级 | 1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL / SeaORM 实体重生成 | 独立分支，edition 迁移与工具链升级拆两提交；先查 Rust 1.100.x 是否修 ICE；SQLx 0.9 全仓检索 `format!` 拼接 SQL 改常量+绑定 |

---

## 8. 证据口径与不确定性

- 03 的"前端测试总数 436/237/216"**不可复现**；本稿用 attempt5 实测（295 文件 / 205 `readFileSync` / 179 `toContain`），并以变异分数（试点 ≥60%、全量 ≥80%）替代测试计数。
- 06 的 A3"Apply migrations 4 份"已更正为 **5 份**（漏 `shared-coverage` 的 `:583`）；tracked 体积 325.4 MB vs 326.1 MB、mkdocs 141 vs 147 为口径/时点微差，不改变优先级。
- 08 抽查发现 SKIPPED 实为 **约 765 处**且分散于各 crate `tests_generated.rs`，非集中在 `parity/generated_tests.rs`（后者只有 2811 条 parity 汇总）；已在本稿 §2 C1 修正（finding C7）。
- 02 线上信号来自官方页面搜索摘要（`web_fetch` 受 SSRF 限制）；厂商调查百分比（如 MCP 49%）仅作方向参考，未作硬证据。
- 所有时长、人日、CI 时长（文档/单项目 PR 20–40min → 2–8min、warnings-gate ~1min → 6–8min）均为**按 timeout 与 job 结构的推断**，未实测；落地须先本地建基线。
- 本稿只做修订，未改任何代码、未跑测试、未清理仓库；唯一写入为本文件与同目录 `README.md`。Hindsight 在本工作区禁用，未查记忆页。

---

## 附录 A — 评审 finding 逐条处置（08-critique C1–C9）

| finding | 严重度 | 处置 | 落地位置 / 证据 |
|---|---|---|---|
| **C1** Evidence 口径自相矛盾 | blocker | **修复**：保留 §1「仅离线 ≤4」硬上限（选评审方案 a），把 8 行 Evidence 从 5 改为 4，按公式重算并全表重排：C5→4.25、C1→4.15、C13/C14/C16→4.00、C20/C21→3.35、C26→3.20；新的第 1 名变为 C4(4.40)。重写 §0 与 §2 读法，不再用"前 7 名构成 Now 主体"的错误推论 | §1、§2（28 行分数全部重算，逐行核对公式一致） |
| **C2** Now 容量超载 | major | **修复**：Now 收敛为 9 项 **15–16 人日**（逐项 2+1+3+1+1+2+2+2+1.5，2 人并行 1–2 周 = 20 人日，余量 4–5 人日；初稿写 13–15 已复核上调），C1 拆为「Now 最小切片 ≤3 人日 + Next 完成前端与变异评分」，C12 明确移 Next 序 9，C14/C25 保留 Now 并各自注明理由 | §4 Now/Next |
| **C3** Now 缺回滚/迁移方案 | major | **修复**：新增 §7「风险与回滚」，逐项给出；C5 单 crate 灰度 + revert 且明确 617 处不在范围；C13 三表 up/down + 上报失败静默丢弃 + 隐私白名单；依赖链标注回滚责任 | §7、§4 |
| **C4** i18n 未进不做清单 | minor | **修复**：不做清单新增一行，引用 `main.test.ts:88-92` 的主动移除断言，结论"单语、不做" | §5 |
| **C5** C14 证据与故障模式错配 | minor | **修复**：C14 证据拆两条——客户端内存 token 丢失（`battle.vue:1305-1307`/`battleabandon.go:21`）与服务端崩溃丢行 R151（`battle_token_recovery_test.go:11-21,54-63`）分开；Now#8 写明"手动放弃已存在，只补自动兜底" | §2 C14、§4 Now#8、§7 |
| **C6** C16 门槛当现值 | minor | **修复**：C16 证据改为 thresholds 与实测覆盖率并列（miniapp 89/82/84/90 vs 89.78/83.09/84.99/90.51；admin 79/78/84/82 vs 80.42/78.87/84.90/83.02） | §2 C16、§4 Now#4 |
| **C7** SKIPPED 765/766 | minor | **修复**：改为"约 765 处"并注明分散于各 crate `tests_generated.rs`，`parity/generated_tests.rs:13` 只记录 2811 条 parity 汇总；与 45 条 behavior 测试区分 | §2 C1、§8 |
| **C8** D4 自指矛盾 | minor | **修复**：D4 补例外——本目录 01–09 + README 保留为决策档案、清理范围排除，外置到 `docs/shared/solutions/` 而非删除 | §6 D4、§5、§7 |
| **C9** secret scanning 表述 | minor | **修复**：C25 证据补"warnings-gate.yml:41/43/51 已钉 SHA，本次只补遗留"；§7 把"核实"改为明确判定：代码侧 0 命中、GitHub 原生需在 Settings 核实且作为 Now#9 交付物回填 yes/no（本稿无法访问仓库 Settings，不虚构结论） | §2 C25、§4 Now#9、§7 |

**未拒绝任何 finding**：9 条全部修复。评审提到的草案优点（数字采集精度、证伪口径诚实、IN-FLIGHT 对齐无重复、不做清单带理由、依赖链无倒置）在本版均保留。
