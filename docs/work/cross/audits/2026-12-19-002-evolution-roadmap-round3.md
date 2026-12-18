# fakeToys 演进路线图 · 第三轮（2026-12-19）

- 任务：t372（只读设计）
- 排序原则：业务闭环完整性 > 空实现/假交互 > 可用性 > 稳定性 > 工程质量
- 上限 12 项；本轮列 **9 项**（宁缺毋滥）
- 来源：
  - [`2026-12-19-001-evolution-roadmap-round2.md`](./2026-12-19-001-evolution-roadmap-round2.md)（round2 路线图与执行追踪 §7）
  - 线上对标：[`2026-12-18-laiyipao-online-benchmark.md`](../research/2026-12-18-laiyipao-online-benchmark.md)、
    [`2026-12-18-augmentor-online-benchmark.md`](../research/2026-12-18-augmentor-online-benchmark.md)
    （仓库里只有这两份；oa4rust 没有独立对标文档，第三份口径取 round2 §2）
  - 各子项目 notes：最近一周的笔记（laiyipao 赛季设计/留存/体力、augmentor 指标/数据集卡/版本寻址/模糊测试、
    oa4rust DTO 批次/审计/e2e-live），以及 `docs/work/oa4rust/audits/2026-12-19-001`（t367 只读审计）
- 在途单（写本文时）：t364 augmentor 普查守卫重钉、t369 赛季服务端实施、t370 oa4rust web 可用性、
  t371 laiyipao admin 可用性、t373 oa4rust 前后端契约对账

## §0 本轮已核实、不再列的方向

| 方向 | 现状 | 证据 |
|---|---|---|
| 留存 cohort 计算 + admin 接口 | 已落地 | `laiyipao/server/internal/service/retention.go`、`GET /api/v1/admin/retention`（t352） |
| 留存后台页 | 已落地 | `laiyipao/admin/src/views/RetentionView.vue`（t360） |
| 赛季服务端框架 | 已存在/在途 | `laiyipao/server/internal/service/season.go`、`routes.go:421-422`；t369 按设计 note 补齐迁移与 scope |
| augmentor `/metrics`、数据集卡、版本内容寻址 | 已落地 | round2 §7 的 t357/t362/t366；`augmentor/api/routes/metrics.py`、`augmentor/augmentor/dataset_card.py`、`versioning.py` |
| 前端 a11y 最小轨 | 已落地 | `oa4rust/tests/a11y/pages.a11y.test.ts`（t312） |
| shared 覆盖率地板 | 已定案维持 92.5 | `docs/work/oa4rust/notes/2026-12-18-003-shared-coverage-floor-rationale.md` |

## §1 清单

### 1. laiyipao 赛季后台 UI（EconomyView 赛季区）

- **子项目**：laiyipao
- **问题依据**：服务端已有 `adm.Get("/seasons")` / `adm.Put("/seasons/:id")`（`laiyipao/server/internal/httpapi/routes.go:421-422`），
  但 `laiyipao/admin/src` 里 0 处 season 引用（`router/index.ts` 无路由、`EconomyView.vue` 无区块）——
  运营能调接口却看不到/改不了赛季，赛季开关只能靠 curl。设计 note §2.3 明确要求前端在 EconomyView 加赛季区。
- **可证伪验收**：新增 admin 组件测试：mock `/admin/seasons` 返回 2 条 → 列表渲染 code/起止日/enabled；
  点「启用」发出 `PUT /admin/seasons/:id` 且 body 恰为 `{enabled:true}`；空态/请求失败有可读提示。
  反证：删掉按钮或把 body 字段写错 → 对应用例红；`pnpm --filter laiyipao-admin type-check` exit 0。
- **工作量**：S（0.5–1 天，设计 note §4 估）
- **冲突**：与 t369 同域（它做服务端与后台 API）；admin UI 可在其接口定型后并行。t371 正在 `laiyipao/admin/`，
  文件级可能冲突（`views/EconomyView.vue`、`router/index.ts`），派单时要指定错开。
- **性质**：已知但未做（设计 note §2.3/§4）

### 2. augmentor 合成数据闭环：验证器 + held-out 去污染 + provenance

