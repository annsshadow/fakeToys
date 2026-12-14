# 07 · 进化路线图草案（可决策稿）

> 日期：2026-12-14 · 范围：由 `01-repo-inventory` / `02-ecosystem-signals` / `03-oa4rust-opportunities` / `04-laiyipao-opportunities` / `05-tools-opportunities` / `06-platform-opportunities` 六份报告合成。
>
> 方法：只做合并、聚类、打分、排序与排期；**不新增任何未被 01–06 支撑的机会**。每条机会标注来源编号（`Sxx`=02 生态信号，`Oxx/#x`=03–06 各报告条目，`Axx/Bxx/Cxx/Dxx/Exx/Fxx`=06 平台条目）。所有时长/人日为报告中的**推断值**，未实测。
>
> 口径提醒：02 的线上信号经官方页面搜索摘要取得（`web_fetch` 直连被环境 SSRF 拦截），未核实数字未作事实引用；03 的前端测试总数口径在 attempt 5 被证伪（原文 436/237/216 → 实测 295 文件/205 `readFileSync`/179 `toContain`），凡涉及"测试数"一律改用实测并重定义为变异分数；06 的 A3 migration 份数已由 4 更正为 5。Hindsight 在本工作区禁用，未查记忆页。

---

## 0. 一页结论（TL;DR）

- **最高性价比的一批**都是"小改动 + 高确定性"：错误吞噬改 Fail loud、管理面后端授权、覆盖率棘轮回补、战斗中断体力蒸发、SW 缓存认证 GET 串号——单项 1–2 天，且证据全部离线可复现。
- **两个必须先立的地基**：① oa4rust 测试/门禁"说真话"（双 50 行为测试试点，7–11 人日）——它是所有后续 oa4rust 重构的安全网；② laiyipao 客户端埋点闭环（≈6 人日）——它是终局内容、SLO、留存的度量前置。
- **平台侧**先做"少跑 job"（`changes` job + 聚合 gate）和供应链最低线（钉 SHA、dependabot github-actions、secret scanning 双线），都不碰业务代码。
- **高风险、需拍板**的都放 Later：edition 2024 / SQLx 0.9 / SeaORM 2 / Go 1.27 升级、shared 上帝 crate 拆分、`docs/work` 历史瘦身、内容版本化与 burn_cloud。
- **已经在做的 8 项倡议不复立项**，只写"加速 / 收尾 / 加码"（见 §5）。

---

## 1. 量规与权重

四项均取 1–5 分，`Effort`/`Risk` 在计分中**反向归一**（越省力/越安全分越高）：

```
Score = 0.40×Impact + 0.25×(6−Effort) + 0.20×Evidence + 0.15×(6−Risk)   # 结果落在 1–5
```

| 维度 | 含义 | 权重 | 理由 |
|---|---|---|---|
| Impact | 对用户/维护者的实际价值 | 40% | 目标是"下一步进化最好"，价值优先 |
| Effort | 实现成本（1 最省力） | 25% | 团队容量有限，低成本项优先兑现 |
| Evidence | 线上线下交叉验证强度 | 20% | 抑制投机性立项；单源证据降权但不否决 |
| Risk | 破坏性/回滚难度（1 最安全） | 15% | 公开仓库 + 多子项目，优先可回滚项 |

`Evidence` 打分口径：5=离线实测+线上信号互证；4=离线多点实测或单点实测+弱线上信号；3=单一报告内多证据但未交叉复核；2=单点观察；1=推断。标注"仅离线证据"的项其 Evidence 上限为 4。

---

## 2. 机会总账（合并重复项，每条 ≤3 条最硬证据）

