# 10 · 进展快照

> 快照日期：2026-12-11。HEAD 与数字都会变化：**以 `git log`、`docs/ops/current-state.md` 台账与 CI 结果为准**。本文只记录快照时刻的事实，不承诺日期。

## 当前状态

| 面 | 快照值 | 来源 |
| --- | --- | --- |
| HEAD | `22eccb962` | `git rev-parse --short HEAD` |
| 前端门禁（workspace 根 `oa4rust/`） | `pnpm test` 323 文件 / 2727 用例通过；`pnpm typecheck` 0 error；`pnpm build` 通过 | 本快照实测 |
| 后端门禁（`oa4rust/backend/`） | `cargo check --workspace --locked`、`cargo test --workspace --lib --locked` | 以 `.github/workflows/oa4rust-ci.yml` 结果为准 |
| 三端契约 | `oa4rust/tests/contracts/`（vitest） | `.github/workflows/three-ends-contract.yml` |
| 供应链 | `cargo audit`（固定 advisory-db）、`pnpm audit` | `.github/workflows/oa4rust-supply-chain.yml` |
| 编译告警 | 全仓 0 告警（`node scripts/check-warnings.mjs --list` 19 项） | `.github/workflows/warnings-gate.yml` |

## 已具备的能力

- **后端**：Rust axum workspace，PostgreSQL 主库（MySQL 8 经 `SqlDialect` + 语句转换兼容）；HttpOnly Cookie 会话（Redis 优先，不可达时内存+DB 降级）；启动时幂等执行 `migrations/`；单二进制同时托管桌面端静态产物（SPA 回退）；可选 MCP 端点 `/mcp`（`--http`）；WebSocket `/ws/realtime`。
- **桌面端**：Vue3 + Vite + TypeScript strict，Vitest 单测 + Playwright E2E（需 live 后端）。
- **移动端**：uni-app，H5 / 微信小程序 / App 三构建。
- **契约与生成物**：三端路由/方法/形状守卫；OpenAPI、MCP 工具表、handler 测试等生成物有 CI 一致性检查。
- **文档**：本目录 11 份（01 架构 … 10 进展 + 入口 README）。

## 近期完成（最新在前；详见 `git log`）

- 草稿箱流程名机器键中文化并空值回退破折号
- 我发起的审批主标题剥除 `work-` 实例键
- 我的待办应用列机器键中文化
- 已办页应用列机器键中文化
- 待我审批应用/流程名中文化
- 待我处理卡补根级 `count` 回退
- 考勤核心实体六入口改中文化内联表单
- 今日概览待我处理卡取后端真实总数

## 进行中与下一步

- 本轮企业级交付的收口范围（以团队任务清单为准）：三端契约与移动端剩余缺口、监控告警、性能基线与压测、依赖漏洞处置、E2E 整体执行、视觉打磨。
- 未完成事项不写日期承诺；任务状态以任务系统与 `docs/ops/current-state.md` 为准。

## 如何更新本文

1. 收官后更新 HEAD、门禁数字与「近期完成」（保留最近若干条即可）。
2. 生成类数字回写权威源，不手改（见 [09-maintenance.md](09-maintenance.md) 第 1 节）。
3. 不写环境真值（域名 / IP / 口令 / 绝对路径），只写「从哪读配置」。