- **子项目**：augmentor
- **问题依据**：`augmentor/augmentor/pipeline.py:185`（单轮变体提示）、`:275`（只按质量分过滤）；
  `augmentor/augmentor/leakage.py:315` 的 LeakageDetector 只做「两份本地数据集」比对；
  全仓 grep `decontam|held_out|heldout` 0 命中 → 没有对公开评测集的去污染，也没有验证器回路。
- **可证伪验收**：给一份种子，其中 3 条与 held-out 集逐字/近似重复 ⇒ 运行后产物里零重复，报告列出
  `dropped_by_decontamination` 条数与来源集名；去掉验证器（注入）⇒ 那 3 条当场出现；无模型时报告显式降级而不是静默 0。
- **工作量**：M
- **冲突**：无（版本内容寻址 t366 已完成，是其前置）。
- **性质**：新发现（对标文档候选 1；round2 未收）

### 3. augmentor LLM-as-judge 质量维度（rubric + 理由 + 位置交换校准）

- **子项目**：augmentor
- **问题依据**：`augmentor/augmentor/quality.py:279` 的 score 维度只有语义相似度/相关性/多样性（同文件 `:48-50`），
  没有「答得对不对/格式/幻觉」维，也没有理由文本与成对比较。
- **可证伪验收**：固定 rubric 下同一对样本交换 A/B 位置两次 ⇒ 判决一致（位置偏置用例）；同一输入重复评分方差低于阈值；
  judge 后端不可用时 `degradation()` 多一维且报告可见；注入「恒返回 1.0」的假 judge ⇒ 一致性用例红。
- **工作量**：M
- **冲突**：与第 2 项同域但可独立做；建议第 2 项先（judge 是它的验证器来源之一）。
- **性质**：新发现（对标文档候选 2）

### 4. laiyipao 邀请 / 分享裂变闭环（需产品拍板）

- **子项目**：laiyipao
- **问题依据**：玩家侧没有邀请/分享入口：`laiyipao/server/internal/httpapi/routes.go` 无 invite/share 路由，
  全仓无邀请码表/端点（grep `invite|share_` 仅命中 `shared`/反应伤害相关文件）——
  用户路径「我的 → 邀请好友」不存在。对标文档把「社交关系促进裂变」列为头部产品共识。
- **可证伪验收**：邀请码一次性使用与幂等（带库）：同一码第二次兑换返回既有错误码且不发奖；被邀请人与邀请人各得一条可查奖励；
  `/config` 或新端点能查到自己的邀请码；埋点事件入库。前端分享卡片可复制。
- **工作量**：L（需要产品先拍板奖励与合规口径）
- **冲突**：无
- **性质**：新发现（对标候选 4）

### 5. oa4rust `worktime_minutesofworkday` 硬编码 420，不读配置

- **子项目**：oa4rust
- **问题依据**：`oa4rust/backend/crates/general_assemble_control/src/lib.rs:2835` 的 handler 有 `let _ = pool;`，
  注释写「种子无 worktime 自定义 → 双侧恒 420，返回缺省值即可闭合」，直接返回 420，从不查库。
- **可证伪验收**：在 `x_general_assemble_worktime`（或配置表）写入自定义 WorkTime 后请求该端点，期望返回配置值；
  当前恒 420 ⇒ 新测试在旧实现上必红。无配置时仍回 420（现有断言不改）。
- **工作量**：S
- **冲突**：与 t373（oa4rust/backend 契约对账）可能同 crate，需协调。
- **性质**：新发现

### 6. oa4rust `serialnumber_generate` 是空壳（忽略 name、不生成也不递增）

- **子项目**：oa4rust
- **问题依据**：`oa4rust/backend/crates/processplatform_assemble_surface/src/serialnumber.rs:8` 的
  `serialnumber_generate_process_processId_name_name_serial` 只按 `processId` 做一次 SELECT，
  `name` 路径参数完全未使用，也没有生成/递增逻辑（同一 process 连续调用返回同一行）。
- **可证伪验收**：连续两次调用同一 process+name，期望序号递增且持久化（当前两次相同 ⇒ 旧实现红）；
  并发 10 次无重复（唯一约束 + 行锁）；失败时不留半行（事务）。
