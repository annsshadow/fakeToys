# 下一步进化候选清单 · round4（2026-12-21）

- 来源：全仓只读调研 + 线上检索（摘要级）。
- 前序：`docs/work/cross/audits/2026-12-18-002-evolution-roadmap.md`（round1）、`2026-12-19-001-evolution-roadmap-round2.md`（round2）。本文件是 round4。
- 排序原则：先「已有基础设施、只缺最后一环」。

## A. 仓库现状（本轮调研）

- **oa4rust**：行类型/字段清单/鉴权矩阵/死锁/丢失更新/隔离级别/取消安全等审计已多轮完成（notes 064–080）；mocked e2e 已有 login/approval/attendance/announcement/calendar/content/personal；miniapp 首批分包（laiyipao 侧）已落地；SLSA verify 脚本已落地（note 081）。
- **laiyipao**：R10 100 关基线（96/3/1，won 99/lost 1）、R11 决策记录同步、admin 逐页审计（0 真缺陷）、e2e-live 已有可触发轨。
- **augmentor**：日志血缘修复（input 不再空串）、读重试、缓存指标。
- **llm-lab / auto-checkin**：体检完成（llm-lab README 测试数过期；auto-checkin 实站验证不可本地复现）。
- **仍开放的公共项**：lint 清零链（note 083/084）、note 088 的 63 条 P1（note 134 分诊）、e2e-live 实跑、C3 字段吞噬、C10 mobile 拆分、D5 波次轮换、SLSA L3。

## B. 线上对标（2026）

