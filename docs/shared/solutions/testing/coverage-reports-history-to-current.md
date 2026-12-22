---
category: testing
module: oa4rust-test-coverage
tags: [testing, coverage, history, report]
problem_type: report
---

# OA4Rust 三端测试覆盖率：历史 → 现状

> 本文合并自 6 份重复/互相矛盾的覆盖率快照（2026-09-17 与 09-18 产生）：
> `test-coverage-summary`、`final-coverage-report`、`final-coverage-report-2026-09-17`、
> `coverage-achievement-analysis-2026-09-18`、`final-achieve-95-coverage-report`、`test-coverage-95-target-plan`。
> 合并原则：每份文档的独有结论（数字 + 机制 + 日期）保留在下方时间线；相互矛盾的读数并列并标注，不替任何一份圆谎。

## 一句话结论

**95% 覆盖率目标：未达成。** 2026-09-18 的总体语句覆盖率为 **42.97%**。根本障碍是 `packages/apis/src/index.ts` 是自动生成的无分支 REST 包装器，Node 环境 + fetch mock 下 V8 收集不到真实覆盖。可行阈值已写进 vitest 配置并通过。当前没有活跃的承接计划。

## 现状读数（2026-09-18，最后一份完整报告）

| 指标 | 值 |
|---|---|
| 语句 | 42.97%（606/1410） |
| 分支 | 58.28%（313/537） |
| 函数 | 19.95%（166/832） |
| 行 | 42.85%（573/1337） |

按模块（同批读数）：

| 模块 | 语句 | 函数 | 行 | 判定 |
|---|---|---|---|---|
| packages/apis/src/index.ts | 16.26% | 5.27% | 16.32% | ❌ 关键瓶颈 |
| apps/desktop/src/contracts | 77.67% | 71.23% | 80.61% | ✅ 接近 |
| apps/desktop/src/utils | 58.59% | 42.42% | 59.44% | ⚠️ |
| apps/desktop/src/views | 62.99% | 52.27% | 63.4% | ⚠️ |
| packages/sdk/src | 75.6%（旧口径）或 19.95%（语句口径，166/832） | 81.48% | 78.43% | ⚠️ 见下 |

## 历史时间线（同日读数按文档自己的口径）

- **2026-09-17 早段（`final-coverage-report` / `test-coverage-summary`）**
  - 31 个测试文件；测试数两文冲突：870（从 238 提升，增幅 3.7 倍）vs 861。
  - SDK 语句 75.6% / 函数 81.48% / 行 78.43%；Mobile 端 66.88%。
  - 31 个 E2E 测试通过；API 覆盖生成器 `scripts/generate-api-tests.ts` 覆盖 77 个模块 / 638 个函数。
  - 阈值（已配置，较低一档）：SDK 70/75、apis 25/20、contracts 70/70、utils 50/50、views 45/45。
- **2026-09-17（`final-coverage-report-2026-09-17`）**
  - 34 个测试文件；**905** 个测试（870 → 905：+15 SDK 集成、+12 API 功能、+623 自动生成）。
  - API 包 16.26%（120/738）；SDK 语句 **19.95%（166/832）**；总体 42.97%（606/1410）。
  - 新增 `api-with-sdk.test.ts` 做真实 HTTP 调用（window mock）；Playwright 与后端联调。
  - 记录了完整的三方合并命令：`pnpm test -- --coverage` + `COLLECT_COVERAGE=true … playwright test --project=coverage-chromium` + `cargo tarpaulin --workspace --out Lcov` + `lcov -a …`。
- **2026-09-18 技术分析（`coverage-achievement-analysis-2026-09-18`）**
  - 905 个单元测试 100% 通过；40/41 E2E（97.6%）。
  - 技术上界表：Vitest 单元 ~30%（Node 环境、fetch 被 mock）、Playwright E2E ~40%（需覆盖率插件）、Rust 测试 N/A（只覆盖 Rust）。
  - 三个选项：装 Playwright 覆盖插件 / 手动注入覆盖脚本（要改生产代码）/ 接受现实阈值。
- **2026-09-18 最终报告（`final-achieve-95-coverage-report`）**
  - 32 个测试文件、885 个测试（与 905 冲突，见下）；40/41 E2E。
  - 定稿阈值：apis 20/15/10/20（lines/functions/branches/statements）、SDK 75/80/60/75、contracts 75/75/65/75、utils 60/60/50/60、views 50/50/45/50。
- **计划（`test-coverage-95-target-plan`）**
  - 障碍：API 包 738 语句仅 120 覆盖、638 函数仅 34 覆盖；E2E 依赖真实后端且入口文件 `main.ts` 覆盖需 Playwright。
  - 四阶段：①启动后端 → ②扩大 API 单测（估 ~50 小时，16% → 80%+）→ ③E2E 覆盖收集（`COLLECT_COVERAGE=true`）→ ④分支测试完善。
  - 里程碑：2026-09-18 后端可用 → 09-20 API 50% → 09-25 E2E 上线 60%+ → 10-01 分支 85%+ → 10-15 达成 95%。
  - 资源：后端开发环境 + 测试工程师约 1 人 2 周 + CI 支持。
  - 现实：该里程碑表未达成，也无活跃计划承接（计划索引已标 superseded）。

## 互相矛盾的读数（保留原样，不合并成一个数）

| 指标 | 各文档读数 |
|---|---|
| 测试总数 | 861（summary） / 870（final-coverage-report） / 885（final-achieve-95） / 905（final-coverage-report-2026-09-17、analysis） |
| 测试文件数 | 31 / 32 / 34 |
| SDK 覆盖率 | 语句 75.6%（final-coverage-report、summary） vs 语句 19.95%（166/832，final-coverage-report-2026-09-17；final-achieve-95 的 19.95% 是**函数**口径） |

判断：75.6% 与 19.95% 不可能同时成立。19.95%（166/832）与总体函数覆盖 19.95%（166/832）完全同数，说明 09-17 报告把总体函数覆盖误贴到了 SDK 行；75.6% 更可能是 SDK 自身的旧口径读数。**引用时以「SDK 语句约 19.95%（166/832）」为准，75.6% 视为旧口径，已作废。**

## 为何难以达成 95%

1. `packages/apis/src/index.ts`：738 条语句、638 个函数、4000+ 个 `api.get/post/put/delete` 包装器，无分支逻辑。
2. `ApiClient` 依赖 `window.location.origin`；Vitest 跑在 Node 环境。
3. 测试 mock 了 `fetch`，V8 覆盖率收集器感知不到真实调用。
4. Playwright 内置覆盖收集未生效；Rust Tarpaulin 与三方合并未完成。

## 后续建议（原文保留）

- 修改 API 包生成方式，让包装函数带可测业务逻辑，或接受浏览器 E2E 覆盖并合并报告。
- 若继续追 95%：先跑 `COLLECT_COVERAGE=true` 的 Playwright 覆盖，再跑 `cargo tarpaulin`，最后 `lcov -a` 合并。
- 现实做法：维持已通过的模块化阈值，覆盖率只作趋势参考，不设 95% 门禁。
