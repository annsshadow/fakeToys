# oa4rust frontend 全量测试回归（t759）

- 尝试：attempt 2，`attempt_id = c6b91d3e-1341-4bc1-a571-329a2942c521`
- 脚本口径：`oa4rust/frontend` 没有根 `package.json`，五个包各自是 vitest 根。只有 `packages/ui` 有 `test` 脚本；`apps/desktop` 只有 `typecheck`。因此逐包执行 `npx vitest run`（ui 用 `npx vitest run src`），desktop 从 `apps/desktop` 起跑，与日常开发一致。

## 结果

| 包 | 通过 | 失败 | 跳过 | exit |
| --- | --- | --- | --- | --- |
| apps/desktop（修复后连跑两次） | 272 文件 / 1805 用例 | 0 | 0 | 0 |
| packages/ui | 22 文件 / 89 用例 | 0 | 0 | 0 |
| packages/core | 18 文件 / 134 用例 | 0 | 0 | 0 |
| packages/sdk | 16 文件 / 80 用例 | 0 | 0 | 0 |
| packages/apis（构建 sdk 后） | 15 文件 / 389 用例 | 0 | 0 | 0 |

## 失败与归属

### 1. 本轮改动引入：`apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts`

- 现象：收集期失败，`Error: ENOENT ... open '...\apps\desktop\frontend\apps\desktop\src\views\JPushApp.vue'`（路径重复拼接）。
- 归属：该文件今天 15:49 由 t736 改成挂载行为测试（`git log -1`：`119d4398b test(oa4rust): JPushApp write envelope mount behavior (t736)`）。
- 根因：顶层 `readFileSync(new URL('./JPushApp.vue', import.meta.url))` 在 jsdom 环境下拿到的是 jsdom 的 `URL` 实现，`node:fs` 不接受（实测 `ERR: The URL must be of scheme file`），于是落入 `catch` 的 `path.resolve(process.cwd(), 'frontend/apps/desktop/src/views/JPushApp.vue')` 兜底；只有 cwd 恰为仓库根时才碰巧成立，全量从 `apps/desktop` 起跑必红。
- 修复（最小改动，仅测试文件）：`import { fileURLToPath } from 'node:url'`，改为
  `const source = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), 'JPushApp.vue'), 'utf8')`。
  不再依赖 jsdom 的全局 `URL`，也不依赖 cwd。
- 验证：单文件 33 passed；修复后 desktop 全量连跑两次均 272 文件 / 1805 用例通过、exit 0。

### 2. 既有环境问题（非本轮引入）：`packages/apis` 的 3 个文件 / 21 条

- 现象：`Error: Failed to resolve entry for package "@oa4rust/sdk"`。
- 归属：与今天的契约测试转换无关。涉及文件最近提交为 2026-12-18（两个 contract 测试）与 2026-10-01（`api-with-sdk.test.ts`）；且 `packages/apis` 没有 `test` 脚本，不在常规流水线里。
- 根因：`packages/sdk/package.json` 的 `main`/`exports` 指向 `./dist/*`，而 `packages/sdk/dist` 从未构建（`dist/` 被 `.gitignore:10` 忽略）。
- 证据：在 `packages/sdk` 执行 `npx tsc`（exit 0，产物全被 gitignore）后，`packages/apis` 全量变为 15 文件 / 389 用例全通过、exit 0。无需改源码。

## flaky

- 未观察到结果漂移：修复后 desktop 全量连跑两次，逐次数一致（272/1805，exit 0）。
- 以前记录过的顺序依赖用例（`R488.contentWrites.contract.test.ts`、`DraftBoxView.continueEdit.test.ts`）这两次都通过，本轮不需要重跑确认。

## 纪律

- 只改了本轮改动相关的 `JPushApp.writeEnvelope.contract.test.ts`；未碰 `.local.keys`；未执行 `git add`/commit/push。
