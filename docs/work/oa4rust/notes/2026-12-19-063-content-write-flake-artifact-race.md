# content.write create-fail 偶发红：定性为「并发运行共享 test-results 的 trace 工件竞态」并修复（t556）

- 日期：2026-12-20
- 范围：`oa4rust/playwright.mocked.config.ts`（唯一改动），本 note。

## 1. 取证

| 实验 | 命令 | 结果 |
|---|---|---|
| 单独连跑 10 次（改前） | `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/content.write.spec.ts --repeat-each=10` | **20 passed**（单独跑不复现） |
| 加压（4 workers × 20 次，改前） | 同上 `--repeat-each=20 --workers=4` | **40 passed**（仍不复现） |
| 并发两个 Playwright 进程（改前） | 同时跑 `content.write` 与 `announcement.write` 各 `--repeat-each=5` | **复现**：`Error: browserContext.close: ENOENT: no such file or directory, open '...\oa4rust\test-results\.playwright-artifacts-1\traces\resources\...'`（另一个进程同时报 `.playwright-artifacts-0` / `-2` / `-4` 的同类 ENOENT） |

失败原文不是断言失败，而是 **teardown 阶段**的工件错误：

```
Error: browserContext.close: ENOENT: no such file or directory, open
  'D:\WORKSPACE\fakeToys\oa4rust\test-results\.playwright-artifacts-1\traces\resources\...'
```

对照 t551 保存的全套日志，同一条错误也出现在 `content.write create-fail` 上（`...-recording38.network` 之类）。

## 2. 根因（有证据，不是猜）

- 不是等待时序：失败发生在 `browserContext.close`，所有 `expect` 已通过；单独 10 次、4 worker 加压均全绿。
- 不是产品竞态：错误来自 Playwright 自己的 trace 文件，页面逻辑无关。
- 是**并发运行共享产物目录**：默认 `outputDir = test-results`，每次运行都会清空/重建 `.playwright-artifacts-N`；两个 Playwright 进程（本团队多 agent 并行跑测试很常见）同时写同一批 trace 文件 → 关闭上下文时文件已被对方删除/改名 → ENOENT。
- 同类现象：t551 里 `pages.usability.spec.ts` 的 `ENOENT ... .zip` 也是这一类。

## 3. 修复（只改测试基建，不降断言）

`oa4rust/playwright.mocked.config.ts` 增加：

```ts
// 并发跑（多个 agent / 重复运行）会共用 test-results 时，trace 工件在
// browserContext.close 阶段互相踩踏（ENOENT，t556 实测复现）。每次运行用独立目录。
outputDir: process.env.PLAYWRIGHT_OUTPUT_DIR ?? `test-results/run-${process.pid}`,
```

断言、mock、超时一律未动。

## 4. 验证

| 实验 | 命令 | 结果 |
|---|---|---|
| 修复后连跑 10 次 | `... content.write.spec.ts --repeat-each=10` | **20 passed** |
| 修复后全套 e2e-mocked | `pnpm exec playwright test --config=playwright.mocked.config.ts` | **30 passed**（改前 28 passed / 1 failed） |
| 修复后并发两进程 | 同上并发实验 | 不再出现 trace ENOENT（剩余 `ERR_CONNECTION_REFUSED` 是人为让两个进程抢同一个 vite webServer 的结果，正常单跑/CI 不会发生） |

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 该 spec 连跑 10 次 | 0（20 passed） |
| 全套 e2e-mocked | 0（30 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 改动文件

- `oa4rust/playwright.mocked.config.ts`（一行 + 注释）
- 本 note
