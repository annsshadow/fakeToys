# C10 core 拆分 U6：request() 与 WebSocket 心跳/重连（T472）

- 日期：2026-12-19
- 任务：t472（已获准结构性改动；公开行为与导出面不变）
- 改动面：`oa4rust/frontend/packages/core/src/`
  - 新增 `request.ts`、`websocketLifecycle.ts`
  - 修改 `api.ts`、`websocket.ts`
- **未改**：`index.ts`、任何既有测试文件；没有 re-export 私有符号。

## 1. 拆分前

| 文件 | 行数 | 职责 |
|---|---|---|
| `api.ts` | 313 | `ApiClient`：公开方法 + `request()` 编排（URL/头/体、超时与取消桥、fetch、401 刷新重试、错误分档、解码） + 上传/流式适配器 |
| `websocket.ts` | 280 | `OAWebSocketClient`：连接、事件分发、心跳定时器、指数退避重连状态 |

U1–U5 已把 errors / transport / upload / stream 拆出去；U6 收最后两段。

## 2. 拆分后

### request() → `request.ts`

- `RequestRuntime`（适配器）由 `ApiClient.requestRuntime()` 提供：`resolveUrl` /
  `refreshSession` / `authenticationFailed` / `isRefreshRequest`。
- `requestWithRuntime(runtime, method, path, options)` 是原 `request()` 方法体**逐行搬过去**的
  编排：默认 30s 超时、调用方取消优先于超时、401 单次刷新后重放一次、403 → `PermissionError`、
  错误信封、204/`discardResponse` 的 `{success:true,data:undefined}`、其余走 `parseJsonBody`。
- `ApiClient.request()` 现在只做 `return requestWithRuntime(this.requestRuntime(), ...)`。
- 为什么不把 `resolveUrl`/`refreshSession`/`authenticationFailed` 改成 public：那会扩大公开
  API，而 C10 的约束是导出面零变化（与 U4 的 `transportContext()` 同一先例）。
- `credentials` 放在 runtime 上而不是写死在 `request.ts`：`frontend/packages/sdk/src/auth.test.ts`
  直接读 `../../core/src/api.ts` 的源码，断言其中含 `credentials: 'include'`（浏览器会话必须
  cookie-only）且不含 `Authorization` / `Bearer` / `getItem` / `setItem`。既有测试一行不改，
  所以「凭据策略由宿主声明、请求模块只负责携带」这个边界必须成立：
  `ApiClient.requestRuntime()` 里写 `credentials: 'include'`，`request.ts` 用
  `credentials: runtime.credentials`。

### WebSocket 心跳/重连 → `websocketLifecycle.ts`

`WebSocketLifecycle` 持有三只状态（心跳 interval、重连 timeout、连续重连次数）与四个动作
（`startHeartbeat` / `stopHeartbeat` / `scheduleReconnect` / `cancelReconnect`）以及
`nextReconnectDelay()`。常量 `RECONNECT_BASE_MS=3000`、`RECONNECT_MAX_MS=30000`、
`HEARTBEAT_INTERVAL_MS=30000` 原样搬过去。

`OAWebSocketClient` 仍持有 `ws`、`handlers`、`_connected`、`intentionalClose`；`onopen` 清零计数并
启动心跳，`onclose` 停心跳且非主动关闭才排重连，`close()` 清零/停心跳/取消重连。退避公式与抖动
区间、事件时序逐条未变。

## 3. 行为不变的证据

拆分前后跑**同一组**测试（`frontend/packages/core/src` 全量）：

- 拆分前基线 = 既有 16 个测试文件；
- 拆分后：`npx vitest run frontend/packages/core/src` → **16 files / 121 tests passed**。

## 4. 注入反证（改一处 → 定向测试精确变红 → 还原 SHA 一致）

### 4.1 request 的 401 重放条件

把 `request.ts` 里的 `!options?.retried` 改成 `false`（即「刷新后不再重放」）：

```
× single-flights refresh and replays each concurrent request once
× does not refresh again after the single replay is unauthorized
× does not replay or recurse when refresh fails
× keeps 会话过期 semantics for a normal authenticated request whose refresh fails
（api.test.ts 3 failed；api.login-auth-failure.test.ts 1 failed）
```

还原后 `request.ts` 的 SHA256 与改前一致：

```
before/after: EFB97045ACB2567C2B2E16AE373380F75F089124B176B8431A239958EE77A94D
```

### 4.2 WebSocket 重连退避起点

把 `websocketLifecycle.ts` 的 `RECONNECT_BASE_MS` 从 `3_000` 改成 `3_001`：

```
× reopens a new socket 3s after an unexpected close
× close() 后重新连接，再次意外断开仍能重连（残留 reconnectTimer 导致永久不重连）
× keeps retrying when a reconnection attempt fails (error → reschedule loop)
× a duplicate close event does not schedule a second reconnect (timer guard)
× 指数退避并在 30s 封顶：3s → 6s → 12s → 24s → 30s → 30s
× 断网 30s 内重连次数有界：最多 5 个 socket（旧实现是 11 个）
× 成功打开后重连计数清零：下次断线仍从 3s 起步
× 重连后自动重新声明身份并重新加入房间
× clearReconnectState 后重连不再重放
（websocket.test.ts 7 failed；websocket.reconnect-state.contract.test.ts 2 failed）
```

还原后 SHA256 一致：

```
before/after: B0D1D17A1B931E729964F72377E8CF1EDDB50F4224FD8C4A509052B2218A9ABE
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck`（oa4rust 根，递归各包） | EXIT=0 |
| `packages/core` 全量（`vitest run frontend/packages/core/src`） | EXIT=0：16 files / 121 tests passed |
| 全量 `pnpm test`（oa4rust 根） | EXIT=0：**354 files / 2647 tests passed** |
| `python scripts/field_inventory_snapshot.py --check`（backend） | `field-inventory: OK (handlers=685, selects=536, serialized_keys=81, unbacked_keys=97, unused_columns=65, unparsed=173)`，EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

## 6. 未做 / 边界

- 没有动 `index.ts`，没有动任何既有测试。
- 没有新增导出：`request.ts` / `websocketLifecycle.ts` 只在包内被 import。
- 未碰 `.local.keys`，未 git add/commit/push。