| # | 来源（日期） | 要点 | 能证明 / 不能证明 |
|---|---|---|---|
| 1 | [微信小游戏 Sub-package Loading](https://developers.weixin.qq.com/minigame/dev/guide/base-ability/subPackage/useSubPackage.html?lang=en)（文档 2026-04-09） | 小游戏支持分包加载 | 能证明：分包是平台官方机制；不能证明：具体包大小收益 |
| 2 | [微信小游戏 Parallel Download](https://developers.weixin.qq.com/minigame/dev/guide/performance/perf-action-start-parallel-download.html?lang=en)（2026-07-04） | 启动阶段并行下载优化 | 能证明：官方有并行下载能力；不能证明：本仓 preloadRule 的具体提速 |
| 3 | [Flowable 2026.1 WCAG 2.2 AA](https://release.flowable.com/2026.1/features/accessibility-wcag/) | 同类 OA/工作流产品把 WCAG 2.2 AA 作为发布口径 | 能证明：同类产品在 2026 把可达性当发布标准；不能证明：本仓已达标 |
| 4 | [OutSystems: Delivering Accessible Experiences at Scale](https://www.outsystems.com/blog/posts/scaling-accessible-experiences)（2026-02-19） | 低代码平台的规模化可达性实践 | 能证明：行业在讨论可达性规模化；不能证明：具体方法适用于本仓 |
| 5 | [LLM Eval Harness parity contract](https://qaskills.sh/blog/llm-eval-harness-production-guide-2026)（2026-07-14） | 评测 harness 必须与生产路径逐层对齐 | 能证明：评测口径需 parity；不能证明：本仓 augmentor 的具体偏差 |
| 6 | [MLflow: Reproducible LLM Evaluation](https://mlflow.org/articles/llm-evaluation-harness/)（2026-09-10） | 任务定义/prompt 模板作为版本化工件 | 能证明：业界这样做；不能证明：本仓需要照搬 |

> 说明：本环境 `web_fetch` 被 SSRF 拦，以上全部为搜索摘要级证据，未逐页核实。

## C. 候选（6–10 条）

### 1. e2e-live 实跑一次并归档结果（S/M）
- 为什么现在：e2e-live job 已接线（t288）、种子与 skip 清单已有（notes 050/053），**只缺一次真实跑通**。
- 证据：`.github/workflows/oa4rust-web.yml` 的 `e2e-live`；`docs/work/oa4rust/notes/2026-12-19-050-approval-write-mocked-e2e.md`。
- 规模：M。
- 验收：dispatch 跑一次，artifact（playwright report）存在；或明确记录每条 skip 的原因。
- 冲突面：与「mocked e2e 扩面」共用 e2e 目录；需错开。

### 2. OpenAPI operation conformance 的 live 段（S/M）
- 为什么现在：脚本已有 GET 段 + 四族写段（note 034），**只缺对真后端的 live 实跑**。
- 证据：`oa4rust/frontend/scripts/openapi_operation_conformance.py`；`docs/work/oa4rust/notes/2026-12-19-034-e2e-op-conformance.md`。
- 规模：S（跑）+ M（修暴露的违规）。
- 验收：`--write-families --auth-token …` 跑一次，report.json 入库或附在 note。
- 冲突面：与 1 共用 e2e-live 环境。

### 3. 分包第二批：share 页（先解耦 ShareChallengeCard）（S/M）
- 为什么现在：首批已落地（note 055），下一批障碍已定位（share 被主包 battle.vue 直接 import）。
- 证据：`docs/work/laiyipao/notes/2026-12-19-055-miniapp-subpackage-batch1.md`；线上确认分包是官方机制（上表 #1/#2）。
- 规模：M。
- 验收：`npm test`、`type-check`、`build:h5` 全绿，且 pages.json 分包项增加。
- 冲突面：miniapp 其它在途 UI 任务。

### 4. lint 清零链（L，需专单）
- 为什么现在：已有完整基线（notes 083/084/134），且已证明「自动修复会红 23 条契约测试」。
- 规模：L。
- 验收：`pnpm lint` exit 0。
- 冲突面：数百文件，必须单 owner 分支。

### 5. C3 字段吞噬 Top-N（M，需 captain 拍板）
- 为什么现在：字段清单工具已修好（t328），DTO backlog 有成熟模式。
- 规模：M/批。
- 验收：每批 `field_inventory --check` 0 且 unused_columns 下降。
- 冲突面：与其它 DTO 收敛任务同文件。

### 6. desktop a11y 门禁（axe）落地（M）
- 为什么现在：同类产品把 WCAG AA 当发布口径（上表 #3/#4）；desktop 已有 a11y 工具函数与 sr-only 守卫。
- 规模：M。
- 验收：`pnpm test:a11y` 0（基线豁免进 exemptions）。
- 冲突面：与 R 系列测试文件重叠。

### 7. augmentor / llm-lab 评测口径对齐（S/M）
- 为什么现在：augmentor 已有 1 万余单测与质量闸；对标指出评测 harness 要与生产路径 parity（上表 #5/#6）。
- 规模：S（文档/口径）+ M（实现）。
- 验收：eval 文档或脚本产出可 diff 的指标，且注明与生产路径的对齐点。
- 冲突面：augmentor 活跃度高。

### 8. SLSA L3（L，需动发布流程）
- 为什么现在：L2 已落地 + verify 脚本（note 081），L3 只差 reusable workflow 约束。
- 规模：L。
- 验收：`gh attestation verify` 在 release 产物上通过，且构建定义由 reusable workflow 固定。
- 冲突面：动 ai-platform-cd 生产发布。

## D. 排序（已有基础设施、只缺最后一环优先）

1. **e2e-live 实跑一次**（环境全有）
2. **OpenAPI conformance live**（脚本全有）
3. **分包第二批（share）**（机制与障碍都清楚）
4. **desktop a11y 门禁**（工具函数已有）
5. **C3 Top-N**（工具已修好，需拍板）
6. **augmentor/llm-lab 评测口径**（只需对齐）
7. **lint 清零链**（基线完整但要专单）
8. **SLSA L3**（需动发布流程）

## E. 明确排除（已闭环）

- 行类型/字段清单/鉴权矩阵/死锁/丢失更新/隔离级别/取消安全等审计（notes 064–080 已完成）；
- mocked e2e 的既有批次、miniapp 首批分包、SLSA L2 verify 脚本、R10/R11 文档同步。
