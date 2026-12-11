---
title: "渐进式模块切流（incremental module cutover）模式"
date: 2026-08-10
last_refreshed: 2026-12-11
category: architecture-patterns
module: general
problem_type: architecture_pattern
component: development_workflow
severity: high
symptoms:
  - "大型单体后端需要渐进替换且不能停机"
  - "切换期间前端不能中断"
  - "新实现出问题时要能快速回滚"
root_cause: deployment_ownership_boundary
resolution_type: workflow_improvement
tags: [incremental-cutover, module-routing, rollback, contract-preservation]
applies_when:
  - "把大型单体逐模块搬迁到新实现"
  - "切换期间前端必须保持可用"
  - "需要模块粒度的回滚能力"
related_components:
  - "网关/反向代理路由"
  - "共享会话与鉴权"
---

# 渐进式模块切流模式

## Context

一个大型单体后端要被新实现逐步接管：两套后端并行运行，网关按 URL 前缀把请求路由到其中一套，模块逐个切换。目标是不停机、可回滚、前端零改动。

## Guidance

### 架构

```
            ┌──────────────┐
            │   网关/代理   │
            └──────┬───────┘
                   │
         ┌─────────┼─────────┐
         ▼         ▼         ▼
   /api/control /api/auth /api/cms
     → 新实现    → 新实现   → 既有实现
   (<new-host>) (<new-host>) (<existing-host>)
```

地址与端口一律用占位符，真值从部署环境配置读取，不写入文档或仓库。

### 分步切流

每个模块四步，每步都可回滚：

1. **数据准备** — 确认新实现能读到需要的数据，明确写归属（同一张表同一时间只能有一套写入者）。
2. **新实现部署与验证** — 健康检查通过后先接只读流量。
3. **流量切换** — 更新网关路由，把该模块前缀指向新实现。
4. **观察** — 至少 30 分钟看错误率、延迟、数据一致性，再切下一个模块。

### 网关配置（示意）

```nginx
# 已切换的模块
location ~ ^/api/(control|auth|personal)/ {
    proxy_pass http://<new-backend>:<port>;
    proxy_set_header Host $host;
}

# 其余默认走既有实现
location /api/ {
    proxy_pass http://<existing-backend>:<port>;
    proxy_set_header Host $host;
}
```

### 回滚

| 触发条件 | 动作 | RTO |
|---|---|---|
| 发现数据损坏 | 网关切回既有实现 | 分钟级 |
| 错误率超阈值 | 同上 | 分钟级 |
| 性能退化 | 同上 | 分钟级 |
| 前端不兼容 | 同上 | 分钟级 |

回滚 = 恢复上一版路由配置并 reload；配置必须版本化、可审计，回滚脚本与切流脚本同等对待。

### 关键决策

1. **会话互操作** — 两侧签发的会话必须互相可用（共享签名密钥），或登录先留在既有实现，直到认证模块完全切换。
2. **写并发防护** — 已被接管的表只能有一套写入者，用应用层开关或数据库约束保证，而不是口头约定。
3. **契约保持** — 新实现返回与既有实现完全相同的 JSON 形状（如 ActionResult 9 字段），前端零改动是切流的前提。

## Why This Matters

- 支持大型系统的零停机搬迁；
- 模块粒度控制爆炸半径；
- 分钟级回滚是生产安全网；
- 前端保持不动，契约在 API 层守恒。

## When to Apply

- 任何大型单体搬迁到新技术栈；
- 零停机是硬要求；
- 新实现需要与既有实现共存验证。

## Examples

波次式顺序（按依赖排序的通用做法）：
- Wave 0：安全准备（行为对比框架、回滚剧本）；
- Wave 1：认证/控制/个人等基础模块；
- Wave 2：文件、日历、考勤等；
- Wave 3：流程、门户、查询、内容等；
- Wave 4：无数据库查询的剩余模块。

## Related

- [Plan Document Lifecycle Management](../development-workflow/plan-status-lifecycle.md)
- [SeaORM Dual-Pool Coexistence](seaorm-dual-pool-coexistence.md)
- [Single Source of Truth: Migration Status](../best-practices/single-source-of-truth-migration-status.md)
