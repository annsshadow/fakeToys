# C10 core 拆分 U7：request() 的三段纯策略拆出 requestPolicy.ts（行为不变）

- 日期：2026-12-19（工作树取证时间）
- 任务：t481（C10 拆分续作；U6 见 note 041）
- 范围：`oa4rust/frontend/packages/core/src/`（`request.ts` 修改、新 `requestPolicy.ts`）

## 1. 先纠正预期：U6 已经拆过 request()

note 041（U6，t472）已把 `request()` 的**编排**搬到 `request.ts`（`requestWithRuntime` + `RequestRuntime`），
并把 websocket 心跳/重连生命周期独立出去，`api.ts` 313 → 252 行。

所以 U7 不再重复「拆 request 编排」，而是拆 `request.ts` 里剩下的**纯策略**（不依赖 `RequestRuntime`、无状态）：

| 段 | 函数 | 说明 |
|---|---|---|
| 超时武装 | `armRequestTimeout(controller, timeoutMs)` | 含 `DEFAULT_TIMEOUT_MS = 30_000`；返回清理函数 |
| 失败归一化 | `normalizeFetchFailure(err, cancelled)` | 取消优先 → `RequestCancelledError`；`AbortError` → `ApiError('请求超时', 0)`；其余 → `networkFailure` |
| 401 判定 | `shouldRefreshSession(requireAuth, retried, isRefreshRequest)` | 四条件缺一不可 |

websocket：`websocketLifecycle.ts` 已由 U6 拆出；重连状态仍是实例字段，再拆要改结构 ⇒ **不做**（同前几轮判断）。

## 2. 改动

新 `requestPolicy.ts`（72 行）：上面三段 + `DEFAULT_TIMEOUT_MS`，均为 `export`（模块内部使用，
**不经 index.ts 导出**，公开面不变）。

`request.ts`（129 → 114 行）：

- 删掉 `DEFAULT_TIMEOUT_MS` 与内联的 `setTimeout` / catch 归一化 / 401 条件；
- 改为 `const clearRequestTimeout = armRequestTimeout(controller, options?.timeoutMs)`；
  `throw normalizeFetchFailure(err, bridge.cancelled())`；
  `if (shouldRefreshSession(options?.requireAuth, options?.retried, runtime.isRefreshRequest(path)))`；
- 清理不再使用的 import（`ApiError` / `RequestCancelledError` / `networkFailure` / `NETWORK_FAILURE_MESSAGE`）。

行为等价性逐条核对：

- 超时：原来 `setTimeout(() => controller.abort(), timeoutMs ?? 30_000)`，`finally` 里 `clearTimeout`；
  新函数同顺序、同默认值、返回同一个清理动作。
- 归一化：原 catch 的三支顺序（cancelled → AbortError → networkFailure）逐字保留。
- 401：原来在 `resp.status === 401` 分支内判三个条件，新函数只判这三个，分支骨架不变。

## 3. 注入反证（行为未变）

把 `normalizeFetchFailure` 的超时分支改成返回 `networkFailure(...)`：

```
 ❯ frontend/packages/core/src/api.test.ts (26 tests | 2 failed) 228ms
     × maps an aborted request to ApiError(status 0) so callers stop retrying
     × still reports timeout when a caller signal is provided but never aborts
 Test Files  1 failed | 15 passed (16)
      Tests  2 failed | 119 passed (121)
```

还原后：

```
restored_sha256=3D06E582993D673E3C640211DFCFD104F6EC82D9A2D1EB220824065A1E90A986
matches_original=True
```

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0（全部 workspace Done） |
| `pnpm exec vitest run packages/core/src` | 0（16 files / 121 tests passed） |
| `pnpm test`（全量前端） | 0（355 files / 2650 tests passed） |
| `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` | 0（`unused_columns=65`，未变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未做 / 下一步

- websocket 重连状态机：实例字段，拆出要改结构，未做。
- 后续可拆：`request.ts` 的 header/body 组装（`buildRequestInit`）也可抽成纯函数。
- `api.ts` 仍有 U2 的 `export * from './errors'` 兼容面。
