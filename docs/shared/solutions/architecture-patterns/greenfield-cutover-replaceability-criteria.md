---
title: "绿地切流的功能可替换判定标准与契约闭环"
date: 2026-09-11
last_refreshed: 2026-12-11
category: architecture-patterns
module: general
problem_type: architecture_decision
component: migration_strategy
severity: high
symptoms:
  - "「能否宣布可替换」无法回答：端点全部注册但行为差异无收敛机制，验证锚点缺失"
  - "设计器输出自定义结构，执行引擎却按另一套键解析，设计产物无法执行"
  - "前端调用点与后端路由表不闭合：404、405，以及最危险的静默影子路由"
  - "空壳页面冒充已实现功能，结构覆盖率制造完成假象"
root_cause: missing_contract_closure_and_acceptance_criteria
resolution_type: architecture_decision_and_process
tags: [greenfield-cutover, replaceability, contract-closure, route-shadowing, acceptance-gate]
applies_when:
  - "评估一个新实现能否接管既有业务（无历史数据搬迁场景）"
  - "设计器类前端与执行引擎的契约对齐"
  - "为「功能可替换」定义可机器校验的验收判据"
related_components:
  - "流程定义解析（引擎侧 JSONB 读取）"
  - "设计器路由对账测试"
---

# 绿地切流的功能可替换判定标准与契约闭环

## Problem

「完全替换」包含两个可分离的问题：**能力替换**（新实现能提供等价业务行为）与**数据搬迁**（历史数据可迁移）。当现场没有历史数据时，影子流量、灰度比对、回滚演练这些经典判据全部失去前提，必须重新定义验证锚点；同时设计器→引擎→运行时的数据契约不闭合，会让「结构 100% 覆盖」成为假象。

## Resolution

### 判据重定义：绿地切流 = 能力替换，不是数据搬迁

| 经典判据（有历史数据） | 绿地等价物（无历史数据） |
|---|---|
| 生产影子流量比对持续两周 | 双侧匹配种子做行为对比 + 固定基线门禁（observed > baseline 才失败） |
| 导入历史流程可编辑 | 全新建闭环：从零创作 → 存后端 → 引擎执行 → 前端渲染 → 审批回传 |
| 业务状态不对称靠真实数据 | 扩充种子使两侧命中同一资源，把「数据缺失假象」转成「可判定的真语义差异」 |
| 生产切流 + 回滚剧本 | 无历史数据时判据 = 静态门禁全绿 + 仓内 live E2E + 上线后常态监控（非前置） |

**验收项（缺一不可宣布「功能可替换」）**：
1. 双侧富种子下行为对比 FAIL ≤ 固定阈值，且工作流域有真实种子覆盖（占位 `'{}'` 种子 = 行为未测）；
2. 前端 E2E 闭环（四类设计器保存往返无 404 + 工作流发起→填报→审批→收尾）；
3. 无伪装实装（壳视图逐个裁决「实装 or 书面范围外」，机器可校验 manifest）；
4. （已废除）真实流量金丝雀——无历史数据时此项**正式移除**，不是「降级」；
5. 书面边界声明（完整协议排除项 / 无历史数据搬迁 / 参考锚点局限 / 已知偏差留档）。

保留边界：即使 1/2/3/5 全达成，也**不宣布「100% 逐字节完全替换」**——残余行为差异、SKIP、书面范围外客观存在。

### 被代码锁死的契约：引擎决定设计器目标格式

执行引擎把流程定义存 JSONB 并按 **`activities`** 键解析——这不是设计选择而是存储事实，前端设计器必须产出同一套 activities JSON（begin/manual/choice/split/merge/embed/delay/invoke/service/agent/cancel 等 activity 类型、字段权限、edition、waypoint），与「有没有历史数据要导入」无关。表单同理（`moduleList` 而非自定义 schema）。**先查引擎/存储的解析点，再定前端契约方向**，避免双向各说各话。

### 设计器↔后端路由对账：三档不闭合分级处置

机器抽取前端真实调用点 × 后端路由表，不闭合分三档：
- **404（后端缺）**：补 handler（查询类只允许单条 SELECT + LIMIT）；
- **405（方法不符）**：优先前端改名命中既有路由；
- **静默影子（最高危）**：`GET process/list` 命中 `process/{id}` 且 id="list"，**带数据库时返回 200 错体**——收窄宽路由或前端改打字面量路径，逐条消影子。

固化于路由对账测试并纳入 CI 无数据库作业，作为死链/影子回归门。

### 无伪装实装：manifest + 守卫测试

壳视图逐个裁决进 manifest（implemented / out_of_scope / still_blocked + `replacementClaim:false`），守卫测试机器一致校验——禁止以壳冒充分替代，新增壳必须显式声明。

## Why This Matters

「结构覆盖率」与「可替换性」之间隔着三层：行为门禁、端到端契约闭环、诚实声明。本模式把每层变成可机器校验的资产（固定基线 / 路由对账 / closure manifest / e2e specs），使「能不能替换」成为可以引用证据回答的问题，而不是发布会口号。

## When to Apply

- 用一个新实现接管既有业务且无历史数据可搬迁
- 任何「设计器 + 引擎」组合的契约设计
- 定义大型搬迁的验收标准

## Related

- 行为门禁：`../testing/behavior-compare-tolerance-and-evidence-discipline.md`
- 机器审计方法：`../development-workflow/machine-audit-extraction-methodology.md`
