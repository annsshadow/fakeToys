# oa4rust 线上对标：OA / 审批 / 协同平台公开资料 → 进化候选

- 日期：2026-12-18
- 任务：t380（**只读**；不改产品代码/测试）
- 方法：中文与英文 web 搜索，分组查询（审批流/表单、组织通讯录、待办抄送、工作流编排、自动化、权限审计、移动端、BPMN 引擎）。
- **取证限制（如实标注）**：本环境的 `web_fetch` 对外部域名被 SSRF 拦（解析到私网地址，与 t353 同）。因此本轮**没有打开任何链接正文**，全部来源都是**搜索摘要/页面标题**级别，只能当方向，不能当事实。页面没有可见日期的一律写「未知」，**不编日期**。下面每条都带档位。
- 对照仓库：`oa4rust/backend/crates`（约 80 个 crate）、`oa4rust/frontend/apps/desktop/src`（34 条路由、30 个视图）、`oa4rust/mobile/src/pages.json`。

## 1. 公开信息能证明什么 / 不能证明什么

**能证明（多源一致、可复核）**
- 主流 OA / 协同平台都把「审批定义 + 表单 + 审批实例 API」作为开放能力：钉钉官方文档有「创建或更新审批表单模板」「发起审批实例」，飞书开放平台有「审批概述 / 审批接入指南」。
- 流程引擎的行业标准是 BPMN 2.0：Camunda 与 Flowable 的官方文档都以 BPMN 为流程定义格式（XML），而本仓的流程定义是自有 JSON 画布。
- 协同平台的产品面普遍包含：自动化触发器（Airtable automations、Notion database automations）、表单收数（Notion Forms）、工作流编排（Retool Workflows / MCP tools）、移动端审批、权限与审计（泛微「七大引擎」含组织权限引擎与流程引擎）。
- 2025–2026 的协同平台在往 AI 入口走：飞书官方帮助页有「智能创建和编辑多维表格」。

**不能证明**
- 不能证明这些平台的具体实现、内部数据模型、性能或安全边界（只有摘要）。
- 不能证明某个功能对 oa4rust 的用户同样有价值；也不能证明 oa4rust 缺的每一项都是缺陷（很多是产品范围选择）。
- 不能引用摘要里没出现的数字或结论；本文件不写「某厂商占市场 X%」这类摘要无法支撑的话。

## 2. 可引用来源（带链接、日期与档位）