| ID | 合并后机会 | 来源编号 | 主题 | 最硬证据（≤3） | 证据类型 |
|---|---|---|---|---|---|
| C1 | 测试/门禁说真话：契约读源码→行为断言 + 无库硬失败 + 6 项生成物门禁进 CI + 门禁自测 | 03#12、03#17、06-A7、06-B1、06-B4 | 工程质量 | 205 `readFileSync`/179 `toContain`（attempt5 实测）；parity 2811 条只断言非 404 + 766 SKIPPED + 88 DB 测试无库静默通过；6 项生成物检查 CI 零命中 | 仅离线证据 |
| C2 | oa4rust API/MCP 面收敛：路由分类 + 工具收敛 50–100 + 非回环强制鉴权、禁 mock 回退 | 03#4、02-T01/B4 | 安全与供应链 | 3302 处 `.route()` / 3294 MCP 工具 vs 前端约 323 端点；MCP 默认无 key、非回环只 warn、无 `DATABASE_URL` 回退 mock；线上 MCP 2026-07-28 无状态规范待适配 | 离线+线上 |
| C3 | 字段吞噬治理：巨型文件按子域拆 + Top20 typed DTO + 字段清单快照 | 03#2、01-open-value A2、01-IN-FLIGHT③ | 工程质量 | 562 处 `Json<Value>` / 7562 处 `Value`；processplatform 29,728 行；后端 SELECT 17–22 列只序列化 3 字段 | 仅离线证据 · IN-FLIGHT |
| C4 | oa4rust 管理面后端授权补齐（真实越权读面） | 03#7、01-open-value A3 | 安全与供应链 | `/log/list` 只前端判 admin；`requires_admin` 只覆盖写前缀；`rbac.rs` 兜底 `Authenticated` | 仅离线证据 |
| C5 | 错误吞噬改 Fail loud（`legacy_success` 619 处） | 03#5、AGENTS.md | 工程质量 | `process_surface/lib.rs:21/:34` 池失败/SQL 失败返空数组；全 workspace `legacy_success` 619 处；一天可完成 | 仅离线证据 |
| C6 | SW 缓存认证 GET 串号修复 | 03#14 | 安全与供应链 | `sw.js:22-34` 对所有 GET `cache.put`（含 Authorization/Cookie）；退出登录不清；缓存键不含用户身份 | 仅离线证据 |
| C7 | oa4rust shared 上帝 crate 可逆拆分 | 03#1 | 工程质量 | 65/71 crate 依赖、15,118 行；`lib.rs:26/:34` 测试替身无条件公开 | 仅离线证据 |
| C8 | oa4rust 数据模型治理（squash 基线 + 唯一编号 lint + 关键 FK + 回滚） | 03#6 | 工程质量 | 227 迁移 / 391 表 / 仅 12–13 外键 / 107 组重复编号；`migrate.rs` 只执行正向 | 仅离线证据 |
| C9 | 设计系统四层收敛到 `o2-design.css` 唯一令牌源 | 03#13 | 性能与体验 | `o2-design.css` 被用 555 次；Naive UI 只空 Provider、UnoCSS 空转、Tailwind 几乎未用 | 仅离线证据 |
| C10 | mobile/SDK 双运行时拆分（拆 SDK core + Vue bindings，不升 mobile Vue） | 03#15、02-S05 | 平台与交付 | 3 个 Vue 副本 / 2 个 Pinia 大版本；`pnpm-workspace.yaml:53-72` 记 Vue 3.5 致 uni-app H5 白屏；线上 uni-app 版本体系未确证 | 离线+线上 |
| C11 | 可观测性与性能基线（OTLP + DB 池/5xx/慢 SQL 告警 + p95 预算 + LIMIT） | 03#10、03#11、02-T02、04#8 | 平台与交付 | 只 2 个 HTTP 指标、无告警；617 处无 LIMIT 查询；线上 OTel 语义约定成熟 | 离线+线上 |
| C12 | a11y 门禁（axe-core + WCAG 2.2，修 H5 亮/暗色违例） | 03#16、04#16、02-T04 | 性能与体验 | H5 亮色 6 类违例、焦点 1.0/主按钮 1.67/暗色标题 1.37；线上 axe-core/WCAG 2.2 工具链成熟（WCAG 3 仍是草案，不做） | 离线+线上 |
| C13 | laiyipao 客户端埋点闭环（三表 + 单一出口批量上报 + 10 事件） | 04#21 | 产品与玩法 | 全目录 grep 零埋点；DAU 由 `stats.go:333-368` 从战报反推、30 天 prune 后即删 | 仅离线证据（线上小程序市场规模未验证） |
| C14 | laiyipao 战斗中断体力蒸发修复 | 04#1 | 产品与玩法 | `battle.vue:1307` 每进战斗页 `startBattle` 扣体力；凭证只内存、刷新/杀进程丢失；`battle_token_recovery_test.go:11-21,27-84` | 仅离线证据 |
| C15 | laiyipao 终局/周期内容（每日/周常/邮件，最小闭环） | 04#2、02-C02/B8 | 产品与玩法 | 100 关后无每日/每周/赛季/活动/邮件；`seed.go` 固定 12 任务；线上同类仍是 demo 层（差异化反证成立） | 离线+线上 |
| C16 | laiyipao 覆盖率 ratchet 回补 | 04#17、05-B6 | 工程质量 | miniapp 现值 89/82/84/90 vs 注释曾 94.35/89.95/93.32/95.26；admin 现值 79/78/84/82 vs 曾 92+；下调一个半月未回补 | 仅离线证据 |
| C17 | laiyipao 浏览器端到端 + 真机基线 + 双引擎差分 fuzz | 04#13、04#19、04#18、02-T07 | 工程质量 | `e2e.ps1` 只 API 级、CI miniapp job 无浏览器；无 `func Fuzz`、靠 19.9 MB 固定向量；线上服务端权威/回放校验原则 | 离线+线上 |
| C18 | laiyipao 单实例假设解除 + 结算 SLO/压测 + 告警/CD | 04#7、04#8、04#11、04#22 | 平台与交付 | 限流/熔断/看板缓存全进程内（`middleware.go:876-879,1025-1043`）；`cmd/loadtest` 仅单 URL；`METRICS_ENABLED=false`、无 CD | 仅离线证据（触发式） |
| C19 | augmentor 真实语义嵌入 + token/费用账本 + 降级可见 | 05-A1、05-A2、05-A6、02-C03/T08 | AI 能力 | `semantic.py:17-21` 用 `zlib.crc32` 伪语义；Web 明写"按 token 计费"却无 token 计数（`DataManagement.tsx:502`）；线上 DataDesigner v0.10.0 转向校验 | 离线+线上 |
| C20 | augmentor/augmentor 侧部署形态 + Web key 边界 + 面板隐私 | 05-A4、05-A5、05-B5、05-A8 | 安全与供应链 | `docker-compose.yml:52-54 replicas:1`；`api.ts:188-202` localStorage 明文 key；`server.ts:146-167` `/screenshots` 无 token 直出；`DEPLOY.md:5` 写主机名 | 仅离线证据 |
| C21 | auto-checkin 事件驱动等待 + 结构化失败分类 + 截图隐私 | 05-B1、05-B2、05-B5、05-B8 | 开发者体验 | 大量 `waitForTimeout(1500/2000/3000/4500)`；`types.ts:47-66` 只四态+自由文本；`/screenshots` 含账号余额邮箱；`DEPLOY.md:5` 主机名 | 仅离线证据 |
| C22 | llm-lab 讲义代码同步 + CI + 现代 LLM 块 | 05-C1、05-C3、05-C5、02-C04/B7 | AI 能力 | `README.md:23` 讲 RoPE 但 `minigrad/nn.py:204-221` 用学习式绝对位置；9 个 workflow 无 llm-lab；线上 LLMs-from-scratch 新增注意力变体章节 | 离线+线上 |
| C23 | 跨项目运行记录 schema（run record JSONL）+ 依赖治理 | 05-D1、05-D3、05-D6 | 开发者体验 | 三项目只文本日志、无 `/metrics`、无运行产物；`DEPLOY.md` 主机名；无最小/可选/重依赖矩阵 | 仅离线证据 |
| C24 | CI 瘦身：`changes` job + 聚合 gate + reusable workflow 抽 PG + 4 静态 job 合并 | 06-A2、06-A3、06-A5、06-attempt5§2.1-2.2 | 平台与交付 | 每 PR 17–18 job；postgres service 6 份 / Rust 1.98.1 硬编码 7 处；composite 不能声明 `services`（须 reusable workflow） | 离线+线上（生态最佳实践） |
| C25 | 供应链与发布安全：钉 SHA + dependabot actions + secret scanning 双线 + 全依赖审计 + Python 锁 + SBOM | 06-A1、06-E1、06-E2、06-E3、06-E5、06-E6、02-T03 | 安全与供应链 | 6 处浮动 tag 全在 `docs.yml`（唯一带 `pages:write`）；dependabot 无 `github-actions` 生态；无 secret scanning（workflows 零命中）；Python 全区间无锁 | 离线+线上 |
| C26 | 文档站与仓库卫生：MkDocs 遗留标注/删除 + STRUCTURE 去重 + 保留策略 + `.gitignore` 反选 + 包管理归一 | 06-C1、C2、C4、D1、D2、D3、D4、01-§五 | 文档与社区 | `mkdocs.yml` 141 行遗留 + `gh-pages` 死分支 + `.venv-docs` 87 MB；`docs/work/laiyipao` 228.7 MB 占七成；`.gitignore` 7 个脚本漏 negation；根 3 份包管理文件 | 仅离线证据 |
| C27 | DX 协作治理：CONTRIBUTING/SECURITY/PR 模板 + 根任务运行器 + 版本策略 | 06-F1、F2、F3、F4、05-D4 | 开发者体验 | 无 CONTRIBUTING/CHANGELOG/SECURITY/CODEOWNERS；7 套工具链无根 runner；21 个 tag 全是 `archive/*` | 仅离线证据 |
| C28 | 工具链升级：Rust 1.100.x/edition 2024 + SQLx 0.9/SeaORM 2 + Go 1.27.5 + patch bumps | 02-S01、S03、S04、S05、02-attempt5 B1/B2/B3 | 平台与交付 | `rust-version 1.85` 满足但 1.99 触发 openapi crate ICE、rustfmt 1186 hunk；本仓 sqlx 0.8/sea-orm 1.0 vs 线上 0.9.1/2.0.4；线上官方版本确认 | 离线+线上 |

