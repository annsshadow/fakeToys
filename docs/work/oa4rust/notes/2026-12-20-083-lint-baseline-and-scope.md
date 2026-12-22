# 前端 lint 常红：真实基线与为何本轮未能清零（t648）

- 日期：2026-12-20
- 结论：**未达成「pnpm lint exit 0」**。实测发现任务前提（「82 条既有 format 警告」）严重低估了现状：workspace lint 在 JSON 口径下有 **1298 条诊断**，desktop 单目录就有 **318 errors / 48 warnings / 505 infos**。清零是一次需要单 owner 的大规模机械改造，不适合在多人共享工作树里顺手做。

## 1. 实测基线

命令（仓库等价门禁）：`cd oa4rust && pnpm lint`（= `biome check --error-on-warnings .`）

| 口径 | 结果 |
|---|---|
| `pnpm lint` 文本摘要 | EXIT=1；`Checked 1078 files`，`Found 82 warnings`（文本 reporter 受 `--max-diagnostics` 截断，82 不是真实总数） |
| `--reporter=json` 全量 | **1298 条诊断** |
| `biome check frontend/apps/desktop` | EXIT=1；365 files，**318 errors / 48 warnings / 505 infos** |

JSON 全量按规则分布（前 10）：

| 规则 | 条数 |
|---|---|
| `lint/style/useTemplate` | 693 |
| `format` | 295 |
| `assist/source/organizeImports` | 132 |
| `lint/correctness/noUnusedImports` | 60 |
| `lint/suspicious/noExplicitAny` | 54 |
| `lint/complexity/useLiteralKeys` | 15 |
| `lint/complexity/noImportantStyles` | 8 |
| `lint/suspicious/noAssignInExpressions` | 6 |

（desktop 应用没有自己的 lint 脚本：`frontend/apps/desktop/package.json` 只有 dev/build/preview/typecheck，所以「desktop 的 lint」只能用根 `pnpm lint`。）

## 2. 本轮做了什么

- 用仓库既有格式化器清掉 **format 类**诊断：`pnpm exec biome format --write docs`（以及此前对 `docs/ops` 的格式化）。
- 透明度：docs 下共 250 个文件被格式化；其中 **225 个本来就有其他 agent 未提交的内容改动**（格式化只改空白，内容保留），25 个纯格式变化的文件我先 `git restore` 过、后因仍需格式化又重排。
- **没有**对 `frontend/`、`mobile/`、`e2e*` 做批量自动修复：这些目录里有多个 agent 的在途改动，`biome check --write` 会成百个文件重写，冲突风险高。

## 3. 为什么本轮不清零（阻塞项）

1. 要达到 `exit 0`，需要自动修复约 1200 条（format / organizeImports / useTemplate / noUnusedImports），并人工处理 `noExplicitAny`(54) 等不可自动修复项 —— 这是数百文件的改动，不是「只改格式」的小修。
2. 本工作树是多 agent 共享的，数百文件的机械重写会覆盖别人的在途工作。
3. 部分规则（`noImportantStyles`、`noAssignInExpressions`）落在真实 UI 样式/表达式上，自动修可能改变行为，需要逐条人工判断。

## 4. 建议

- 开一张单 owner 的专单，在独立 worktree/分支上：`biome check --write .` → 复核 diff → 人工修 `noExplicitAny` 等 → 全量 vitest → 最后再把 CI 设成 `max-warnings 0`。
- 在那之前，CI 若把 warning 当失败，应保持「已知红」而不是靠本轮局部格式化掩盖。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（357 files / 2664 tests） |
| `pnpm lint` | **1**（未达成，原因见上） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
