# C10 core 拆分 U2：错误族拆出 errors.ts（契约与公开 API 零变化）

- 日期：2026-12-19（工作树取证时间）
- 任务：t461（C10 拆分续作，接 U1）
- 范围：`oa4rust/frontend/packages/core/src/`（`api.ts`、新 `errors.ts`）

## 1. 先纠正任务模板与实际路径

任务写的是 `oa4rust/backend/crates/<core crate>/src/core.rs`（约 2035 行）。实际仓库里：
`grep` 全仓**没有** `core.rs`；C10 指的是前端 `@oa4rust/core`（U1，t381 抽出，
`docs/work/oa4rust/notes/2026-12-19-012-c10-core-split-batch1.md`），后续还有
`2026-12-19-018-c10-sdk-core-test-sync.md`、`2026-12-19-019-c10-batch2-sdk-vue-entry.md`。
按任务里「以实际路径为准」的口径，本轮在 `frontend/packages/core/src/` 上做。

U1 的既有约定（沿用）：
- `@oa4rust/core` 的 `exports` 直接指向源码（`src/index.ts`），workspace 内无需先构建；
- `sdk/src/core.ts` 是薄兼容层 `export * from '@oa4rust/core'`；
- 契约测试与实现同包（`*.contract.test.ts`）；
- 只按「是否 import 框架」划分，不按业务模块。

## 2. U2 选型（内聚性）

候选：
- **错误族**（`ApiError` 及子类、文案常量、`extractErrorMessage`、`networkFailure`、
  `httpStatusError`、`isRequestCancelled`）：互相依赖、被 `ApiClient` 消费，但不反过来依赖它；
- websocket 族：本身已独立成 `websocket.ts`；
- 上传 / 流式辅助：与 `ApiClient` 的私有状态强耦合，拆出来需要改结构。

选**错误族**：它可以完全独立阅读（零依赖 `ApiClient`、零框架），是 api.ts 里最内聚的一块。

## 3. 改动

新 `frontend/packages/core/src/errors.ts`（约 150 行）：
`FORBIDDEN_MESSAGE`、`NOT_FOUND_MESSAGE`、`LOGIN_FAILED_MESSAGE`、`SESSION_EXPIRED_MESSAGE`、
`NETWORK_FAILURE_MESSAGE`、`UPLOAD_FAILURE_MESSAGE`、`UPLOAD_TIMEOUT_MESSAGE`、
`networkFailure`、`httpStatusError`、`extractErrorMessage`、`ApiError`、`AuthenticationError`、
`PermissionError`、`RequestCancelledError`、`isRequestCancelled`。

`api.ts`：
- 删除上述定义；
- 顶部 `import { ... } from './errors'`（实现内部消费）；
- 保留 `export * from './errors'` ⇒ `./api` 的导出面与拆分前**完全相同**，
  因此 `index.ts`（`export { ... } from './api'`）、`@oa4rust/sdk/core` 以及所有
  `from './api'` 的既有测试**一行都不用改**。

行数：`api.ts` 696 → 621；`errors.ts` 新增约 150 行（净增的是 import/export 头）。

## 4. 注入反证（行为未变）

删掉 `errors.ts` 里 `extractErrorMessage` 的 prompt 回退分支：

```
 ❯ frontend/packages/core/src/api.error-envelope.test.ts (5 tests | 1 failed) 46ms
     × message 为空时回退 prompt 异常类名
 Test Files  1 failed | 15 passed (16)
      Tests  1 failed | 120 passed (121)
```

还原后：

```
restored_sha256=A367FA148DA7CA59B9717C1C52BAC4080435534EFCEF3055828A862D67F5F674
matches_original=True
```

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0（全部 workspace Done） |
| `pnpm exec vitest run packages/core/src` | 0（16 files / 121 tests passed） |
| `pnpm test`（全量前端） | 0（354 files / 2647 tests passed） |
| `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` | 0（`unused_columns=65`，未变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 未做 / 下一步

- 没有再拆 websocket / safeRedirect（本轮一个单元）。
- U3 候选：`websocket.ts` 里的重连状态机与消息分发；或 `api.ts` 的传输辅助
  （`bridgeAbort` / `parseJsonEnvelope` / `errorEnvelopeError`）。
- `api.ts` 里 `export * from './errors'` 是为了公开面零变化；若将来允许调整公开面，
  可以让 `index.ts` 直接从 `./errors` 导出并去掉这条 re-export。