> 去重说明：`06-A7`（形式主义门禁）与 `03#17` 同源已并入 C1；`02-T02` 与 `03#10/04#8` 的可观测性合并为 C11；`05-D6` 与 `06-C1` 的密钥/主机名治理并入 C20/C23；`06-E3` 与 `06-A1` 的 pin 主题并入 C25。`01` 主要作为底账与 IN-FLIGHT 来源，未单独产生新机会。

---

## 3. 主题聚类

| 主题 | 收录机会 | 主线判断 |
|---|---|---|
| 产品与玩法 | C13、C14、C15 | 埋点先行 → 修中断体验 → 补终局内容；不碰装备等级/星级（实测否决） |
| AI 能力 | C19、C22 | 从"堆端点/堆算子"转向真语义、账本、现代 LLM 教学块 |
| 工程质量 | C1、C3、C5、C8、C16、C17 | 先让断言能失败、日志不撒谎，再谈结构性重构 |
| 性能与体验 | C9、C12 | 令牌源唯一化 + a11y 门禁，成本可控 |
| 平台与交付 | C10、C11、C18、C24、C28 | CI 减负与可观测性同源；工具链升级高风险隔离 |
| 文档与社区 | C26、C27 | 单一真值源 + 治理文件，删除类需拍板 |
| 安全与供应链 | C2、C4、C6、C20、C25 | 公开仓库最低线 + 真实越权面优先 |
| 开发者体验 | C21、C23 | 运行记录 schema 是三项目可观测性的共同地基 |