- **工作量**：S/M
- **冲突**：与 t373 可能同 crate（`processplatform_assemble_surface`），需协调。
- **性质**：新发现

### 7. oa4rust a11y 门禁扩面：从 2 个页面到 admin 全部路由

- **子项目**：oa4rust
- **问题依据**：`oa4rust/tests/a11y/pages.a11y.test.ts` 目前只挂了 `MessageCenterView` 与 `ListLoadError` 两个页面，
  而 `oa4rust/frontend/apps/desktop/src/router` 下有一整批后台页面没有 axe 覆盖（t312 的最小轨）。
- **可证伪验收**：测试从路由表枚举 admin 页面，断言每个路由名都有对应 a11y case（缺一即红）；
  每页至少一条注入反证（页面模板加无可访问名按钮 → `button-name` 违规出现）；`pnpm test:a11y` exit 0。
- **工作量**：M（每页需要各自的插件/查询桩；mobile 不在本轮）
- **冲突**：与 t370（oa4rust/frontend 可用性排查）同目录，可能文件级冲突。
- **性质**：新发现（t312 的后续）

### 8. laiyipao 留存接口的窗口上限/分页与 `event_cohorts` 物化

- **子项目**：laiyipao
- **问题依据**：`laiyipao/server/internal/service/retention.go` 的 `AdminRetentionCohorts` 没有窗口上限也没有分页，
  `event_cohorts` 表仍是占位（`migrations/00032_telemetry_events.sql:41`；t352 note §7 已如实记录）。
  大窗口请求会把整个范围内的事件都算一遍。
- **可证伪验收**：超过上限的 `from/to` 返回 400（而不是静默全量）；或输出带 `limit/offset` 且总数可核对。
  物化版本：同一窗口重复请求幂等（第二次不重算或结果相同），物化行与即时聚合逐日相等（带库用例）。
- **工作量**：M
- **冲突**：无
- **性质**：已知但未做（t352 note §7）

### 9. oa4rust `requires_admin` 不覆盖 PATCH（加守卫，不改语义）

- **子项目**：oa4rust
- **问题依据**：`oa4rust/backend/crates/shared_http/src/middleware/security.rs:180` 只匹配 `POST | PUT | DELETE`；
  同时 `rbac.rs:491-493` 对未注册路径直接返回 Authenticated、不 consult `requires_admin`。
  当前全仓 0 条 PATCH 路由（不可利用），但新增一条 `adm.patch(...)` 就会绕过 admin 判定。
- **可证伪验收**：守卫测试：解析路由表，若出现 PATCH 路由则必须证明其 handler 自带 admin 门或 `requires_admin` 已覆盖 PATCH；
  注入一条 PATCH 管理路由 ⇒ 测试红。
- **工作量**：S
- **冲突**：与 t373 可能同 crate。
- **性质**：新发现（t367 审计 R3-1）

## §2 不做 / 已关闭

| 项 | 理由 |
|---|---|
| laiyipao 广告/内购变现 | 产品已关闭（已知限制第 1 条）；H5 无支付/广告 SDK。 |
| 赛季抽奖/扭蛋、赛季排行榜/皮肤商店/跨赛季归档 | 赛季设计 note §2.6 明确另立任务或属合规红线。 |
| 把 shared 覆盖率地板降到 91 | 见 `2026-12-18-003-shared-coverage-floor-rationale.md`：91 是废弃的单 crate 口径。 |
| 重复报实体可空性 3 条 / t367 的近似项 | 已入基线或在 t367 逐条排除。 |

## §3 如果只做三件事

1. 第 1 项（赛季后台 UI）：服务端已就绪，半天级，直接补齐运营闭环。
2. 第 5、6 项（oa4rust 两个空实现）：都是 S，且都有「同一输入两次结果相同」的现成反证。
3. 第 2 项（augmentor 合成数据闭环）：价值最大，但 M，需独立一轮。

## §4 限制

- 本轮只读，没有启动任何服务；file:line 以当前工作树为准，提交后会漂移。
- 没有新增 web_search：线上对标只引用已入库的两份研究文档（它们的来源都标了档位）。
- 各条目「是否值得做」包含判断，尤其第 4 项需要产品拍板；本文件只给技术验收口径。
