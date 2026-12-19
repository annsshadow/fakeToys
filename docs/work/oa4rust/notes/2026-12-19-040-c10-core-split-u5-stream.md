# C10 core 拆分 U5：流式读取拆出 stream.ts（导出面零变化）

- 日期：2026-12-19（工作树取证时间）
- 任务：t467（C10 拆分续作，接 U1=t381、U2=t461、U3=t463、U4=t464）
- 范围：`oa4rust/frontend/packages/core/src/`（`api.ts` 修改、新 `stream.ts`）

## 1. 改动

新 `frontend/packages/core/src/stream.ts`（142 行）：

- `DEFAULT_STREAM_IDLE_TIMEOUT_MS`（连同 R134 的说明注释一起搬；全仓只有 stream 用）；
- `export async function stream(ctx: TransportContext, path, body, onEvent, options?, retried = false): Promise<void>`
  —— SSE 事件解析（`emitEvent` / `drainEvents`）、空闲看门狗（`armIdle` / `clearIdle`）、
  401 刷新重放、错误归一化。

方法体逐字搬迁，只做机械替换：
`this.resolveUrl|refreshSession|authenticationFailed` → `ctx.*`；`this.stream(` → `stream(ctx, `。

`api.ts`：
- `stream` 方法改为一行委托 `streamTransport(this.transportContext(), ...)`
  （导入别名，避免与同名类方法混淆）；
- 删除 `DEFAULT_STREAM_IDLE_TIMEOUT_MS` 及其注释；
- 复用 U4 建立的**私有** `transportContext()` 适配器与 `TransportContext` 接口
  （`upload.ts` 定义）——没有新增公开符号。

类型依赖：`import type { ApiRequestOptions } from './api'`、`import type { TransportContext } from './upload'`
都是 type-only，编译后消失，无运行时循环。

行数：`api.ts` **413 → 313**；`stream.ts` 142 行。

## 2. 导出面

`stream.ts` 的符号均为内部使用（`index.ts` 未改，也没有 re-export）；
16 份 core 测试文件一行未改。

## 3. 注入反证（行为未变）

把空闲超时分支的错误文案改掉（`'流式响应超时'` → `'流式响应中断'`）：

```
 ❯ frontend/packages/core/src/api.stream.test.ts (9 tests | 2 failed) 65ms
     × 连续 60s 收不到任何字节：以 ApiError(status 0) 结束，而不是永远挂起
     × timeoutMs 可覆盖空闲超时（5s）
 Test Files  1 failed | 15 passed (16)
      Tests  2 failed | 119 passed (121)
```

还原后：

```
restored_sha256=437F30F74AE924094F1787EDF01AC01EDE1FB2EEFAEE3DF156D314A5335994A8
matches_original=True
```

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0（全部 workspace Done） |
| `pnpm exec vitest run packages/core/src` | 0（16 files / 121 tests passed） |
| `pnpm test`（全量前端） | 0（354 files / 2647 tests passed） |
| `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` | 0（`unused_columns=65`，未变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 拆分进度（core）

| 单元 | 内容 | api.ts 行数 |
|---|---|--:|
| 起点（U1 后） | — | 696 |
| U2 | 错误族 → `errors.ts` | 621 |
| U3 | 中止桥/响应解码 → `transport.ts` | 566 |
| U4 | 上传三段 → `upload.ts` | 413 |
| U5 | 流式读取 → `stream.ts` | **313** |

## 6. 未做 / 下一步

- `request()`（核心请求/刷新/重试）仍在 apiClient 内，与 `refreshSession`、`refreshPromise`
  等实例状态强耦合，是否继续拆需要先决定是否接受结构性改动。
- `websocket.ts` 的心跳/重连同样受此限制。