| # | 来源 | 链接 | 日期 | 档位 / 能支撑什么 |
|---|---|---|---|---|
| 1 | 钉钉开放平台：创建或更新审批表单模板 | https://open.dingtalk.com/document/orgapp/create-an-approval-form-template | 更新于 2025-01-15（页面写明） | 官方文档；审批表单模板 + 默认审批流是官方能力 |
| 2 | 钉钉开放平台：发起审批实例 | https://open.dingtalk.com/document/development/create-an-approval-instance | 更新于 2026-11-27（页面写明） | 官方文档；审批实例可程序化发起 |
| 3 | 钉钉开放平台：审批实现及发送通知 | https://open.dingtalk.com/document/orgapp/workflow-tutorial | 未知 | 官方文档；审批 + 通知链路 |
| 4 | 飞书开放平台：审批概述 | https://open.feishu.cn/document/server-docs/approval-v4/approval-overview?lang=zh-CN | 未知 | 官方文档；审批实例查询/创建开放接口 |
| 5 | 飞书审批接入指南（第三方镜像） | https://feishu.apifox.cn/doc-1974107 | 未知 | 镜像文档（非官方域名，低一档）；同名能力 |
| 6 | 飞书帮助中心：智能创建和编辑多维表格 | https://www.feishu.cn/hc/zh-CN/articles/086838008415 | 未知 | 官方帮助；AI 入口是 2025+ 的产品方向 |
| 7 | 企业微信官网 | https://work.weixin.qq.com/ | 未知（搜索摘要的 2026-12-03 疑为抓取日期） | 官方站点；OA 应用与沟通一体 |
| 8 | 泛微：2026 年协同 OA 管理系统怎么选 | https://www.weaver.com.cn/article/32380.html | 2026（标题年；日未知） | 厂商文章（有商业倾向）；「OA 成为组织流程底座」 |
| 9 | 泛微：2026 年 OA 系统推荐 | https://www.weaver.com.cn/article/32266.html | 2026（标题年；日未知） | 厂商文章；「七大引擎 + 移动平台」，流程引擎含会签/加签/跳转/退回/自由流/分级授权 |
| 10 | 致远：A6+ 协同管理软件 | https://www.szyonsuite.com/product-detail/15.html | 未知 | 伙伴/厂商页面；预置人事/费用/客户/合同业务 |
| 11 | 致远官网：协同 OA 管理平台 | https://www.seeyon.com/NewPro/desc/id/24.html | 未知 | 厂商页面；智能表单 + 流程节点/分支/触发 |
| 12 | Notion Help：Database automations | https://www.notion.com/help/database-automations | 未知 | 官方帮助；「数据库变化 → 动作」的自动化 |
| 13 | Notion Help：Forms | https://www.notion.com/help/forms | 未知 | 官方帮助；表单收集数据 |
| 14 | Airtable Help：Getting started with automations | https://support.airtable.com/articles/3669392397-getting-started-with-airtable-automations | 相对日期（摘要写 last updated 3 days ago），具体未知 | 官方帮助；触发器 → 动作 |
| 15 | Airtable Help：Using buttons in interfaces | https://support.airtable.com/articles/2099494420-using-buttons-in-interfaces | 相对日期（6 days ago），具体未知 | 官方帮助；界面里的动作按钮 |
| 16 | Retool Docs：app invoking Retool Workflow | https://docs.retool.com/education/labs/development/app-to-workflow | 未知 | 官方文档；应用与工作流编排分离 |
| 17 | Retool Docs：MCP tools | https://docs.retool.com/workflows/reference/mcp-tools | 未知 | 官方文档；工作流对外暴露工具 |
| 18 | Camunda 8 Docs：Processes | https://docs.camunda.io/docs/components/concepts/processes/ | 未知 | 官方文档；流程编排概念 |
| 19 | Camunda 8 Docs：BPMN primer | https://docs.camunda.io/docs/components/modeler/bpmn/bpmn-primer/ | 未知 | 官方文档；BPMN 2.0 是流程建模/执行的行业标准 |
| 20 | Flowable Open Source Docs | https://www.flowable.com/open-source/docs | 未知 | 官方文档；开源 BPM 平台 |
| 21 | Flowable：Getting Started | https://www.flowable.com/open-source/docs/bpmn/ch02-GettingStarted | 未知 | 官方文档；部署 BPMN 2.0 流程定义 |
| 22 | 华为云：创建自定义单据审批同步流（泛微 OA 接口） | https://support.huaweicloud.com/bestpractice-sparkpack/zh-cn_topic_0000001744170197.html | 未知 | 云厂商实践文档；OA 对外集成是常见需求 |

> 档位口径：官方文档 > 厂商/伙伴页面 > 第三方镜像/博客。摘要能支撑「能力存在」，不能支撑具体数字或实现细节。

## 3. 仓库现状（逐维度，file:line）

| 维度 | 现状 | 证据 |
|---|---|---|
| 审批流 / 表单 | 有：流程启动、表单运行时、待办/已办/抄送/我发起、详情通过/驳回 | 路由 `main.ts:69-107`；详情动作 `ApprovalTaskDetail.vue:98-99`；画布定义 `process-definition.ts:43-44`（`ProcessCanvasDefinition.nodes`） |
| 组织通讯录 | 有：组织目录、我的团队、账号、个人、LDAP（含目录同步模块） | 路由 `main.ts:113-133`；`organization_*` 系列 crate；`ldap/src/sync.rs:151`（`sync` 模块） |
| 待办 / 抄送 | 有：四类列表 + 催办 | `main.ts:69-101`；催办 `StartedWorkView.vue:37`；后端 `routes.rs:184`（`task/{id}/urge`） |
| 工作流编排（后端） | 有：流程平台、流程面、BAM、消息、实时 | `processplatform_*` / `process_bam` / `message` / `realtime` crates |
| 工作流编排（前端设计器） | **无**：`designer.ts` 只有 query/portal 路径；IA 裁撤把 FormDesigner/ProcessDesigner 删了 | `frontend/apps/desktop/src/contracts/designer.ts:50-66`；`lifecycleAudit.test.ts:61`（「裁撤后 Dashboard/FormDesigner/ProcessDesigner 已删除」） |
| 审批动作（撤回/终止/退回） | 后端有路由，前端无入口（详情只有通过/驳回） | 后端 `routes.rs:223-224`（retract / terminate）、`:702-703`、`:1144-1145`（rollback）；前端 `ApprovalTaskDetail.vue:98-99` |
| 自动化 / 触发器 | **无**自动化规则引擎、无 webhook 引用 | 全仓 `.rs` 搜索 `webhook|automation_rule|trigger_rule|event_rule` 零命中；只有 `process_bam` / `realtime` / `message` |
| BPMN 互操作 | **无**：自有 JSON 画布，BPMN 零引用 | `process-definition.ts:43-44`；`backend/crates/**/*.rs` 搜索 `bpmn|BPMN` 零命中 |
| AI 入口 | **无** LLM 依赖/调用；MCP server 只是工具桥 | `backend/Cargo.toml` 无 openai/anthropic/candle；`mcp_server/src/tool_catalog.rs:8` 注释明说「never meant for an LLM」 |
| 权限 / 审计 | 有：admin 日志页 + CSV 导出、权限/控制 crate、个人「授权委托」 | `LogViewerApp.vue:35`（导出 CSV）；`Personal.vue:101`（授权委托）；`auth` / `empower` / `control` crates |
| 移动端 | 有：17 页（工作台/审批/通讯录/内容/我的 + 详情） | `oa4rust/mobile/src/pages.json`（tabBar 五项）；审批通过/驳回 `pages/process/process.vue:194`、`:303` |