---

## 4. 评分与排序

按 §1 公式计算，`Score` 越高越优先；"仅离线证据"已按口径降权并在末列显式标注。

| 排名 | ID | 机会 | Impact | Effort | Risk | Evidence | Score | 证据覆盖 |
|---|---|---|---|---|---|---|---|---|
| 1 | C5 | 错误吞噬改 Fail loud | 4 | 1 | 2 | 5 | **4.45** | 仅离线证据 |
| 2 | C4 | 管理面后端授权 | 5 | 2 | 2 | 4 | **4.40** | 仅离线证据 |
| 3 | C1 | 测试/门禁说真话 | 5 | 3 | 2 | 5 | **4.35** | 仅离线证据 |
| 4= | C13 | laiyipao 埋点闭环 | 5 | 3 | 3 | 5 | **4.20** | 仅离线证据 |
| 4= | C14 | 战斗中断体力蒸发 | 4 | 2 | 2 | 5 | **4.20** | 仅离线证据 |
| 4= | C16 | 覆盖率 ratchet 回补 | 3 | 1 | 1 | 5 | **4.20** | 仅离线证据 |
| 7 | C6 | SW 缓存认证 GET 串号 | 4 | 2 | 2 | 4 | **4.00** | 仅离线证据 |
| 8= | C2 | API/MCP 面收敛 | 5 | 4 | 3 | 5 | **3.95** | 离线+线上（MCP 无状态规范） |
| 8= | C19 | augmentor 语义+token 账本 | 4 | 3 | 2 | 5 | **3.95** | 离线+线上（DataDesigner） |
| 8= | C25 | 供应链与发布安全 | 4 | 3 | 2 | 5 | **3.95** | 离线+线上（SBOM/SLSA） |
| 11 | C24 | CI 瘦身 | 4 | 3 | 3 | 5 | **3.80** | 离线+线上 |
| 12= | C11 | 可观测性/性能基线 | 4 | 3 | 2 | 4 | **3.75** | 离线+线上（OTel） |
| 12= | C12 | a11y 门禁 | 3 | 2 | 1 | 4 | **3.75** | 离线+线上（axe/WCAG2.2） |
| 12= | C15 | 终局/周期内容 | 5 | 4 | 3 | 4 | **3.75** | 离线+线上（同类 demo 反证） |
| 12= | C17 | E2E+真机+差分 fuzz | 4 | 3 | 2 | 4 | **3.75** | 离线+线上（反作弊原则） |
| 12= | C27 | DX 协作治理 | 3 | 2 | 1 | 4 | **3.75** | 仅离线证据 |
| 17= | C20 | augmentor 部署+隐私 | 4 | 4 | 3 | 5 | **3.55** | 仅离线证据 |
| 17= | C21 | auto-checkin 事件+失败+隐私 | 3 | 3 | 2 | 5 | **3.55** | 仅离线证据 |
| 17= | C22 | llm-lab 讲义+CI+现代块 | 3 | 3 | 2 | 5 | **3.55** | 离线+线上（教学新章节） |
| 20 | C26 | 文档站+仓库卫生 | 3 | 3 | 3 | 5 | **3.40** | 仅离线证据 |
| 21= | C3 | 字段吞噬（IN-FLIGHT） | 4 | 4 | 3 | 4 | **3.35** | 仅离线证据 · IN-FLIGHT |
| 21= | C23 | run record + 依赖治理 | 3 | 3 | 2 | 4 | **3.35** | 仅离线证据 |
| 23 | C9 | 设计系统收敛 | 3 | 3 | 3 | 4 | **3.20** | 仅离线证据 |
| 24 | C18 | 单实例/SLO/CD（触发式） | 3 | 4 | 3 | 4 | **2.95** | 仅离线证据 |
| 25= | C8 | 数据模型治理 | 3 | 4 | 4 | 4 | **2.80** | 仅离线证据 |
| 25= | C10 | mobile/SDK 运行时拆分 | 3 | 4 | 4 | 4 | **2.80** | 离线+线上 |
| 27 | C28 | 工具链升级 | 3 | 5 | 5 | 5 | **2.60** | 离线+线上（官方版本） |
| 28 | C7 | shared 上帝 crate 拆分 | 3 | 5 | 4 | 4 | **2.55** | 仅离线证据 |

