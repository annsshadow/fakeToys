# t364 三项目文档与仓库事实一致性核验及最小修正

## 元数据

| 字段 | 值 |
|---|---|
| 任务 | t364（timeline tree-3cdad65818f4113b，承接 t343 只读审计发现与 t353 台账遗留） |
| attempt | 54b2fa0c-dfc4-42a9-ada2-bbe829a183c5 |
| 执行主体 | sec-doc-audit-magpie（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 基线 HEAD | `00738247d1a1f191043d2df3ea0a287e809d86aa`（台账落笔时；团队并行推进，分支持续前移） |
| 判定 | 完成：只读盘点 + 5 处高价值失效引用修正；低价值项与在途项登记不改 |

## 依据与范围

- 来源：t343 只读审计（Medium-1 已由 t353 修正）与 `augmentor/docs/ops/augmentor-t353-docker-deploy-doc-alignment.md` §5 遗留清单；本任务只修高价值失效项，其余按归属登记。
- 写域：`README.md`（仓库根）、`oa4rust/README.md`、`laiyipao/README.md`、`augmentor/docs/ops/augmentor-t353-docker-deploy-doc-alignment.md`、`augmentor/docs/ops/augmentor-t108-contract-medium-fixes.md`、本台账。
- 未碰其他成员在途的代码/文档（工作树里他人未提交改动未纳入本任务提交）；未跑 Docker；未启动浏览器或服务。

## 改动

| 文件 | 行 | 前 | 后 | 依据 |
|---|---|---|---|---|
| `README.md` | 49 | `83 端点 · 11076 单测通过 / 2 跳过` | `83 端点 · 单测 1.1 万+` | 计数已漂移，见下「测试计数漂移」 |
| `README.md` | 70 | `**11076 passed / 2 skipped**（t1 全量复跑，2026-12-22）` | `**以最新全量复跑为准（1.1 万+）**` | 同上；精确数随每次提交变化，不写死 |
| `README.md` | 242 | `**11076 passed / 2 skipped 单测**（t1 全量复跑，2026-12-22；…）` | `**单测 1.1 万+**（以 `cd augmentor && python -m pytest` 最新全量复跑为准；…）` | 同上 |
| `oa4rust/README.md` | 34 | `[`../docs/oa4rust/README.md`](../docs/oa4rust/README.md)` | `[`../docs/projects/oa4rust/README.md`](../docs/projects/oa4rust/README.md)` | 文档重组后旧目录不存在；`docs/projects/oa4rust/README.md` 存在 |
| `laiyipao/README.md` | 174 | `docs/work/cross/ops/current-state.md` | `docs/work/cross/ops/2026-11-14-001-current-state.md` | `git log --follow` 显示 R099 改名；新文件含「## 三、台账终态」，与 §三 引用吻合 |
| `augmentor/docs/ops/augmentor-t353-docker-deploy-doc-alignment.md` | 26 | `没有 `docker/README.md``、`docs/ops/augmentor-t164-*.md` | `（无独立 README）`、`augmentor/docs/ops/augmentor-t164-*.md` | 前者是「不存在」的否定表述却被扫描器当死路径；后者缺 `augmentor/` 前缀 |
| `augmentor/docs/ops/augmentor-t353-docker-deploy-doc-alignment.md` | 43 | `augmentor/README.md:242` | `README.md:242`（仓库根） | 11076 实际在根 README，不在 augmentor/README.md |
| `augmentor/docs/ops/augmentor-t108-contract-medium-fixes.md` | 55 | `web/src/services/api.ts:610` | `web/src/services/api.ts:625` | `visualizeData` 现位于 625 行（原 610 已落到 docstring 注释内） |

## 测试计数漂移（t343 发现）

- `11076` 不在 `augmentor/README.md`，也不在 `augmentor/deploy/README.md`，只在仓库根 `README.md` 的 49/70/242 三行；t343/t353 记的「augmentor/README.md:242」是文件误指。
- 历史全量读数（各台账）：t108/t128 = 11086 passed / 2 skipped，t164/t235 = 11111，t251 = 11119 passed / 2 skipped（最近一次全绿），t316 = 11122 passed + 2 failed + 3 skipped（首次全量即含两只旧红）。
- 当前工作树 `cd augmentor && python -m pytest -q --no-cov --collect-only` = 11135 条（含他人未提交用例，收集数随树变化）。
- 结论：没有可复核的当前全量通过数，不拍数字；三处改为不随版本漂移的表述，精确值以最新全量复跑为准。

## 引用扫描判定（有效 / 失效）