### 3.1 已排查并**筛除**的方向（不是缺口）

| 方向 | 筛除理由 |
|---|---|
| 组织目录同步 | `ldap/src/sync.rs` 已有同步模块（不是缺失）。 |
| 审计日志导出 | `LogViewerApp.vue:35` 已有 CSV 导出（纯前端 Blob，只读）。 |
| 批量审批 | `ApprovalTodo.vue:7` 明说「旧批量入口兼容锚点：不渲染视觉控件，逐行办理取代多选」⇒ 是**有意**去掉的，重开需产品拍板。 |
| 权限委托 | `Personal.vue:101` 已有「授权委托」区。 |
| 移动端审批 | 移动端已有待办/已办/我发起/抄送与通过/驳回（`process.vue:324`、`:194`、`:303`）。 |

## 4. 进化候选（4 条）

> 冲突标注：round3 清单的 oa4rust 项是 #5 worktime 420、#6 serialnumber 空壳、#7 a11y 扩面、#9 requires_admin PATCH；在途单 t375（augmentor judge）、t376（laiyipao 赛季 UI）、t379（round3 #5/#6/#7 前提核实，已完成）。以下候选与它们均不同题，只在文件级与 t373（前后端契约对账，已完成/可能仍在收尾）有同目录风险。

### 候选 1：审批动作面补齐（退回 / 撤回 / 终止 / 转办）
> **2026-12-19 复核（t540）**：该候选已过时 —— 前端入口齐全，无需改动。待办侧：通过/驳回、指派/转办（t418）、退回（t474）；我发起侧：催办、撤回、终止、抄送。撤回/终止按 `x_work.creator` 鉴权，放在办理人页对普通办理人只会 403，故不应新增。取证表见 `docs/work/oa4rust/notes/2026-12-19-060-approval-actions-frontend-complete.md`。
- **用户价值**：现在玩家/员工在 PC 详情页只能「通过/驳回」；「我发起的」只能催办，不能撤回或终止；处理人不能退回上一步或转办。这些是 OA 审批最高频的纠错动作。
- **仓库差距**：后端已有路由（`processplatform_assemble_surface/src/routes.rs:223-224` 的 retract/terminate、`:702-703`、`:1144-1145` 的 rollback；`:184` 的 urge），前端只有通过/驳回（`ApprovalTaskDetail.vue:98-99`）与催办（`StartedWorkView.vue:37`），SDK 门面也只接了催办（`domainFacades.ts:113`）。
- **工作量**：M（前端服务层 3–5 个方法 + 详情/我发起两处入口 + 确认框 + 测试；后端不改）。
- **风险**：中。动作受任务状态与权限约束，前端必须只展示合法动作、失败时回显服务端判决；不能把「不可办理」伪装成成功。
- **可证伪验收**：组件测试 mock 服务层：① 进行中任务详情出现「退回」，点击并确认后调用既有 rollback 路由且携带 task id；② 服务端返回 400 时页面显示服务端文案、不显示成功 toast；③「我发起的」列表对已完成项不显示撤回/终止。旧代码上这些按钮不存在 ⇒ 必红。
- **冲突**：不在 round3；文件上与 t373 的契约对账可能同目录，需协调。