**读法**：前 7 名是"高价值 + 低摩擦"，构成 Now 的主体；8–19 名构成 Next；20 名以后多为结构性/高风险/触发式，进 Later 或需拍板。注意 C2/C25 分数靠 Evidence 拉高——它们的线上信号（MCP 规范、SBOM/SLSA）是方向性验证，不是对本仓改动成败的直接证明。

---

## 5. 与"进行中倡议"对齐（IN-FLIGHT，不重复立项）

| 进行中倡议（来自 01） | 关联机会 | 建议动作 | 不重复立项的边界 |
|---|---|---|---|
| ① oa4rust 三端全生命周期闭环（master-plan 2026-12-09-001，status plan-for-implementation rev1，七维递归 R0→R4 + 连续 3 轮零发现收敛） | C1、C2、C3 | **加码**：把 C1 的双 50 行为试点作为该闭环 R 层的"真覆盖"验收门禁 | 不再新建"覆盖率专项"，试点并入现有递归 |
| ② oa4rust IA 百轮（2026-12-07-001，分支 ia-business-rebuild-100r） | C3 | **收尾**：字段吞噬 Top10 完成后以 typed DTO 快照收口 | 不新开 IA 轮次 |
| ③ oa4rust 后端字段吞噬 / IA 下一目标（notes 2026-12-07-001，SELECT 17–22 列只序列化 3 字段，未实施） | C3 | **加速**：与 C1 行为断言同批做，防止改字段时断言失效 | 不重做字段清单盘点 |
| ④ oa4rust 三端重构路线图（2026-12-07-001，Blocker/High） | C2、C7、C9、C10 | **对齐**：C2 的路由分类与 C7/C9/C10 的结构改动排入该路线图既有槽位 | 不另起"重构路线图"文档 |
| ⑤ augmentor 全栈优化（2026-11-08-002，status active） | C19、C20 | **收尾**：把 token 账本作为该倡议的可度量产出 | 不再新增 REST 端点/页面（已 81 端点 11 页面） |
| ⑥ laiyipao 逐轮审计 round 1–124（447 篇） | C13、C14、C16 | **转化**：审计结论转执行项；不再产出第 125 轮同类审计 | 审计数量不是目标 |
| ⑦ open-value backlog 批 A/B/C | C3(A2)、C4(A3)、C5、C15(C1 决策) | **并入**：沿用 backlog 的 A/B/C 编号与触发条件，不新建 ledger | 不重写 backlog |
| ⑧ laiyipao 文档站 P6–12 余项 | C26、C27 | **收尾**：P6–12 完成后并入 C26 保留策略，不再单独追 | 不新建文档站专项 |