- 失效已修：上表 5 个文件内的死路径/死行号（`oa4rust/README.md:34`、`laiyipao/README.md:174`、t353 台账 :26/:43、t108 台账 :55、根 README 的三处计数）。
- 失效未修（附归属与理由）：
  - `.github/workflows/supplychain-security.yml:65` `augmentor/setup.py`：文件不存在；paths 过滤器条目永不匹配且无命令引用，属惰性配置，低价值。
  - `.github/workflows/ai-platform-ci.yml:50` `augmentor/pyproject.toml`：同上。
  - `.github/workflows/oa4rust-ci.yml:57` `oa4rust/vite.config.*`：根目录无 Vite 配置（实际在 `oa4rust/frontend/apps/desktop`），过滤器条目惰性。
  - `.github/workflows/oa4rust-ci.yml:236` 注释提到 `oa4rust/.cargo/config.toml`：该目录不存在；仅注释说明，不影响执行。
  - `augmentor/OPTIMIZATION_LOOP_2.md:96/:245/:4867` → `tests/integration/test_api.py:479`：该行现为空行（文件共 724 行）；历史优化账本，属 augmentor 维护者。
  - `augmentor/docs/ops/augmentor-t362-fake-success-census-export-contract.md:19` → `augmentor/pipeline.py:977-980`：t362 在途，不碰。
  - `laiyipao/deploy/README.md:27` `deploy/.gitignore`：相对 `laiyipao/` 仓库根可解析（实际文件 `laiyipao/deploy/.gitignore`），在该章语境下可读，不改。
- 有效（抽查确认）：`docs.yml:74` 的 `public/laiyipao/readme/index.html`（`docs/site/public` 是 Hugo 构建产物，`docs.yml:50-54` 先生成）；两处 compose 的服务名在文档与 CI 的 compose 命令中均未被指名引用；README 引用的 npm/go 脚本均存在于对应 `package.json`/Makefile；`laiyipao/server/scripts/slo_baseline.json`、`laiyipao/server/scripts/check-slo.mjs`、`laiyipao/scripts/cd-dry-run.mjs`、`oa4rust/frontend/scripts/openapi_operation_conformance.py` 等路径存在。

## 8 份 laiyipao 台账（t343 发现，不硬填）

| 文件 | 缺失项 |
|---|---|
| `laiyipao/docs/ops/2026-12-23-t308-settle-clamp-now.md` | 无元数据表（任务/attempt/执行主体/日期/父提交/判定）、无独立结果节 |
| `laiyipao/docs/ops/2026-12-23-t311-battle-token-refund.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t312-battle-a11y-loading-stacking.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t317-settle-404-reacquire-pending.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t319-engine-started-snapshot.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t324-retry-start-stuck.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t337-retry-start-unhandled.md` | 同上 |
| `laiyipao/docs/ops/2026-12-23-t341-onload-pre-try-rejection.md` | 同上 |

不填理由：8 份均为「问题/依据/改动/验证/遗留风险」结构且彼此一致，laiyipao 台账自有惯例，不宜套用 augmentor 的五段式。元数据中的 attempt、执行主体、判定与独立复核结果在仓库内无可证记录（团队消息不是正式复核凭证），补录只能编造 verdict，违反「不编造 verdict」的门禁；故只列清单，由对应台账作者补齐。

## 验证

- `git diff --check -- <本任务 5 个改动文件>` ⇒ EXIT 0（改后）。
- 引用存在性自检（Python 脚本解析 7 份顶层文档的 Markdown 本地链接，按文档相对路径与仓库根双解析）：改后 0 条死链（`<SITE_BASE_URL>` 为模板占位符，旁路）。
- `cd augmentor && python -m pytest tests/unit/test_comment_refs_a184.py -q --no-cov`：改前 6 failed / 21 passed → 改后 4 failed / 23 passed（本任务修掉 dead_path 1 与 dead_line 2）。剩余均为他人/历史项：dead_line 4（`OPTIMIZATION_LOOP_2.md` ×3、t362 台账 :19），以及 ambiguous 现量 467 vs 466、runtime_ns 429 vs 425、scratch+scratch_missing 1474 vs 1463 三处阈值未重钉（阈值口径由守卫维护者更新，不掩盖欠账）。
- `augmentor/tests/unit/test_export_census_sentinel_l177.py::test_scanned_corpus_scale` 仍红（语料规模现量 (137, 521)，实得 (137, 523)）：他人新增测试文件所致，本任务未改。
- 未跑 Docker；未起浏览器或服务。

## 遗留风险

- README 计数改为「1.1 万+」后不再精确；需要精确值时必须全量复跑。`docs/work/cross/ops/2026-12-23-t168-doc-count-alignment.md` 记录的是当时的 11076 口径，属历史记录。
- a184 的三处阈值漂移与 `OPTIMIZATION_LOOP_2.md` 的历史死行号仍待 augmentor 维护者统一重钉；t362 台账死引用待其提交后复核。
- 8 份 laiyipao 台账的元数据/独立结果节仍缺，需对应作者以可证记录补齐。