### 候选 2：审批事件自动化（触发器 → 条件 → 动作，含超时提醒）
- **用户价值**：平台侧目前只有手动催办。审批超时自动提醒、状态变化通知、对外 webhook（对接 ERP/IM）都要人写代码或人工盯。公开平台的自动化（Notion/Airtable automations、Retool workflows）是这一维的行业形状。
- **仓库差距**：无自动化规则引擎、无 webhook/触发器抽象（全仓 `.rs` 搜 `webhook|automation_rule|trigger_rule|event_rule` 零命中）；只有 `process_bam`（监控）、`realtime`、`message` 这些零件。
- **工作量**：M/L（一条最小规则表 + 事件订阅 + 动作执行 + 幂等 + 管理 API/UI；可先只做后端 + 配置）。
- **风险**：中/高。重复触发、事件风暴、外部 URL 的 SSRF/凭据、规则越权。
- **可证伪验收**：① 定义规则「task_completed → 发站内信」，完成一条任务恰好发一条；② 同一事件重放两次仍只一条（幂等键）；③ 超时规则用可注入时钟推进 1 小时发一次提醒、再推进不重复；④ 动作目标越界时拒绝并留审计。注入「每条事件触发两次」的实现必须红。
- **冲突**：与 round3 #2（augmentor 合成闭环）不同子项目；后端会碰 `message` / `process_bam` 邻域（t367 是只读审计）。

### 候选 3：BPMN 2.0 导入 / 导出（流程定义互操作）
- **用户价值**：流程定义可与 Camunda/Flowable/Visio/BPMN 工具互通，迁移、评审、外包实施不必重画；也减少自有 JSON 的锁定效应。
- **仓库差距**：流程定义是自有 JSON 画布（`process-definition.ts:43-44`），后端零 BPMN 引用（`bpmn|BPMN` 全仓 `.rs` 零命中）。而 Camunda/Flowable 的官方文档都以 BPMN 2.0 为流程格式。
- **工作量**：L（映射器 + 不支持的构造清单 + 双向往返 + 前端导入导出 + 校验）。
- **风险**：高。BPMN 的 gateway/event/多实例语义与自有节点不是一一对应；半映射会造出「看起来导入了、跑起来不一样」。
- **可证伪验收**：给定含 N 个 userTask + M 个 gateway 的 BPMN fixture：① 导入后画布节点数/类型与映射表完全一致；② 导出再导入的规范化 JSON 稳定（golden 文件）；③ 不支持的构造必须**显式列出并拒绝**，不许静默丢节点。
- **冲突**：不在 round3；触 `processplatform_*` 系列 crate（t367 只读审计不冲突）。

### 候选 4：AI 协作入口（自然语言发起 / 查询 / 总结）
- **用户价值**：公开平台 2025–2026 都在往 AI 入口走（飞书「智能创建和编辑多维表格」）。员工可用自然语言问「我这周待办有哪些」「帮我发起一个请假」，而不是记菜单。
- **仓库差距**：`backend/Cargo.toml` 无任何 LLM/推理依赖，`mcp_server/src/tool_catalog.rs:8` 的注释还明确说这些工具「never meant for an LLM」。没有模型配置、没有提示/工具调用层。
- **工作量**：L（模型端口 + 工具调用 + 权限与脱敏 + 前端对话/确认面 + 降级）。
- **风险**：高。数据出境/隐私、幻觉执行写操作、成本、越权。
- **可证伪验收**：用可注入的假模型端口：①「帮我发起请假审批」解析成动作计划 → **用户确认后**经既有服务执行，未确认不写；② 模型不可用时页面明确降级、不阻断原有审批；③ 任何写动作都走既有权限校验（客户端不提权）；④ 组织数据只在用户可见范围内进 prompt（脱敏用例）。
- **冲突**：不在 round3；新增 crate/服务与 web 面，与 t373 在契约层可能有交集。

## 5. 最推荐

- **候选 1（审批动作面补齐）**：后端路由已存在、只缺前端闭环，M 工作量，用户每天都会碰到；验收可以用组件测试直接证伪（按钮不存在 ⇒ 红）。
- **候选 2（审批事件自动化）**：M/L，补的是平台能力的缺失而不是单页 UI；先做后端最小规则表 + 超时提醒，再用可注入时钟钉住「恰好一次」。

> 候选 3 是长期互操作价值（L，高风险），候选 4 是战略方向（L，需产品先定隐私口径）。若只做一轮，按 1 → 2 的顺序。

## 6. 取证命令与边界

```
node scripts/check-docs-integrity.mjs
```

- 只读：没有改任何产品代码或测试；唯一产物是本文件。
- 未跑全量测试（本任务只读）。
- 未 git add/commit/push；未碰 `.local.keys`。