---

## 6. 三时间层与依赖顺序

### Now（1–2 周，纯执行、无需架构决策）

| 序 | 机会 | 起步动作 | 理由 |
|---|---|---|---|
| 1 | C5 Fail loud | 改 `legacy_success` 619 处中 `process_surface` 两处池/SQL 失败返回值 | 1 天、收益确定、无依赖 |
| 2 | C16 覆盖率回补 | 把 miniapp/admin 四组阈值改回注释里的历史值 | 1 天、纯配置 |
| 3 | C22 的 CI 部分 | 加 `llm-lab-ci.yml`（ruff + pytest，torch 可选） | 1 天、低成本补齐 |
| 4 | C27 治理文件 | CONTRIBUTING/SECURITY/PR 模板三份 | 2 天、零代码风险 |
| 5 | C4 管理面授权 | `/log/list` 后端显式 `Admin` + 前后端路由对照测试 | 真实越权读面，2 天 |
| 6 | C6 SW 缓存 | API 改 network-only、只缓存带 hash 静态产物、登出清缓存 | 隐私串号，2 天 |
| 7 | C14 体力蒸发 | storage 恢复 token / `onUnload` abandon / `GET /battle/current` 三选一 | 2 天，用户可感知 |
| 8 | C12 a11y 门禁 | Playwright 接 axe-core（先修焦点 1.0 / 主按钮 1.67） | 2 天、线上工具成熟 |
| 9 | C25 低成本安全项 | docs.yml 6 处钉 SHA + dependabot `github-actions` + 核实 GitHub 原生 secret scanning | 1–2 天，公开仓库最低线 |
| 10 | C1 双 50 试点启动 | 后端 45 条 behavior_tests + 前端 R41 接生成器 behavior 注入 | 7–11 人日；**启动+首批真覆盖数据**落在本层，全量在 Next |

**依赖**：1–4 可并行（互相独立）；5–8 各自独立但有代码改动，需各自回归；9 是 10 之外的安全基线；10 必须在 C2/C3 任何 oa4rust 重构之前拿到首批变异分数（目标试点 ≥60%）。

### Next（1–2 月，需协调但已有方案）

| 序 | 机会 | 前置依赖 | 理由 |
|---|---|---|---|
| 1 | C13 埋点闭环 | 无 | ≈6 人日，是 C15/C18 的度量前置，必须最先 |
| 2 | C1 试点→Top200 人工标注 | 本层序 1 已启动 | 双 50 通过后扩面；全量 60–90 人日不建议做 |
| 3 | C2 API/MCP 收敛 | C1 试点安全网 | 需行为断言防止收敛时误伤端点 |
| 4 | C19 语义+token 账本 | C5 的 Fail loud 口径 | 与 05-A1/A2 试点方案直接对应 |
| 5 | C23 run record schema | 无 | 从 auto-checkin 起步 ≈5 人天，是 C11 数据源 |
| 6 | C11 可观测性/性能 | C23 | 有运行记录后才谈 DB 池/5xx/慢 SQL 告警 |
| 7 | C17 E2E+真机+fuzz | C13 | 有埋点后冒烟用例才知道该测什么 |
| 8 | C15 终局内容 | C13 | 用埋点验证 D1/D7/D30，避免盲做 |
| 9 | C24 CI 瘦身 | 无（可与 1–8 并行） | `changes` job + 聚合 gate + reusable PG；先本地建基线再进 PR |
| 10 | C25 剩余（gitleaks 基线 + npm/pip-audit + Python 锁） | C24（减少 PR 噪音） | 基线接入避免第一次就卡红主干 |
| 11 | C20/C21 工具隐私与事件驱动 | 无 | 各自 3–4 天，独立可并行 |
| 12 | C9 设计系统收敛 | C12 | 令牌唯一化后再删空 Provider |

**依赖链**：`C13 → C15 / C17 / C18`；`C1 → C2 / C3`；`C23 → C11`；`C12 → C9`；`C24 → C25(剩余)`。C24 与 C25(低成本部分) 已在 Now 起步。

### Later（季度级，高风险或需拍板）

| 机会 | 触发条件 / 前置决策 | 理由 |
|---|---|---|
| C3 字段吞噬全量 | IN-FLIGHT②③ 收尾 + C1 安全网 | 结构改动需行为断言兜底 |
| C28 工具链升级 | 决策 D5；独立分支，edition 迁移与工具链升级拆两提交 | 1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性；高风险 |
| C7 shared 拆分 / C8 数据模型治理 | C3 完成后 | 共享 65/71 crate，先有 DTO 快照再拆 |
| C10 mobile/SDK 运行时拆分 | 决策 D5 的 uni-app 版本结论 | 白屏教训在前，禁止直接升 mobile Vue |
| C18 单实例/SLO/CD | DAU 上千或滚动发布（触发条件未到） | 当前单实例够用，提前做是过度工程 |
| C26 docs/work 历史清理 | 决策 D4 | 审计证据不可重建，删除需用户同意 |
| burn_cloud / 内容版本化 | 决策 D2 | 无版本化会毁掉全部历史战报回放 |

---

## 7. 不做清单（每项给出理由与来源）

| 不做 | 理由 | 来源 |
|---|---|---|
| 拆 71 crate 成微服务 | 共享单 PG / shared / 迁移未解，成本爆炸 | 03-别做① |
| 前端补齐 3285 端点追 legacy 全功能 | 约 90% 无 UI 消费者 | 03-别做② |
| 升 mobile Vue 3.4 / Pinia 2 到 SDK 版本 | 实测 Vue 3.5 致 uni-app H5 白屏；应拆 core 而非升版本 | 03-别做③、02-S05 |
| 继续堆 augmentor REST 端点/页面 | 81 端点 11 页面已是宽面，应转向语义/账本 | 05-别做 |
| 自动绕过人机验证/反爬 | `DEPLOY.md:47-50` 明确不在范围 | 05-别做 |
| 把 llm-lab 打包成 pip 库 | `pyproject.toml:3-5` 明确不做打包 | 05-别做 |
| laiyipao 让装备等级/星级生效 | 实测否决：攻击预算已超上限 1080 vs 1000，14/21 敌人攻击 0 | 04-别做① |
| 把"后台改关卡直接对玩家生效"当顺手修复 | 推翻 replay 前缀/平衡/双端一致，须产品决策 + 版本化 | 04-别做② |
| 无内容版本化前实现 burn_cloud 火区 | 所有历史战报不可重放 | 04-别做③ |
| 用 `paths:` 过滤给 PR 减负 | required check 与 paths 互斥，仓库已踩过；用 `changes` job + 聚合 gate | 06-别做① |
| `docs/work` 一刀切清理或全量迁 Git LFS | 审计证据不可重建 | 06-别做② |
| 继续扩张 `check-warnings.mjs` 检查项 / `.gitignore` negation 白名单 | 19 项里 6 项无 CI、7 个脚本漏 negation；先补覆盖与自测 | 06-别做③ |
| 为"统一"而统一技术栈 | Python/Node/NumPy 各有存在理由 | 05-别做 |
| 按 WCAG 3 草案 / 有状态握手 MCP / "更多增强算子"当 augmentor 主线 | 均已被线上信号判定为过时方向 | 02-过时方向增量 |
| `git filter-repo` 重写历史瘦身 | 633 提交 / 21 tag / 多分支，破坏全部 SHA | 06-D1 |

---

## 8. 需要拍板的决策点（互斥选项 + 推荐 + 代价）

**D1 · laiyipao 内容发布管线（04#9）**
- (a) 生成器读 DB per-level override（与难度调参 #4 同机制）
- (b) 砍掉后台编辑 UI，运营改走生成器配置
- **推荐 (a)**；代价：必须补版本化 + 双端一致性 E2E，非顺手修复。选 (b) 代价：运营失去自助调参。

**D2 · burn_cloud 火区（04#3）**
- (a) 先做内容版本化，季度后再上
- (b) 永久搁置该玩法
- **推荐 (a)**；代价：版本化是季度级前置，期间火区不可用。选 (b) 代价：放弃该玩法但零历史回放风险。

**D3 · CI 减负路径（06-attempt5 §2.1）**
- (A) workflow 内 `changes` job + 聚合 `gate`（不改 required 语义）
- (B) 开启 repo merge queue（慢 job 移至入队时跑）
- **推荐 A**；代价：重设 branch protection required 列表 + 写"paths 命中必跑"自测。选 B 代价：串行合并吞吐损失，单人/小团队不值；且不减 job 总数。

**D4 · `docs/work` 体积治理（06-D1/C4）**
- (a) 只做"未来不新增截图"+ 保留策略（保留报告 .md，截图外置）
- (b) `git filter-repo` 重写历史
- **推荐 (a)**；代价：clone 仍需付现存 325 MB。选 (b) 代价：破坏全部 SHA（633 提交/21 tag/多分支），协作中断。

**D5 · 工具链升级节奏（02-S01/S03/S04）**
- (a) 只做 patch 级安全更新，暂缓 edition 2024 / SQLx 0.9 / SeaORM 2
- (b) 立专项分支一次性升级
- **推荐 (a)**；代价：继续背着 `rustsec-exceptions.toml` 的两个例外。选 (b) 代价：1.99 ICE / rustfmt 1186 hunk / SQLx 动态 SQL 破坏性 / SeaORM 实体重生成，需独立分支逐项验证，至少季度级。

---

## 9. 证据口径与不确定性

- 03 的"前端测试总数 436/237/216"**不可复现**；本稿一律采用 attempt 5 实测（295 文件 / 205 `readFileSync` / 179 `toContain`），并建议用变异分数（试点 ≥60%、全量 ≥80%）替代测试计数。
- 06 的 A3"Apply migrations 4 份"已更正为 **5 份**（漏 `shared-coverage` 的 `:583`）；tracked 体积 325.4 MB vs 326.1 MB、mkdocs 141 vs 147 行为口径微差，不改变任何优先级。
- 02 的线上信号来自官方页面搜索摘要（`web_fetch` 受 SSRF 策略限制）；厂商调查百分比（如 MCP 49%）仅作方向参考，未作为本仓决策的硬证据。
- 所有时长、人日、CI 时长（文档/单项目 PR 20–40min → 2–8min、warnings-gate ~1min → 6–8min）均为**按 timeout 与 job 结构的推断**，未在 CI 实测；落地时须先本地建基线。
- 本稿只做综合，未改任何代码、未跑测试、未清理仓库；唯一写入为本文件。Hindsight 在本工作区禁用，未查记忆页。
